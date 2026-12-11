mod about;
mod config;
mod device;
mod hid;
mod i18n;
mod icons;
mod notices;
mod notify;
mod place;
mod system;
mod theme;
mod tray;
mod updates;

use slint::{
    winit_030::{winit, EventResult, WinitWindowAccessor},
    ComponentHandle, Model, ModelRc, VecModel,
};
use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    fs::File,
    os::fd::AsRawFd,
    rc::Rc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tray::Command;

slint::include_modules!();

fn notification_error(catalog: &i18n::Catalog, detail: &str) -> String {
    format!(
        "[SHINPI-NOTIFY] {}",
        catalog.trf("Notifications unavailable: {}", &[detail])
    )
}

struct State {
    config: config::Config,
    catalog: i18n::Catalog,
    scan: device::Scan,
    panel_focus: PanelFocus,
    closing: bool,
    busy: bool,
    editing: Option<String>,
    pending_notifications: HashSet<String>,
    notification_error: Option<String>,
    notification_test: Option<Result<u32, String>>,
    testing_notification: bool,
    update: updates::Status,
    logo_taps: about::LogoTaps,
}

#[derive(Default)]
struct PanelFocus {
    popup: bool,
    notices: bool,
    lost: Option<Instant>,
}

impl PanelFocus {
    fn update(&mut self, notices: bool, focused: bool, now: Instant) {
        let had_focus = self.popup || self.notices;
        if notices {
            self.notices = focused;
        } else {
            self.popup = focused;
        }
        if self.popup || self.notices {
            self.lost = None;
        } else if had_focus {
            self.lost = Some(now);
        }
    }

    fn should_dismiss(&self, pinned: bool, now: Instant) -> bool {
        // A focus transfer between the two windows can briefly blur both.
        !pinned
            && self
                .lost
                .is_some_and(|lost| now.duration_since(lost) >= Duration::from_millis(150))
    }
}

enum Event {
    Started,
    Scanned(device::Scan, u64),
    UpdateChecked(Result<Option<String>, updates::Failure>),
    LinkOpened(Result<(), String>),
    Notified(String, u64, String, Result<(), String>),
    NotificationTested(Result<u32, String>),
}

async fn scan() -> device::Scan {
    let data = system::scan().await;
    match tokio::task::spawn_blocking(move || {
        let mut data = data;
        hid::scan(&mut data);
        data.devices
            .sort_by_key(|d| (d.name.to_lowercase(), d.source.clone(), d.id.clone()));
        data
    })
    .await
    {
        Ok(data) => data,
        Err(e) => device::Scan {
            devices: vec![],
            warnings: vec![format!("[SHINPI-HID-SCAN] HID scan failed: {e}")],
        },
    }
}

fn single_instance() -> std::io::Result<Option<File>> {
    std::fs::create_dir_all(config::config_dir())?;
    let file = File::create(config::config_dir().join("shinpi.lock"))?;
    let result = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if result == 0 {
        Ok(Some(file))
    } else {
        let error = std::io::Error::last_os_error();
        if error.kind() == std::io::ErrorKind::WouldBlock {
            Ok(None)
        } else {
            Err(error)
        }
    }
}

fn color(rgb: theme::Rgb) -> slint::Color {
    slint::Color::from_rgb_u8(rgb.r, rgb.g, rgb.b)
}

#[derive(Default)]
struct Shell {
    popup: Option<Popup>,
    settings: Option<Settings>,
    notices: Option<Notices>,
    settings_tab: i32,
    popup_pinned: bool,
}

impl Shell {
    fn is_empty(&self) -> bool {
        self.popup.is_none() && self.settings.is_none() && self.notices.is_none()
    }

    fn visible(&self) -> Self {
        Self {
            popup: self
                .popup
                .as_ref()
                .filter(|window| window.window().is_visible())
                .map(|window| window.clone_strong()),
            settings: self
                .settings
                .as_ref()
                .filter(|window| window.window().is_visible())
                .map(|window| window.clone_strong()),
            notices: self
                .notices
                .as_ref()
                .filter(|window| window.window().is_visible())
                .map(|window| window.clone_strong()),
            ..Self::default()
        }
    }

    fn release_hidden(&mut self) {
        if let Some(settings) = &self.settings {
            if !settings.window().is_visible() {
                self.settings_tab = settings.get_tab_index();
                self.settings = None;
            }
        }
        if self
            .notices
            .as_ref()
            .is_some_and(|window| !window.window().is_visible())
        {
            self.notices = None;
        }
        // Keep the notice close animation alive before releasing its parent panel.
        if self.notices.is_none()
            && self
                .popup
                .as_ref()
                .is_some_and(|window| !window.window().is_visible())
        {
            if let Some(popup) = self.popup.take() {
                self.popup_pinned = popup.get_pinned();
            }
        }
    }
}

thread_local! {
    static CREATING_PANEL: Cell<&'static str> = const { Cell::new("") };
    static LOCK_WINDOW_SIZE: Cell<bool> = const { Cell::new(true) };
}

struct PanelCreationGuard(&'static str);

impl PanelCreationGuard {
    fn enter(panel: &'static str) -> Self {
        Self(CREATING_PANEL.replace(panel))
    }
}

impl Drop for PanelCreationGuard {
    fn drop(&mut self) {
        CREATING_PANEL.set(self.0);
    }
}

const FLATPAK_APP_ID: &str = "io.github.yrmuq.shinpi";
const POPUP_CLASS: &str = "shinpi-popup-devices";
const NOTICES_CLASS: &str = "shinpi-popup-notices";

fn window_attributes(
    attributes: winit::window::WindowAttributes,
    panel: &str,
) -> winit::window::WindowAttributes {
    use winit::platform::x11::{WindowAttributesExtX11, WindowType};
    let popup = !panel.is_empty();
    let attributes = attributes
        .with_resizable(!popup && !LOCK_WINDOW_SIZE.get())
        .with_transparent(popup)
        .with_title(if popup { panel } else { "shinpi" });
    let class = match panel {
        "shinpi-devices" => POPUP_CLASS,
        "shinpi-notices" => NOTICES_CLASS,
        _ => "shinpi",
    };
    let flatpak_class;
    let class = if config::in_flatpak() {
        if popup {
            flatpak_class = format!("{FLATPAK_APP_ID}.{class}");
            flatpak_class.as_str()
        } else {
            FLATPAK_APP_ID
        }
    } else {
        class
    };
    let attributes = WindowAttributesExtX11::with_name(attributes, class, class);
    let attributes =
        winit::platform::wayland::WindowAttributesExtWayland::with_name(attributes, class, class);
    if popup {
        attributes
            .with_decorations(false)
            .with_x11_window_type(vec![WindowType::PopupMenu])
    } else {
        attributes
    }
}

fn ensure_popup(
    shell: &mut Shell,
    state: &Rc<RefCell<State>>,
    sender: &tokio::sync::mpsc::UnboundedSender<Command>,
) -> Option<Popup> {
    let pinned = if let Some(popup) = &shell.popup {
        if popup.window().is_visible() {
            return Some(popup.clone_strong());
        }
        popup.get_pinned()
    } else {
        shell.popup_pinned
    };
    // Slint 1.18 discards native attributes on Wayland hide; recreate the panel adapter.
    shell.notices = None;
    shell.popup = None;
    let result = {
        let _panel = PanelCreationGuard::enter("shinpi-devices");
        let result = Popup::new();
        if let Ok(popup) = &result {
            let _ = popup.window();
        }
        result
    };
    let popup = result
        .map_err(|e| {
            eprintln!(
                "shinpi: {}",
                state.borrow().catalog.failure(
                    "SHINPI-POPUP-INIT",
                    "Could not create the device panel: {}",
                    e,
                )
            );
        })
        .ok()?;
    popup.set_pinned(pinned);
    let tx = sender.clone();
    popup.on_configure(move || {
        let _ = tx.send(Command::Settings);
    });
    let weak = popup.as_weak();
    popup.on_pin_toggled(move || {
        if let Some(popup) = weak.upgrade() {
            popup.set_pinned(!popup.get_pinned());
        }
    });
    let tx = sender.clone();
    popup.on_history_toggled(move || {
        let _ = tx.send(Command::ToggleHistory);
    });
    let tx = sender.clone();
    popup.on_add(move || {
        let _ = tx.send(Command::Add);
    });
    bind_panel_events(popup.window(), &popup, state, sender, false);

    shell.popup = Some(popup.clone_strong());
    Some(popup)
}

fn bind_panel_events(
    window: &slint::Window,
    popup: &Popup,
    state: &Rc<RefCell<State>>,
    sender: &tokio::sync::mpsc::UnboundedSender<Command>,
    notices: bool,
) {
    let weak = popup.as_weak();
    let data = state.clone();
    let tx = sender.clone();
    window.on_close_requested(move || {
        let _ = tx.send(Command::Dismiss);
        slint::CloseRequestResponse::KeepWindowShown
    });
    let tx = sender.clone();
    window.on_winit_window_event(move |_, event| {
        match event {
            winit::event::WindowEvent::Focused(focused) => {
                data.borrow_mut()
                    .panel_focus
                    .update(notices, *focused, Instant::now());
            }
            winit::event::WindowEvent::KeyboardInput { event, .. }
                if event.state == winit::event::ElementState::Pressed
                    && event.logical_key
                        == winit::keyboard::Key::Named(winit::keyboard::NamedKey::Escape) =>
            {
                if let Some(popup) = weak.upgrade() {
                    if !popup.get_pinned() {
                        let _ = tx.send(Command::Dismiss);
                    }
                }
            }
            _ => {}
        }
        EventResult::Propagate
    });
}

fn ensure_notices(
    shell: &mut Shell,
    state: &Rc<RefCell<State>>,
    sender: &tokio::sync::mpsc::UnboundedSender<Command>,
) -> Option<Notices> {
    if let Some(notices) = &shell.notices {
        if notices.window().is_visible() {
            return Some(notices.clone_strong());
        }
    }
    shell.notices = None;
    let popup = shell.popup.as_ref()?;
    let result = {
        let _panel = PanelCreationGuard::enter("shinpi-notices");
        let result = Notices::new();
        if let Ok(notices) = &result {
            let _ = notices.window();
        }
        result
    };
    let notices = result
        .map_err(|e| {
            eprintln!(
                "shinpi: {}",
                state.borrow().catalog.failure(
                    "SHINPI-NOTICES-INIT",
                    "Could not create the notification panel: {}",
                    e,
                )
            );
        })
        .ok()?;
    bind_panel_events(notices.window(), popup, state, sender, true);
    notices.set_notes(ModelRc::new(VecModel::<NoticeRow>::default()));
    let tx = sender.clone();
    notices.on_dismiss_note(move |id| {
        let _ = tx.send(Command::DismissNotice(id));
    });
    shell.notices = Some(notices.clone_strong());
    Some(notices)
}

fn sync_notices(
    shell: &mut Shell,
    state: &Rc<RefCell<State>>,
    sender: &tokio::sync::mpsc::UnboundedSender<Command>,
) {
    let show = {
        let state = state.borrow();
        shell
            .popup
            .as_ref()
            .is_some_and(|p| p.window().is_visible())
            && !state.closing
            && state.config.history_count > 0
            && !state.config.history_hidden
            && !state.config.history.is_empty()
    };
    if !show {
        if let Some(notices) = &shell.notices {
            if state.borrow().config.history.is_empty() {
                notices.set_expanded(false);
                let _ = notices.hide();
                state
                    .borrow_mut()
                    .panel_focus
                    .update(true, false, Instant::now());
            } else if notices.get_expanded() {
                notices.set_expanded(false);
                let weak = notices.as_weak();
                let state = Rc::downgrade(state);
                slint::Timer::single_shot(Duration::from_millis(180), move || {
                    if let Some(notices) = weak.upgrade() {
                        if !notices.get_expanded() {
                            let _ = notices.hide();
                            if let Some(state) = state.upgrade() {
                                state
                                    .borrow_mut()
                                    .panel_focus
                                    .update(true, false, Instant::now());
                            }
                        }
                    }
                });
            }
        }
        return;
    }
    let fresh = shell
        .notices
        .as_ref()
        .is_none_or(|notices| !notices.window().is_visible());
    let Some(notices) = ensure_notices(shell, state, sender) else {
        return;
    };
    if fresh {
        paint(shell, &state.borrow());
        fill(shell, &state.borrow());
    }
    if !notices.window().is_visible() {
        notices.set_expanded(false);
        let _ = notices.get_slide();
        {
            let _panel = PanelCreationGuard::enter("shinpi-notices");
            let _ = notices.show();
        }
        let _ = notices.window().with_winit_window(|w| {
            w.set_title("shinpi-notices");
        });
    }
    if !notices.get_expanded() {
        notices.set_expanded(true);
    }
    // KWin places Wayland surfaces; other compositors permit positioning on X11.
    if let Some(popup) = &shell.popup {
        let position = popup
            .window()
            .with_winit_window(|w| {
                Some((
                    w.outer_position().ok(),
                    w.inner_size().height,
                    w.current_monitor()?,
                ))
            })
            .flatten();
        if let Some((position, popup_height, monitor)) = position {
            let top = monitor.position().y;
            let scale = notices.window().scale_factor().max(1.0);
            let available =
                (monitor.size().height.saturating_sub(popup_height + 16) as f32 / scale).min(360.0);
            notices.set_available_height(available.max(72.0));
            if let Some(mut position) = position {
                let height = notices.window().size().height as i32;
                if position.y - height < top {
                    position.y = top + height;
                    popup
                        .window()
                        .set_position(slint::PhysicalPosition::new(position.x, position.y));
                }
                let target = slint::PhysicalPosition::new(position.x, position.y - height);
                if notices.window().position() != target {
                    notices.window().set_position(target);
                }
            }
        }
    }
}

fn fill_notices(notices: &Notices, state: &State) {
    let model = notices.get_notes();
    let Some(rows) = model.as_any().downcast_ref::<VecModel<NoticeRow>>() else {
        return;
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let history = &state.config.history;
    for (index, note) in history.iter().enumerate() {
        let row = NoticeRow {
            id: note.id,
            message: note.message.clone().into(),
            when: notices::ago(note.at, now, &state.catalog).into(),
            closing: note.closing(),
            test: note.test,
        };
        // Keep the delegates and active pointer presses of surviving rows.
        if let Some(previous) = (index..rows.row_count()).find(|&i| {
            rows.row_data(i)
                .is_some_and(|existing| existing.id == row.id)
        }) {
            for _ in index..previous {
                rows.remove(index);
            }
            if rows.row_data(index).as_ref() != Some(&row) {
                rows.set_row_data(index, row);
            }
        } else {
            rows.insert(index, row);
        }
    }
    while rows.row_count() > history.len() {
        rows.remove(history.len());
    }
}

fn ensure_settings(
    shell: &mut Shell,
    state: &Rc<RefCell<State>>,
    sender: &tokio::sync::mpsc::UnboundedSender<Command>,
) -> Option<Settings> {
    let tab = if let Some(settings) = &shell.settings {
        if settings.window().is_visible() {
            return Some(settings.clone_strong());
        }
        settings.get_tab_index()
    } else {
        shell.settings_tab
    };
    shell.settings = None;
    let settings = Settings::new()
        .map_err(|e| {
            eprintln!(
                "shinpi: {}",
                state.borrow().catalog.failure(
                    "SHINPI-SETTINGS-INIT",
                    "Could not create the settings window: {}",
                    e,
                )
            );
        })
        .ok()?;
    let tx = sender.clone();
    settings.on_add(move || {
        let _ = tx.send(Command::Add);
    });
    let tx = sender.clone();
    settings.on_refresh(move || {
        let _ = tx.send(Command::Refresh);
    });
    let tx = sender.clone();
    settings.on_add_device(move |index| {
        let _ = tx.send(Command::Select(index as usize));
    });
    let tx = sender.clone();
    settings.on_edit_device(move |index| {
        let _ = tx.send(Command::Edit(index as usize));
    });
    let tx = sender.clone();
    settings.on_remove_device(move |index| {
        let _ = tx.send(Command::Remove(index as usize));
    });
    let tx = sender.clone();
    settings.on_move_device(move |id, index| {
        if let Ok(index) = usize::try_from(index) {
            let _ = tx.send(Command::MoveDevice(id.to_string(), index));
        }
    });
    let tx = sender.clone();
    settings.on_save_device(move |name, kind| {
        let _ = tx.send(Command::SaveEdit(name.to_string(), kind as usize));
    });
    let tx = sender.clone();
    settings.on_language_selected(move |index| {
        let _ = tx.send(Command::Language(index as usize));
    });
    let tx = sender.clone();
    settings.on_theme_selected(move |index| {
        let _ = tx.send(Command::Theme(index));
    });
    let tx = sender.clone();
    settings.on_tiles_selected(move |tiles| {
        let _ = tx.send(Command::Tiles(tiles));
    });
    let tx = sender.clone();
    settings.on_orientation_selected(move |index| {
        let _ = tx.send(Command::Orientation(index as u8));
    });
    let tx = sender.clone();
    settings.on_colored_selected(move |value| {
        let _ = tx.send(Command::Colored(value));
    });
    let tx = sender.clone();
    settings.on_notifications_selected(move |value| {
        let _ = tx.send(Command::Notifications(value));
    });
    let tx = sender.clone();
    settings.on_threshold_selected(move |value| {
        let _ = tx.send(Command::Threshold(value as u8));
    });
    let tx = sender.clone();
    settings.on_repeat_selected(move |value| {
        let _ = tx.send(Command::Repeat(value as u32));
    });

    let tx = sender.clone();
    settings.on_panel_width_selected(move |value| {
        let _ = tx.send(Command::PanelWidth(value as u32));
    });
    let tx = sender.clone();
    settings.on_history_count_selected(move |value| {
        let _ = tx.send(Command::HistoryCount(value as u32));
    });

    let tx = sender.clone();
    settings.on_check_update(move || {
        let _ = tx.send(Command::CheckUpdate);
    });
    let tx = sender.clone();
    settings.on_test_notification(move || {
        let _ = tx.send(Command::TestNotification);
    });
    let tx = sender.clone();
    settings.on_about_opened(move || {
        let _ = tx.send(Command::AboutOpened);
    });
    let tx = sender.clone();
    settings.on_auto_check_updates_changed(move |enabled| {
        let _ = tx.send(Command::AutoCheckUpdates(enabled));
    });
    let tx = sender.clone();
    settings.on_open_link(move |url| {
        let _ = tx.send(Command::OpenLink(url.to_string()));
    });
    let tx = sender.clone();
    settings.on_logo_tapped(move || {
        let _ = tx.send(Command::LogoTapped);
    });
    let tx = sender.clone();
    settings.on_metrics_changed(move |width, height, logo| {
        let _ = tx.send(Command::Metrics(
            width.max(0) as u32,
            height.max(0) as u32,
            logo.max(0) as u32,
        ));
    });
    let tx = sender.clone();
    settings.on_reset_appearance(move || {
        let _ = tx.send(Command::ResetAppearance);
    });
    let tx = sender.clone();
    settings.on_reset_dev(move || {
        let _ = tx.send(Command::ResetDev);
    });
    let tx = sender.clone();
    settings.on_lock_window_size_changed(move |locked| {
        let _ = tx.send(Command::LockWindowSize(locked));
    });
    let tx = sender.clone();
    let weak = settings.as_weak();
    settings
        .window()
        .on_winit_window_event(move |window, event| {
            if let winit::event::WindowEvent::MouseWheel { delta, .. } = event {
                // Route wheel input to views before standard widgets can edit their values.
                if let Some(settings) = weak.upgrade() {
                    let (x, y) = match delta {
                        winit::event::MouseScrollDelta::LineDelta(x, y) => (*x * 60.0, *y * 60.0),
                        winit::event::MouseScrollDelta::PixelDelta(delta) => {
                            let delta = delta.to_logical::<f32>(f64::from(window.scale_factor()));
                            (delta.x, delta.y)
                        }
                    };
                    settings.invoke_scroll_settings(x, y);
                }
                return EventResult::PreventDefault;
            }
            if let winit::event::WindowEvent::Resized(size) = event {
                if window.is_visible() && !LOCK_WINDOW_SIZE.get() {
                    let size = size.to_logical::<u32>(f64::from(window.scale_factor()));
                    let _ = tx.send(Command::SettingsResized(size.width, size.height));
                }
            }
            EventResult::Propagate
        });
    let weak = settings.as_weak();
    settings.window().on_close_requested(move || {
        if let Some(settings) = weak.upgrade() {
            settings.invoke_close_dialogs();
        }
        slint::CloseRequestResponse::HideWindow
    });
    settings.set_tab_index(tab);
    shell.settings = Some(settings.clone_strong());
    Some(settings)
}

fn resize_settings(shell: &Shell, config: &config::Config) {
    if let Some(settings) = &shell.settings {
        settings.set_settings_width(config.settings_width as i32);
        settings.set_settings_height(config.settings_height as i32);
        settings.set_logo_size(config.logo_size as i32);
        settings.set_lock_window_size(config.lock_window_size);
        let _ = settings.window().with_winit_window(|window| {
            window.set_min_inner_size(None::<winit::dpi::LogicalSize<f64>>);
            window.set_max_inner_size(None::<winit::dpi::LogicalSize<f64>>);
        });
        settings.window().set_size(slint::LogicalSize::new(
            config.settings_width as f32,
            config.settings_height as f32,
        ));
        let _ = settings.window().with_winit_window(|window| {
            let (minimum, maximum) = if config.lock_window_size {
                let size =
                    winit::dpi::LogicalSize::new(config.settings_width, config.settings_height);
                (size, size)
            } else {
                (
                    winit::dpi::LogicalSize::new(360, 240),
                    winit::dpi::LogicalSize::new(2200, 1800),
                )
            };
            window.set_min_inner_size(Some(minimum));
            window.set_max_inner_size(Some(maximum));
        });
    }
}

fn paint(shell: &Shell, state: &State) {
    if shell.is_empty() {
        return;
    }
    let cfg = &state.config;
    let catalog = &state.catalog;
    let labels = catalog.labels();
    let palette = theme::system_palette(&cfg.theme);
    let dark = theme::resolved(&cfg.theme, theme::system_dark()) == "dark";
    let font = theme::system_font();
    macro_rules! window_style {
        ($window:expr) => {{
            let window = $window;
            let translations = window.global::<Translations>();
            if !translations.get_strings().iter().eq(labels.iter().cloned()) {
                translations.set_strings(ModelRc::new(VecModel::from(labels.clone())));
            }
            window.set_dark(dark);
            window.set_ui_font_family(font.family.clone().into());
            // Slint applies DPI scaling; rounding before mapping changed the font on the next repaint.
            window.set_ui_font_size(font.size_px);
            window.set_ui_font_weight(font.weight);
            let breeze = window.global::<Breeze>();
            breeze.set_window(color(palette.window));
            breeze.set_button(color(palette.button));
            breeze.set_button_hover(color(palette.button_hover));
            breeze.set_fg(color(palette.text));
            breeze.set_inactive(color(palette.inactive));
            breeze.set_selection(color(palette.accent));
            breeze.set_selection_fg(color(palette.accent_text));
            breeze.set_frame(color(palette.frame));
            breeze.set_outline(color(palette.outline));
        }};
    }
    if let Some(popup) = &shell.popup {
        window_style!(popup);
        popup.set_panel_width(cfg.panel_width as i32);
        popup.set_tiles(cfg.tiles);
        popup.set_history_enabled(cfg.history_count > 0);
        popup.set_history_hidden(cfg.history_hidden);
        if let Some(icon) = icons::theme_icon("configure") {
            popup.set_icon_configure(icon.image);
            popup.set_tint_configure(icon.tint);
        }
        if let Some(icon) = icons::theme_icon("window-pin") {
            popup.set_icon_pin(icon.image);
            popup.set_tint_pin(icon.tint);
        }
    }
    if let Some(notices) = &shell.notices {
        window_style!(notices);
        notices.set_panel_width(cfg.panel_width as i32);
    }
    if let Some(settings) = &shell.settings {
        window_style!(settings);
        let _ = settings.window().with_winit_window(|native| {
            if native.is_resizable() == cfg.lock_window_size {
                native.set_resizable(!cfg.lock_window_size);
            }
        });
        settings.set_settings_width(cfg.settings_width as i32);
        settings.set_settings_height(cfg.settings_height as i32);
        settings.set_logo_size(cfg.logo_size as i32);
        settings.set_lock_window_size(cfg.lock_window_size);
        settings.set_dev_open(cfg.dev_tab);
        settings.set_auto_check_updates(cfg.auto_check_updates);
        settings.set_testing_notification(state.testing_notification);
        settings.set_notification_test_failed(matches!(state.notification_test, Some(Err(_))));
        settings.set_notification_test_status(if state.testing_notification {
            catalog.tr("Sending a test notification…")
        } else {
            match &state.notification_test {
                None => String::new(),
                Some(Ok(id)) => catalog.trf("The system accepted notification ID {}. If no popup appeared, check Do Not Disturb and shinpi notification permissions in KDE.", &[&id.to_string()]),
                Some(Err(error)) => notification_error(catalog, error),
            }
        }.into());
        if cfg.dev_tab {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            let mut report = notify::diagnostics(cfg, &state.scan, now, catalog);
            if let Some(error) = &state.notification_error {
                report.push_str("\n\n");
                report.push_str(&notification_error(catalog, error));
            }
            settings.set_notification_report(report.into());
            let mut names = vec!["configure", "window-pin"];
            for device in &cfg.devices {
                if !names.contains(&device.kind.icon()) {
                    names.push(device.kind.icon());
                }
            }
            settings.set_dev_report(
                names
                    .into_iter()
                    .map(|name| {
                        format!(
                            "{name}: {}",
                            icons::source_format(name).unwrap_or_else(|| catalog.tr("Bundled"))
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
                    .into(),
            );
        }
        let parts: Vec<_> = about::parts()
            .into_iter()
            .map(|part| Attribution {
                name: part.name.into(),
                upstream: part.upstream.into(),
                detail: catalog.tr(&part.detail).into(),
                url: part.url.into(),
            })
            .collect();
        if !settings.get_parts().iter().eq(parts.iter().cloned()) {
            settings.set_parts(ModelRc::new(VecModel::from(parts)));
        }
        settings.set_version(env!("CARGO_PKG_VERSION").into());
        settings.set_update_current(matches!(state.update, updates::Status::Current));
        settings.set_checking_update(matches!(state.update, updates::Status::Checking));
        settings.set_update_available(matches!(state.update, updates::Status::Available(_)));
        settings.set_update_status(
            match &state.update {
                updates::Status::Idle => String::new(),
                updates::Status::Checking => catalog.tr("Checking for updates…"),
                updates::Status::Current => catalog.tr("You are using the latest version."),
                updates::Status::Available(version) => {
                    catalog.trf("Version {} is available.", &[version])
                }
                updates::Status::Failed(error) => error.message(catalog),
            }
            .into(),
        );
        settings.set_panel_width(cfg.panel_width as i32);
        settings.set_history_count(cfg.history_count as i32);
        let languages = i18n::languages();
        let mut names = vec![catalog.tr("System language").into()];
        names.extend(
            languages
                .iter()
                .map(|name| slint::SharedString::from(i18n::language_label(name))),
        );
        if !settings
            .get_language_names()
            .iter()
            .eq(names.iter().cloned())
        {
            settings.set_language_names(ModelRc::new(VecModel::from(names)));
        }
        settings.set_language_index(if cfg.language.is_empty() {
            0
        } else {
            languages
                .iter()
                .position(|n| n == &catalog.language)
                .map(|i| i as i32 + 1)
                .unwrap_or(1)
        });
        settings.set_theme_index(match cfg.theme.as_str() {
            "light" => 1,
            "dark" => 2,
            _ => 0,
        });
        settings.set_tiles(cfg.tiles);
        settings.set_orientation(i32::from(cfg.tray_orientation));
        settings.set_icon_theme(if cfg.colored_icon { 0 } else { 1 });
        settings.set_notifications(cfg.notifications);
        settings.set_threshold(i32::from(cfg.low_threshold));
        settings.set_repeat_minutes(cfg.repeat_minutes as i32);
        let svg = icons::tray_svg(cfg.minimum(), cfg.tray_orientation, cfg.colored_icon, dark);
        settings.set_tray_preview(icons::svg_image(svg.as_bytes()).unwrap_or_default());
    }
}

fn row(
    name: &str,
    kind: device::Kind,
    reading: &device::Reading,
    source: &str,
    added: bool,
    catalog: &i18n::Catalog,
) -> DeviceRow {
    let themed = icons::theme_icon(kind.icon());
    let (icon, tint) = match themed {
        Some(icon) => (icon.image, icon.tint),
        None => {
            let data: &[u8] = match kind {
                device::Kind::Mouse => include_bytes!("../ui/icons/input-mouse.svg"),
                device::Kind::Keyboard => include_bytes!("../ui/icons/input-keyboard.svg"),
                device::Kind::Headset => include_bytes!("../ui/icons/audio-headphones.svg"),
                device::Kind::Gamepad => include_bytes!("../ui/icons/input-gaming.svg"),
                device::Kind::Other => include_bytes!("../ui/icons/battery.svg"),
            };
            (icons::svg_image(data).unwrap_or_default(), true)
        }
    };
    DeviceRow {
        id: Default::default(),
        name: name.into(),
        charge: if reading.charging {
            reading
                .percentage()
                .map(|p| format!("{p}%"))
                .unwrap_or_else(|| catalog.reading(reading))
        } else {
            catalog.reading(reading)
        }
        .into(),
        detail: source.into(),
        icon,
        tint,
        charge_color: reading
            .band()
            .map(icons::charge_color)
            .map(color)
            .unwrap_or_default(),
        has_percent: reading.percentage().is_some(),
        added,
        charging: reading.charging,
    }
}

fn fill(shell: &Shell, state: &State) {
    if shell.is_empty() {
        return;
    }
    let rows: Vec<_> = state
        .config
        .devices
        .iter()
        .map(|d| DeviceRow {
            id: d.id.clone().into(),
            ..row(&d.name, d.kind, &d.reading, &d.source, true, &state.catalog)
        })
        .collect();
    if let Some(popup) = &shell.popup {
        if !popup.get_rows().iter().eq(rows.iter().cloned()) {
            popup.set_rows(ModelRc::new(VecModel::from(rows.clone())));
        }
        popup.set_busy(state.busy);
    }
    if let Some(notices) = &shell.notices {
        fill_notices(notices, state);
    }
    let Some(settings) = &shell.settings else {
        return;
    };
    let model = settings.get_rows();
    if !model.iter().eq(rows.iter().cloned()) {
        if model.row_count() == rows.len() && model.iter().zip(&rows).all(|(a, b)| a.id == b.id) {
            for (index, row) in rows.into_iter().enumerate() {
                if model.row_data(index).as_ref() != Some(&row) {
                    model.set_row_data(index, row);
                }
            }
        } else {
            settings.set_rows(ModelRc::new(VecModel::from(rows)));
        }
    }
    let candidates: Vec<_> = state
        .scan
        .devices
        .iter()
        .map(|d| {
            row(
                &d.name,
                d.kind,
                &d.reading,
                &d.source,
                state.config.devices.iter().any(|s| {
                    state
                        .scan
                        .find(&s.id)
                        .is_some_and(|row| std::ptr::eq(row, d))
                }),
                &state.catalog,
            )
        })
        .collect();
    if !settings
        .get_found_rows()
        .iter()
        .eq(candidates.iter().cloned())
    {
        settings.set_found_rows(ModelRc::new(VecModel::from(candidates)));
    }
    settings.set_busy(state.busy);
    let mut diagnostics: Vec<_> = state
        .scan
        .warnings
        .iter()
        .map(|s| state.catalog.message(s))
        .collect();
    diagnostics.extend(
        state
            .scan
            .devices
            .iter()
            .filter(|d| !d.status.is_empty())
            .map(|d| {
                format!(
                    "{} · {}: {}",
                    d.name,
                    d.source,
                    state.catalog.message(&d.status)
                )
            }),
    );
    if let Some(error) = &state.notification_error {
        diagnostics.push(notification_error(&state.catalog, error));
    }
    if diagnostics.is_empty() {
        diagnostics.push(state.catalog.tr("All sources have been scanned."));
    }
    let diagnostics: Vec<_> = diagnostics
        .into_iter()
        .map(slint::SharedString::from)
        .collect();
    if !settings
        .get_diagnostics()
        .iter()
        .eq(diagnostics.iter().cloned())
    {
        settings.set_diagnostics(ModelRc::new(VecModel::from(diagnostics)));
    }
}

fn animate(popup: &Popup, state: &Rc<RefCell<State>>, timer: &Rc<slint::Timer>, open: bool) {
    timer.stop();
    if open {
        state.borrow_mut().panel_focus = PanelFocus::default();
        popup.set_slide(popup.get_layout_height());
        let shown = {
            let _panel = PanelCreationGuard::enter("shinpi-devices");
            popup.show()
        };
        if let Err(e) = shown {
            eprintln!(
                "shinpi: {}",
                state.borrow().catalog.failure(
                    "SHINPI-POPUP-SHOW",
                    "Could not show the device panel: {}",
                    e,
                )
            );
            return;
        }
        state.borrow_mut().closing = false;
        if popup
            .window()
            .with_winit_window(|w| {
                w.set_title("shinpi-devices");
                w.focus_window();
                w.has_focus()
            })
            .unwrap_or_default()
        {
            state
                .borrow_mut()
                .panel_focus
                .update(false, true, Instant::now());
        }
    } else {
        state.borrow_mut().closing = true;
    }
    let weak = popup.as_weak();
    let state = state.clone();
    let start = Instant::now();
    let timer_weak = Rc::downgrade(timer);
    let from = popup.get_slide();
    let to = if open { 0.0 } else { popup.get_layout_height() };
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(16),
        move || {
            if let Some(popup) = weak.upgrade() {
                let t = (start.elapsed().as_secs_f32() / 0.18).min(1.0);
                let easing = if open {
                    1.0 - (1.0 - t).powi(3)
                } else {
                    t.powi(3)
                };
                popup.set_slide(from + (to - from) * easing);
                if t >= 1.0 && !open && state.borrow().closing {
                    let _ = popup.hide();
                    state.borrow_mut().closing = false;
                }
                if t >= 1.0 {
                    if let Some(timer) = timer_weak.upgrade() {
                        timer.stop();
                    }
                }
            }
        },
    );
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = i18n::Catalog::load(&config::load().language);
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help") {
        println!("shinpi [--window | --once | --print-udev-rules]\n  --window             {}\n  --once               {}\n  --print-udev-rules   {}\n  --help               {}",
            catalog.tr("Open the popup at startup"), catalog.tr("Print current readings as JSON without starting the GUI"),
            catalog.tr("Print access rules for supported HID devices"), catalog.tr("Show help"));
        return Ok(());
    }
    if args.iter().any(|a| a == "--print-udev-rules") {
        print!("{}", include_str!("../packaging/70-shinpi.rules"));
        return Ok(());
    }
    if args
        .iter()
        .any(|a| !matches!(a.as_str(), "--once" | "--window"))
    {
        return Err(format!(
            "[SHINPI-ARGUMENT] {}",
            catalog.tr("Unknown argument. See --help")
        )
        .into());
    }
    let runtime = tokio::runtime::Runtime::new().map_err(|error| {
        catalog.failure(
            "SHINPI-RUNTIME",
            "Could not start background work: {}",
            error,
        )
    })?;
    if args.iter().any(|a| a == "--once") {
        println!(
            "{}",
            serde_json::to_string_pretty(&runtime.block_on(scan())).map_err(|error| {
                catalog.failure(
                    "SHINPI-READINGS-OUTPUT",
                    "Could not encode device readings: {}",
                    error,
                )
            })?
        );
        return Ok(());
    }
    let Some(_lock) = single_instance().map_err(|error| {
        catalog.failure(
            "SHINPI-INSTANCE",
            "Could not lock the application: {}",
            error,
        )
    })?
    else {
        return Ok(());
    };
    LOCK_WINDOW_SIZE.set(config::load().lock_window_size);
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("femtovg".into())
        .with_winit_window_attributes_hook(|a| window_attributes(a, CREATING_PANEL.get()))
        .select()
        .map_err(|error| {
            catalog.failure(
                "SHINPI-BACKEND",
                "Could not initialize the display backend: {}",
                error,
            )
        })?;
    let shell = Rc::new(RefCell::new(Shell::default()));
    let state = Rc::new(RefCell::new(State {
        config: config::load(),
        catalog,
        scan: device::Scan::default(),
        panel_focus: PanelFocus::default(),
        closing: false,
        busy: true,
        editing: None,
        pending_notifications: HashSet::new(),
        notification_error: None,
        notification_test: None,
        testing_notification: false,
        update: updates::Status::Idle,
        logo_taps: about::LogoTaps::default(),
    }));
    let (sender, mut commands) = tokio::sync::mpsc::unbounded_channel();
    let (refresh, mut refresh_rx) = tokio::sync::mpsc::unbounded_channel::<()>();
    let (results_tx, results) = std::sync::mpsc::channel();
    let initial_summary = state.borrow().catalog.tr("Scanning for devices…");
    let initial_labels =
        ["Refresh", "Settings", "Quit"].map(|label| state.borrow().catalog.tr(label));
    if let Err(error) = runtime.block_on(place::install()) {
        let state = state.borrow();
        let cause = if error.detail.is_empty() {
            state.catalog.tr(error.message)
        } else {
            state.catalog.trf(error.message, &[&error.detail])
        };
        eprintln!(
            "shinpi: [{}] {} {}",
            error.code,
            cause,
            state.catalog.tr("Using compositor placement.")
        );
    }
    let tray = runtime
        .block_on(async {
            use ksni::TrayMethods;
            tray::Tray {
                sender: sender.clone(),
                icons: {
                    let cfg = &state.borrow().config;
                    icons::tray(
                        cfg.minimum(),
                        cfg.tray_orientation,
                        cfg.colored_icon,
                        theme::resolved(&cfg.theme, theme::system_dark()) == "dark",
                    )
                },
                summary: initial_summary,
                labels: initial_labels,
            }
            .assume_sni_available(true)
            // Flatpak forbids owning ksni's PID-based well-known bus name.
            .disable_dbus_name(config::in_flatpak())
            .spawn()
            .await
        })
        .map_err(|error| {
            state.borrow().catalog.failure(
                "SHINPI-TRAY",
                "Could not start the tray service: {}",
                error,
            )
        })?;
    let notification_tx = results_tx.clone();
    let update_tx = results_tx.clone();
    runtime.spawn(async move {
        loop {
            if results_tx.send(Event::Started).is_err() {
                break;
            }
            let result = scan().await;
            // UI queue latency must not push minute repeats past the next scan.
            let observed_at = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            if results_tx
                .send(Event::Scanned(result, observed_at))
                .is_err()
            {
                break;
            }
            if matches!(
                tokio::time::timeout(Duration::from_secs(60), refresh_rx.recv()).await,
                Ok(None)
            ) {
                break;
            }
            while refresh_rx.try_recv().is_ok() {}
        }
    });
    let animation = Rc::new(slint::Timer::default());
    let tick_shell = shell.clone();
    let tx = sender.clone();
    let data = state.clone();
    let slide = animation.clone();
    let last_toggle = Cell::new(Instant::now() - Duration::from_secs(1));
    let last_theme = Cell::new(Instant::now());
    let rt_handle = runtime.handle().clone();
    let last_icon = Cell::new(None);
    let poll = slint::Timer::default();
    poll.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(60),
        move || {
            let mut windows = tick_shell.borrow_mut();
            windows.release_hidden();
            let mut changed = false;
            let mut redraw = false;
            while let Ok(command) = commands.try_recv() {
                match command {
                    Command::Toggle
                        if last_toggle.get().elapsed() >= Duration::from_millis(300) =>
                    {
                        last_toggle.set(Instant::now());
                        if let Some(popup) = ensure_popup(&mut windows, &data, &tx) {
                            paint(&windows, &data.borrow());
                            fill(&windows, &data.borrow());
                            let open = !popup.window().is_visible() || data.borrow().closing;
                            if open && !data.borrow().busy {
                                data.borrow_mut().busy = true;
                                let _ = refresh.send(());
                            }
                            animate(&popup, &data, &slide, open);
                        }
                    }
                    Command::Refresh => {
                        if !data.borrow().busy {
                            data.borrow_mut().busy = true;
                            let _ = refresh.send(());
                        }
                    }
                    Command::Dismiss => {
                        if let Some(popup) = &windows.popup {
                            if popup.window().is_visible() && !data.borrow().closing {
                                animate(popup, &data, &slide, false);
                            }
                        }
                    }
                    Command::Settings | Command::Add => {
                        let show_add = matches!(command, Command::Add);
                        if let Some(popup) = &windows.popup {
                            if popup.window().is_visible() && !popup.get_pinned() {
                                animate(popup, &data, &slide, false);
                            }
                        }
                        if let Some(settings) = ensure_settings(&mut windows, &data, &tx) {
                            paint(&windows, &data.borrow());
                            fill(&windows, &data.borrow());
                            settings.show().ok();
                            let _ = settings.window().with_winit_window(|w| {
                                w.set_minimized(false);
                                w.focus_window();
                            });
                            if show_add {
                                settings.invoke_open_add();
                                if !data.borrow().busy {
                                    let _ = refresh.send(());
                                }
                            }
                        }
                    }
                    Command::Select(index) => {
                        let device = data.borrow().scan.devices.get(index).cloned();
                        if let Some(device) = device {
                            data.borrow_mut().config.add(&device);
                            changed = true;
                        }
                    }
                    Command::Remove(index) => {
                        if index < data.borrow().config.devices.len() {
                            data.borrow_mut().config.devices.remove(index);
                            changed = true;
                        }
                    }
                    Command::MoveDevice(id, to) => {
                        changed |= data.borrow_mut().config.move_device(&id, to);
                    }
                    Command::Edit(index) => {
                        let device = data.borrow().config.devices.get(index).cloned();
                        if let (Some(device), Some(settings)) = (device, &windows.settings) {
                            data.borrow_mut().editing = Some(device.id);
                            settings.set_edit_name(device.name.into());
                            settings.set_edit_kind(device.kind as i32);
                            settings.set_edit_error("".into());
                            settings.invoke_open_editor();
                        }
                    }
                    Command::SaveEdit(name, index) => {
                        if let Some(settings) = &windows.settings {
                            let name: String = name.trim().chars().take(80).collect();
                            if name.is_empty() {
                                settings.set_edit_error(
                                    data.borrow().catalog.tr("Enter a device name.").into(),
                                );
                            } else {
                                let mut state = data.borrow_mut();
                                let id = state.editing.clone();
                                if let Some(device) = state
                                    .config
                                    .devices
                                    .iter_mut()
                                    .find(|d| Some(&d.id) == id.as_ref())
                                {
                                    device.name = name;
                                    device.kind = match index {
                                        0 => device::Kind::Mouse,
                                        1 => device::Kind::Keyboard,
                                        2 => device::Kind::Headset,
                                        3 => device::Kind::Gamepad,
                                        _ => device::Kind::Other,
                                    };
                                    changed = true;
                                }
                                settings.invoke_close_editor();
                            }
                        }
                    }
                    Command::Language(index) => {
                        let language = index
                            .checked_sub(1)
                            .and_then(|i| i18n::languages().get(i).cloned())
                            .unwrap_or_default();
                        let mut state = data.borrow_mut();
                        state.config.language = language;
                        state.catalog = i18n::Catalog::load(&state.config.language);
                        changed = true;
                    }
                    Command::Theme(index) => {
                        data.borrow_mut().config.theme = match index {
                            1 => "light",
                            2 => "dark",
                            _ => "system",
                        }
                        .into();
                        changed = true;
                    }
                    Command::Orientation(index) => {
                        data.borrow_mut().config.tray_orientation = index.min(3);
                        changed = true;
                    }
                    Command::Tiles(tiles) => {
                        data.borrow_mut().config.tiles = tiles;
                        changed = true;
                    }
                    Command::Colored(value) => {
                        data.borrow_mut().config.colored_icon = value;
                        changed = true;
                    }
                    Command::Notifications(_) | Command::Threshold(_) | Command::Repeat(_) => {
                        let mut state = data.borrow_mut();
                        match command {
                            Command::Notifications(value) => state.config.notifications = value,
                            Command::Threshold(value) => {
                                state.config.low_threshold = value.min(100)
                            }
                            Command::Repeat(value) => {
                                state.config.repeat_minutes = value.clamp(1, 10080)
                            }
                            _ => unreachable!(),
                        }
                        if !state.busy {
                            state.busy = true;
                            let _ = refresh.send(());
                        }
                        changed = true;
                    }
                    Command::PanelWidth(value) => {
                        data.borrow_mut().config.panel_width = value.clamp(280, 800);
                        changed = true;
                    }
                    Command::HistoryCount(value) => {
                        let mut state = data.borrow_mut();
                        state.config.set_history_count(value);
                        state.config.history_hidden = false;
                        changed = true;
                    }
                    Command::ToggleHistory => {
                        let mut state = data.borrow_mut();
                        state.config.history_hidden = !state.config.history_hidden;
                        changed = true;
                    }
                    Command::DismissNotice(id) => {
                        redraw |= notices::dismiss(
                            &mut data.borrow_mut().config.history,
                            id,
                            Instant::now(),
                        );
                    }
                    Command::TestNotification => {
                        let mut state = data.borrow_mut();
                        if !state.testing_notification {
                            state.testing_notification = true;
                            redraw = true;
                            let title = state.catalog.tr("shinpi notification test");
                            let message = state
                                .catalog
                                .tr("This test bypasses battery levels and notification rules.");
                            let now = SystemTime::now()
                                .duration_since(UNIX_EPOCH)
                                .unwrap_or_default()
                                .as_secs();
                            changed |= state.config.record_notice(message.clone(), now, true);
                            let tx = update_tx.clone();
                            rt_handle.spawn(async move {
                                let result = notify::send(&title, &message)
                                    .await
                                    .map_err(|e| e.to_string());
                                let _ = tx.send(Event::NotificationTested(result));
                            });
                        }
                    }
                    Command::CheckUpdate | Command::AboutOpened => {
                        let automatic = matches!(command, Command::AboutOpened);
                        let allowed = {
                            let state = data.borrow();
                            state
                                .update
                                .can_check(automatic, state.config.auto_check_updates)
                        };
                        if allowed {
                            data.borrow_mut().update = updates::Status::Checking;
                            redraw = true;
                            let tx = update_tx.clone();
                            rt_handle.spawn(async move {
                                let result = tokio::task::spawn_blocking(updates::check)
                                    .await
                                    .unwrap_or(Err(updates::Failure::Worker));
                                let _ = tx.send(Event::UpdateChecked(result));
                            });
                        }
                    }
                    Command::OpenLink(url) => {
                        let tx = update_tx.clone();
                        rt_handle.spawn(async move {
                            let result = updates::open_link(&url).await.map_err(|e| e.to_string());
                            let _ = tx.send(Event::LinkOpened(result));
                        });
                    }
                    Command::LogoTapped => {
                        let mut state = data.borrow_mut();
                        if state.logo_taps.push(Instant::now()) {
                            state.config.dev_tab = !state.config.dev_tab;
                            if !state.config.dev_tab {
                                if let Some(settings) = &windows.settings {
                                    if settings.get_tab_index() == 3 {
                                        settings.set_tab_index(2);
                                    }
                                }
                            }
                            changed = true;
                        }
                    }
                    Command::Metrics(width, height, logo) => {
                        let mut state = data.borrow_mut();
                        state.config.settings_width = width;
                        state.config.settings_height = height;
                        state.config.logo_size = logo;
                        state.config.normalize_metrics();
                        resize_settings(&windows, &state.config);
                        changed = true;
                    }
                    Command::ResetAppearance => {
                        let mut state = data.borrow_mut();
                        state.config.reset_appearance();
                        LOCK_WINDOW_SIZE.set(state.config.lock_window_size);
                        state.catalog = i18n::Catalog::load(&state.config.language);
                        resize_settings(&windows, &state.config);
                        changed = true;
                    }
                    Command::ResetDev => {
                        let mut state = data.borrow_mut();
                        state.config.reset_dev();
                        LOCK_WINDOW_SIZE.set(state.config.lock_window_size);
                        resize_settings(&windows, &state.config);
                        changed = true;
                    }
                    Command::LockWindowSize(locked) => {
                        let mut state = data.borrow_mut();
                        state.config.lock_window_size = locked;
                        LOCK_WINDOW_SIZE.set(locked);
                        resize_settings(&windows, &state.config);
                        changed = true;
                    }
                    Command::AutoCheckUpdates(enabled) => {
                        data.borrow_mut().config.auto_check_updates = enabled;
                        changed = true;
                    }
                    Command::SettingsResized(width, height) => {
                        changed |= data.borrow_mut().config.record_window_size(width, height);
                    }
                    Command::Quit => {
                        let _ = slint::quit_event_loop();
                    }
                    _ => {}
                }
            }
            while let Ok(event) = results.try_recv() {
                redraw = true;
                let mut state = data.borrow_mut();
                match event {
                    Event::NotificationTested(result) => {
                        state.testing_notification = false;
                        state.notification_test = Some(result);
                    }
                    Event::UpdateChecked(result) => {
                        state.update = match result {
                            Ok(Some(version)) => updates::Status::Available(version),
                            Ok(None) => updates::Status::Current,
                            Err(error) => updates::Status::Failed(error),
                        };
                    }
                    Event::LinkOpened(result) => {
                        if let Some(settings) = &windows.settings {
                            settings.set_error(if let Err(error) = result {
                                format!(
                                    "[SHINPI-LINK] {} {error}",
                                    state.catalog.tr("Could not open the link.")
                                )
                                .into()
                            } else {
                                "".into()
                            });
                        }
                    }
                    Event::Started => state.busy = true,
                    Event::Scanned(result, observed_at) => {
                        state.busy = false;
                        changed |= state.config.observe(&result);
                        for (id, message) in
                            notify::due(&state.config, &result, observed_at, &state.catalog)
                        {
                            if state.pending_notifications.insert(id.clone()) {
                                let tx = notification_tx.clone();
                                let title = state.catalog.tr("Low device battery");
                                rt_handle.spawn(async move {
                                    let result = notify::send(&title, &message)
                                        .await
                                        .map(|_| ())
                                        .map_err(|e| e.to_string());
                                    let _ =
                                        tx.send(Event::Notified(id, observed_at, message, result));
                                });
                            }
                        }
                        state.scan = result;
                    }
                    Event::Notified(id, at, message, result) => {
                        state.pending_notifications.remove(&id);
                        match result {
                            Ok(()) => {
                                if let Some(device) =
                                    state.config.devices.iter_mut().find(|d| d.id == id)
                                {
                                    device.last_notified = at;
                                }
                                state.config.record_notice(message, at, false);
                                changed = true;
                                state.notification_error = None;
                            }
                            Err(error) => {
                                state.notification_error = Some(error);
                            }
                        }
                    }
                }
            }
            changed |=
                notices::remove_dismissed(&mut data.borrow_mut().config.history, Instant::now());
            if changed {
                let error = config::save(&data.borrow().config)
                    .err()
                    .map(|e| {
                        format!(
                            "[SHINPI-CONFIG-SAVE] {}",
                            data.borrow()
                                .catalog
                                .trf("Could not save settings: {}", &[&e.to_string()])
                        )
                    })
                    .unwrap_or_default();
                if !error.is_empty() {
                    eprintln!("shinpi: {error}");
                }
                if let Some(settings) = &windows.settings {
                    settings.set_error(error.into());
                }
            }
            let periodic = last_theme.get().elapsed() >= Duration::from_secs(2);
            let refresh_ui = changed || redraw || periodic;
            if refresh_ui {
                last_theme.set(Instant::now());
                let state = data.borrow();
                let visible = windows.visible();
                paint(&visible, &state);
                fill(&visible, &state);
            }
            if refresh_ui {
                let state = data.borrow();
                let cfg = &state.config;
                let signature = (
                    cfg.minimum(),
                    cfg.tray_orientation,
                    cfg.colored_icon,
                    theme::resolved(&cfg.theme, theme::system_dark()) == "dark",
                );
                if last_icon.get() != Some(signature) || changed || redraw {
                    last_icon.set(Some(signature));
                    let icons = icons::tray(signature.0, signature.1, signature.2, signature.3);
                    let summary = if cfg.devices.is_empty() {
                        state.catalog.tr("Add devices")
                    } else {
                        cfg.devices
                            .iter()
                            .map(|d| format!("{}: {}", d.name, state.catalog.reading(&d.reading)))
                            .collect::<Vec<_>>()
                            .join("\n")
                    };
                    let labels =
                        ["Refresh", "Settings", "Quit"].map(|label| state.catalog.tr(label));
                    let tray = tray.clone();
                    rt_handle.spawn(async move {
                        tray.update(move |t| {
                            t.icons = icons;
                            t.summary = summary;
                            t.labels = labels;
                        })
                        .await;
                    });
                }
            }
            if let Some(popup) = &windows.popup {
                let should_close = {
                    let state = data.borrow();
                    popup.window().is_visible()
                        && !state.closing
                        && state
                            .panel_focus
                            .should_dismiss(popup.get_pinned(), Instant::now())
                };
                if should_close {
                    animate(popup, &data, &slide, false);
                }
            }
            sync_notices(&mut windows, &data, &tx);
        },
    );
    if args.iter().any(|a| a == "--window") {
        let _ = sender.send(Command::Toggle);
    }
    slint::run_event_loop_until_quit().map_err(|error| {
        state.borrow().catalog.failure(
            "SHINPI-EVENT-LOOP",
            "Could not run the event loop: {}",
            error,
        )
    })?;
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("shinpi: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod window_tests {
    use super::*;
    #[test]
    fn focus_transfer_within_the_panel_stays_open_and_outside_focus_respects_pin() {
        let mut focus = PanelFocus::default();
        let now = Instant::now();
        let settled = now + Duration::from_millis(160);
        focus.update(false, false, now);
        assert!(!focus.should_dismiss(false, settled));

        focus.update(false, true, now);
        focus.update(false, false, now);
        assert!(!focus.should_dismiss(false, now));
        focus.update(true, true, now);
        assert!(!focus.should_dismiss(false, settled));
        focus.update(false, true, now);
        focus.update(true, false, now);
        assert!(!focus.should_dismiss(false, settled));

        focus.update(false, false, now);
        assert!(focus.should_dismiss(false, settled));
        assert!(!focus.should_dismiss(true, settled));
    }

    #[test]
    fn native_identity_is_set_before_mapping_and_windows_cannot_resize() {
        let popup = window_attributes(winit::window::WindowAttributes::default(), "shinpi-devices");
        let settings = window_attributes(winit::window::WindowAttributes::default(), "");
        assert_eq!(popup.title, "shinpi-devices");
        assert_eq!(settings.title, "shinpi");
        let notices =
            window_attributes(winit::window::WindowAttributes::default(), "shinpi-notices");
        assert_eq!(notices.title, "shinpi-notices");
        assert!(notices.transparent && !notices.resizable && !notices.decorations);
        assert!(!popup.decorations && settings.decorations);
        assert!(!popup.resizable && !settings.resizable);
        assert!(popup.transparent && !settings.transparent);
        LOCK_WINDOW_SIZE.set(false);
        let unlocked = window_attributes(winit::window::WindowAttributes::default(), "");
        assert!(unlocked.resizable);
        let popup = window_attributes(winit::window::WindowAttributes::default(), "shinpi-devices");
        assert!(!popup.resizable && !popup.decorations);
        LOCK_WINDOW_SIZE.set(true);
    }
}
