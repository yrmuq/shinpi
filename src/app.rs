use super::*;
use iced::keyboard::{key::Named, Key};
use iced::window::Event as Win;
use Message::*;

impl App {
    pub fn subscription(&self) -> Subscription<Message> {
        let mut list = vec![iced::event::listen_with(|event, _, id| match event {
            iced::Event::Window(event) => Some(Window(id, event)),
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                Some(Message::Key(id, key, modifiers.shift()))
            }
            iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left)) => {
                Some(CheckInput)
            }
            iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) => {
                Some(Release)
            }
            _ => None,
        })];
        if self.portal_palette.is_none() {
            list.push(iced::time::every(Duration::from_secs(2)).map(|_| ThemePoll));
        }

        // X11 resize events can coalesce and drop the last redraw of a transition.
        if self.backend == Backend::X11 && self.ui.motion.is_some_and(|m| m.height > 0) {
            if let Some(id) = self.ui.panel {
                list.push(
                    iced::time::every(Duration::from_millis(16))
                        .with(id)
                        .map(|(id, _)| Frame(id)),
                );
            }
        }
        if self.ui.config.history.iter().any(notices::Note::closing) {
            list.push(iced::time::every(Duration::from_millis(16)).map(|_| Tick));
        }
        Subscription::batch(list)
    }

    fn refresh(&mut self, manual: bool) {
        if manual || !self.busy {
            self.busy = true;
            let _ = self.refresh.send(manual);
        }
    }
    fn dismiss(&mut self) -> Task<Message> {
        let Some(id) = self.ui.panel.filter(|_| !self.ui.closing()) else {
            return Task::none();
        };
        let animate = self.ui.config.tray_animations && self.backend != Backend::Wayland;
        let height = if animate {
            self.ui.surface().map_or(0, Layout::height)
        } else {
            0
        };
        self.ui.motion = Some(Motion::new(Transition::Close, height, 0));
        if height == 0 && self.layer.is_none() {
            return window::close(id);
        }
        Task::none()
    }

    fn open_panel(&mut self, click: Option<(i32, i32)>) -> Task<Message> {
        if self
            .last_toggle
            .is_some_and(|t| t.elapsed() < Duration::from_millis(220))
        {
            return Task::none();
        }
        self.last_toggle = Some(Instant::now());
        if self.ui.panel.is_some() {
            return self.dismiss();
        }
        if self
            .last_blur
            .is_some_and(|t| t.elapsed() < Duration::from_millis(220))
        {
            return Task::none();
        }
        self.refresh(false);
        self.ui.reload_graphics();
        self.click = click;
        self.history_scroll = 0.;
        self.ui.keyboard_index = None;
        if self.backend == Backend::X11 {
            self.screens = shell::x11_screens();
        }
        let layout = shell::layout(&self.ui.config, &self.screens, self.click);
        let animate = self.ui.config.tray_animations && self.backend != Backend::Wayland;
        let (id, task) = match self.backend {
            Backend::Layer => (Id::unique(), Task::none()),
            Backend::X11 if animate => layout.cropped(1).open(self.backend),
            _ => layout.open(self.backend),
        };
        self.ui.panel = Some(id);
        self.panel_focused = false;
        self.ui.layout = Some(layout);
        self.ui.motion = animate.then(|| Motion::new(Transition::Open, 1, layout.height()));
        task
    }

    fn open_settings(&mut self) -> Task<Message> {
        let dismiss = if self.ui.pinned {
            Task::none()
        } else {
            self.dismiss()
        };
        self.ui.reload_graphics();
        if let Some(id) = self.settings {
            return Task::batch([dismiss, window::minimize(id, false), window::gain_focus(id)]);
        }
        self.languages = i18n::languages()
            .into_iter()
            .map(|name| {
                let label = i18n::language_label(&name);
                (name, label)
            })
            .collect();
        let (w, h) = (
            self.ui.config.settings_width,
            self.ui.config.settings_height,
        );
        let (id, task) = window::open(window::Settings {
            size: Size::new(w as f32, h as f32),
            min_size: Some(Size::new(360., 240.)),
            max_size: Some(Size::new(2200., 1800.)),
            resizable: !self.ui.config.lock_window_size,
            platform_specific: window::settings::PlatformSpecific {
                application_id: crate::channel::ID.into(),
                ..Default::default()
            },
            ..Default::default()
        });
        self.settings = Some(id);
        Task::batch([dismiss, task.discard()])
    }

    fn resize_settings(&mut self) -> Task<Message> {
        let Some(id) = self.settings else {
            return Task::none();
        };
        let cfg = &self.ui.config;
        let size = Size::new(cfg.settings_width as f32, cfg.settings_height as f32);
        let locked = cfg.lock_window_size;
        let minimum = if locked { size } else { Size::new(360., 240.) };
        let maximum = if locked {
            size
        } else {
            Size::new(2200., 1800.)
        };
        Task::batch([
            window::set_resizable(id, !locked),
            window::set_min_size(id, Some(minimum)),
            window::set_max_size(id, Some(maximum)),
            window::resize(id, size),
        ])
    }

    fn relayout(&mut self) -> Task<Message> {
        if let Some(id) = self.ui.panel.filter(|_| !self.ui.closing()) {
            let next = shell::layout(&self.ui.config, &self.screens, self.click);
            let stop = !self.ui.config.tray_animations && self.ui.motion.is_some();
            if self.ui.layout != Some(next) || stop {
                let before = self.ui.surface();
                let previous = self.ui.layout.replace(next);
                if self.backend == Backend::Wayland
                    || !self.ui.config.tray_animations
                    || previous.is_some_and(|p| {
                        p.width != next.width
                            || p.scale != next.scale
                            || (self.layer.is_some() && p.history > next.history)
                    })
                {
                    self.ui.motion = None;
                } else if let (Some(old), Some(previous)) = (before, previous) {
                    if previous.height() != next.height() {
                        let kind = if old.height() < next.devices {
                            Transition::Open
                        } else if self.layer.is_some() && next.history > previous.history {
                            Transition::Notice
                        } else {
                            Transition::History
                        };
                        self.ui.motion = (old.height() != next.height())
                            .then(|| Motion::new(kind, old.height(), next.height()));
                    }
                }
                if self.layer.is_none() {
                    return self.ui.surface().unwrap().resize(self.backend, id);
                }
            }
        }
        Task::none()
    }

    fn frame(&mut self, id: Id) -> Task<Message> {
        if self.ui.panel != Some(id) {
            return Task::none();
        }
        let Some(motion) = &mut self.ui.motion else {
            return Task::none();
        };
        let before = motion.height;
        if !self.ui.config.tray_animations || motion.advance(Instant::now()) {
            if motion.kind == Transition::Close {
                motion.height = 0;
                // Retain the last view and palette until the compositor confirms destruction.
                if self.layer.is_none() {
                    return window::close(id);
                }
                return Task::none();
            }
            self.ui.motion = None;
        }
        if self.layer.is_none() {
            if let Some(surface) = self.ui.surface().filter(|s| s.height() != before) {
                return surface.resize(self.backend, id);
            }
        }
        Task::none()
    }

    fn key(&mut self, id: Id, key: Key, shift: bool) -> Task<Message> {
        if self.ui.panel == Some(id) {
            let mut controls = vec![];
            if self.ui.config.history_enabled() {
                controls.push(ToggleHistory);
            }
            controls.extend([Settings, Pin]);
            if self.ui.config.devices.is_empty() {
                controls.push(Add);
            }
            let header = controls.len();
            if !self.ui.config.history_hidden && self.ui.config.history_enabled() {
                controls.extend(
                    self.ui
                        .config
                        .history
                        .iter()
                        .rev()
                        .map(|n| DismissNotice(n.id)),
                );
            }
            let visible = |index: usize| {
                index < header
                    || (self.ui.motion.is_none()
                        && self
                            .ui
                            .layout
                            .is_some_and(|l| l.card_visible(index - header, self.history_scroll)))
            };
            match key {
                Key::Named(Named::Escape) if !self.ui.pinned => return self.dismiss(),
                Key::Named(Named::Tab) => {
                    let n = controls.len();
                    let current = self
                        .ui
                        .keyboard_index
                        .unwrap_or(if shift { 0 } else { n - 1 })
                        % n;
                    self.ui.keyboard_index = (1..=n)
                        .map(|step| {
                            if shift {
                                (current + n - step) % n
                            } else {
                                (current + step) % n
                            }
                        })
                        .find(|i| visible(*i));
                }
                Key::Named(Named::Enter | Named::Space) => {
                    if let Some(msg) = self
                        .ui
                        .keyboard_index
                        .filter(|i| visible(*i))
                        .and_then(|i| controls.get(i))
                    {
                        return self.update(msg.clone());
                    }
                }
                _ => {}
            }
        } else if self.settings == Some(id) {
            match key {
                Key::Named(Named::Escape) if self.dialog.is_some() => {
                    return self.update(CloseDialog)
                }
                Key::Named(Named::Tab) if shift => {
                    return Task::batch([
                        self.handle(CommitInput),
                        iced::widget::operation::focus_previous(),
                    ])
                }
                Key::Named(Named::Tab) => {
                    return Task::batch([
                        self.handle(CommitInput),
                        iced::widget::operation::focus_next(),
                    ])
                }
                _ => {}
            }
        }
        Task::none()
    }

    fn selected_palette(&self) -> theme::UiPalette {
        let choice = self.ui.config.theme.as_str();
        if !matches!(choice, "light" | "dark") {
            if let Some(palette) = &self.portal_palette {
                return palette.clone();
            }
        }
        theme::system_palette(choice, None)
    }

    fn update_tray(&self) {
        let cfg = &self.ui.config;
        let dark = self.ui.palette.window.is_dark();
        let icons = icons::tray(cfg.minimum(), cfg.tray_orientation, cfg.colored_icon, dark);
        let summary = if cfg.devices.is_empty() {
            self.ui.catalog.tr("Add devices")
        } else {
            cfg.devices
                .iter()
                .map(|d| {
                    format!(
                        "{}: {}",
                        d.display_name(&self.ui.catalog),
                        self.ui.catalog.reading(&d.reading)
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        let labels = ["Refresh", "Settings", "Quit"].map(|s| self.ui.catalog.tr(s));
        let tray = self.tray.clone();
        self.runtime.spawn(async move {
            tray.update(move |t| {
                t.icons = icons;
                t.summary = summary;
                t.labels = labels;
            })
            .await;
        });
    }

    fn check_updates(&mut self, automatic: bool) {
        if self
            .update
            .can_check(automatic, self.ui.config.auto_check_updates)
        {
            self.update = updates::Status::Checking;
            let tx = self.sender.clone();
            self.runtime.spawn(async move {
                let result = tokio::task::spawn_blocking(updates::check)
                    .await
                    .unwrap_or(Err(updates::Failure::Worker));
                let _ = tx.send(Event(crate::Event::UpdateChecked(result)));
            });
        }
    }

    fn background(&mut self, event: crate::Event) -> bool {
        use crate::Event::*;
        match event {
            Started => self.busy = true,
            Scanned(result, at) => {
                self.busy = false;
                let changed = self.ui.config.observe(&result);
                for (id, message) in notify::due(&self.ui.config, &result, at, &self.ui.catalog) {
                    if self.pending_notifications.insert(id.clone()) {
                        let tx = self.sender.clone();
                        let title = self.ui.catalog.tr("Low device battery");
                        let epoch = self.notification_epoch;
                        while self.notification_tasks.try_join_next().is_some() {}
                        self.notification_tasks.spawn_on(
                            async move {
                                let result = notify::send(&title, &message)
                                    .await
                                    .map(|_| ())
                                    .map_err(|e| e.to_string());
                                let _ = tx.send(Event(Notified(epoch, id, at, message, result)));
                            },
                            &self.runtime,
                        );
                    }
                }
                self.scan = result;
                if !changed {
                    self.update_tray();
                }
                return changed;
            }
            Notified(epoch, id, at, message, result) => {
                if epoch != self.notification_epoch {
                    return false;
                }
                self.pending_notifications.remove(&id);
                match result {
                    Ok(()) => {
                        if let Some(d) = self.ui.config.devices.iter_mut().find(|d| d.id == id) {
                            d.last_notified = now();
                            d.notified_at = Some(Instant::now());
                        }
                        self.notification_error = None;
                        if self.ui.config.record_notice(message, at, false) {
                            self.ui.keyboard_index = None;
                        }
                        return true;
                    }
                    Err(e) => self.notification_error = Some(e),
                }
            }
            NotificationTested(epoch, result) => {
                if epoch != self.notification_epoch {
                    return false;
                }
                self.testing_notification = false;
                self.notification_test = Some(result);
            }
            UpdateChecked(result) => {
                self.update = match result {
                    Ok(Some(v)) => updates::Status::Available(v),
                    Ok(None) => updates::Status::Current,
                    Err(e) => updates::Status::Failed(e),
                }
            }
            LinkOpened(result) => {
                self.error = result
                    .err()
                    .map(|e| {
                        format!(
                            "[SHINPI-LINK] {} {e}",
                            self.ui.catalog.tr("Could not open the link.")
                        )
                    })
                    .unwrap_or_default()
            }
        }
        false
    }

    fn test_notice(&mut self) -> bool {
        if !self.ui.config.notifications || self.testing_notification {
            return false;
        }
        self.testing_notification = true;
        let tx = self.sender.clone();
        let title = self.ui.catalog.tr("shinpi notification test");
        let body = self
            .ui
            .catalog
            .tr("This test bypasses battery levels and notification rules.");
        let changed = self.ui.config.record_notice(body.clone(), now(), true);
        if changed {
            self.ui.keyboard_index = None;
        }
        let epoch = self.notification_epoch;
        while self.notification_tasks.try_join_next().is_some() {}
        self.notification_tasks.spawn_on(
            async move {
                let result = notify::send(&title, &body).await.map_err(|e| e.to_string());
                let _ = tx.send(Event(crate::Event::NotificationTested(epoch, result)));
            },
            &self.runtime,
        );
        changed
    }

    fn commit(&mut self) -> Task<Message> {
        self.update_tray();
        self.save_and_relayout()
    }

    fn save_and_relayout(&mut self) -> Task<Message> {
        if let Err(e) = config::save(&self.ui.config) {
            self.error =
                self.ui
                    .catalog
                    .failure("SHINPI-CONFIG-SAVE", "Could not save settings: {}", e);
            eprintln!("{}: {}", crate::channel::NAME, self.error);
        } else if self.error.starts_with("[SHINPI-CONFIG-SAVE]") {
            self.error.clear();
        }
        self.relayout()
    }

    pub fn update(&mut self, msg: Message) -> Task<Message> {
        // Settings-only input must not rebuild a pinned layer.
        let settings_only = match &msg {
            CheckInput
            | Input(_, _)
            | Tab(_)
            | Hover(_)
            | Press(_)
            | Change(Number::SettingsHeight | Number::SettingsWidth | Number::Logo, _) => true,
            Release => self.drag.is_none(),
            Window(id, Win::Resized(_) | Win::Moved(_)) => Some(*id) == self.settings,
            _ => false,
        };
        let was_open = self.ui.panel.is_some();
        let task = self.handle(msg);
        if let Some(layer) = &self.layer {
            if !settings_only && (was_open || self.ui.panel.is_some()) {
                layer.send_replace(self.ui.panel.map(|_| Arc::new(self.ui.clone())));
            }
        }
        task
    }

    fn handle(&mut self, msg: Message) -> Task<Message> {
        let mut resize = false;
        match msg {
            LayerStopped(error) => {
                self.error = self.ui.catalog.failure(
                    "SHINPI-EVENT-LOOP",
                    "Could not run the event loop: {}",
                    error,
                );
                eprintln!("{}: {}", crate::channel::NAME, self.error);
                self.layer = None;
                self.backend = Backend::Wayland;
                if self.ui.panel.take().is_some() {
                    self.last_toggle = None;
                    self.ui.motion = None;
                    return self.open_panel(self.click);
                }
                return Task::none();
            }
            ResizeSettings(direction) => {
                if let Some(id) = self
                    .settings
                    .filter(|_| !self.ui.config.lock_window_size && self.dialog.is_none())
                {
                    return window::drag_resize(id, direction);
                }
                return Task::none();
            }
            HistoryScrolled(offset) => {
                if (offset - self.history_scroll).abs() > 0.01 {
                    self.history_scroll = offset;
                    self.ui.keyboard_index = None;
                }
                return Task::none();
            }
            ShowPanel => {
                self.last_blur = None;
                self.last_toggle = None;
                if let Some(id) = self.ui.panel {
                    if self.ui.closing() {
                        self.reopen_panel = true;
                    } else if self.layer.is_none() {
                        return Task::batch([window::minimize(id, false), window::gain_focus(id)]);
                    }
                    return Task::none();
                }
                return self.open_panel(None);
            }
            Toggle(p, token) => {
                self.ui.activation = token.map(Arc::from);
                return self.open_panel(p);
            }
            Pin => {
                self.ui.pinned = !self.ui.pinned;
                return Task::none();
            }
            Refresh => {
                self.refresh(true);
                return Task::none();
            }
            Settings => return self.open_settings(),
            Add => {
                self.dialog = Some(Dialog::Add);
                self.refresh(true);
                return self.open_settings();
            }
            Quit => return iced::exit(),
            Shell(event) => {
                match event {
                    ShellEvent::OutputAdded(o) | ShellEvent::OutputUpdated(o) => {
                        self.screens.retain(|m| m.id != o.id);
                        let size = o.logical_size.or_else(|| {
                            o.modes.iter().find(|m| m.current).map(|m| {
                                let s = o.scale_factor.max(1);
                                (m.dimensions.0 / s, m.dimensions.1 / s)
                            })
                        });
                        if let Some(size) = size {
                            self.screens.push(Screen {
                                id: o.id,
                                origin: o.logical_position.unwrap_or(o.location),
                                size,
                            });
                        }
                    }
                    ShellEvent::OutputRemoved(o) => self.screens.retain(|m| m.id != o.id),
                    _ => return Task::none(),
                }
                return self.relayout();
            }
            Mapped(id) => {
                if self.ui.panel == Some(id) && self.backend == Backend::X11 {
                    return window::gain_focus(id);
                }
                return Task::none();
            }
            CheckBlur(id, at) => {
                if self.ui.panel == Some(id) && self.last_blur == Some(at) && !self.ui.pinned {
                    return self.dismiss();
                }
                return Task::none();
            }
            Window(id, event) => match event {
                Win::Focused if self.ui.panel == Some(id) => {
                    self.panel_focused = true;
                    self.last_blur = None;
                    return Task::none();
                }
                Win::Unfocused if self.settings == Some(id) => return self.handle(CommitInput),
                Win::Closed => {
                    if self.ui.panel == Some(id) {
                        self.ui.panel = None;
                        self.ui.motion = None;
                        self.ui.layout = None;
                        if std::mem::take(&mut self.reopen_panel) {
                            return self.handle(ShowPanel);
                        }
                    }
                    if self.settings == Some(id) {
                        self.settings = None;
                        self.languages.clear();
                        self.dialog = None;
                        self.drag = None;
                        if self.ui.panel.is_none() {
                            self.ui.graphics.clear();
                        }
                        return self.handle(CommitInput);
                    }
                    if self.settings.is_none() && self.ui.panel.is_none() {
                        self.ui.graphics.clear();
                    }
                    return Task::none();
                }
                Win::Unfocused if self.ui.panel == Some(id) && !self.ui.pinned => {
                    // X11 may report the initial unfocused state before the WM grants focus.
                    if self.backend == Backend::X11 && !self.panel_focused {
                        return Task::none();
                    }
                    // Seat changes can produce a leave/enter pair on the same surface.
                    let at = Instant::now();
                    self.last_blur = Some(at);
                    return Task::perform(
                        async { tokio::time::sleep(Duration::from_millis(75)).await },
                        move |_| CheckBlur(id, at),
                    );
                }
                Win::Resized(size) if self.settings == Some(id) => {
                    if self.ui.config.lock_window_size {
                        return Task::none();
                    }
                    if self
                        .ui
                        .config
                        .record_window_size(size.width.round() as u32, size.height.round() as u32)
                    {
                        return self.save_and_relayout();
                    }
                    return Task::none();
                }
                _ => return Task::none(),
            },
            Message::Key(id, k, shift) => return self.key(id, k, shift),
            ThemePoll | SystemPalette(_) => {
                if let SystemPalette(portal) = msg {
                    self.portal_palette = portal;
                }
                let palette = self.selected_palette();
                let changed = self.ui.palette != palette;
                self.ui.palette = palette;
                if changed {
                    self.update_tray();
                }
                if changed && (self.ui.panel.is_some() || self.settings.is_some()) {
                    self.ui.reload_graphics();
                }
                return Task::none();
            }
            Frame(id) => return self.frame(id),
            Tick => {
                if notices::remove_dismissed(&mut self.ui.config.history, Instant::now()) {
                    return self.save_and_relayout();
                }
                return Task::none();
            }
            Event(event) => {
                if !self.background(event) {
                    return Task::none();
                }
            }
            Tab(tab) => {
                self.tab = tab;
                self.drag = None;
                self.input = None;
                if tab == 2 {
                    self.check_updates(true);
                }
                return Task::none();
            }
            Select(id) => {
                if let Some(d) = self.scan.devices.iter().find(|d| d.id == id) {
                    self.ui.config.add(d);
                }
            }
            Remove(id) => self.ui.config.devices.retain(|d| d.id != id),
            Press(id) => {
                if let Some(i) = self.ui.config.devices.iter().position(|d| d.id == id) {
                    self.drag = Some((id, i));
                }
                return Task::none();
            }
            Hover(i) => {
                if let Some((_, to)) = &mut self.drag {
                    *to = i;
                }
                return Task::none();
            }
            Release => {
                let Some((id, i)) = self.drag.take() else {
                    return Task::none();
                };
                if !self.ui.config.move_device(&id, i) {
                    return Task::none();
                }
            }
            Diagnostics => {
                self.dialog = Some(Dialog::Diagnostics);
                return Task::none();
            }
            CloseDialog => {
                self.dialog = None;
                self.edit_error.clear();
                return Task::none();
            }
            Edit(id) => {
                if let Some(d) = self.ui.config.devices.iter().find(|d| d.id == id) {
                    self.editing = id;
                    self.edit_name = d.display_name(&self.ui.catalog);
                    self.edit_kind = d.kind as usize;
                    self.edit_error.clear();
                    self.dialog = Some(Dialog::Edit);
                }
                return Task::none();
            }
            EditName(name) => {
                self.edit_name = name;
                return Task::none();
            }
            EditKind(index) => {
                self.edit_kind = index;
                return Task::none();
            }
            SaveEdit => {
                let name: String = self.edit_name.trim().chars().take(80).collect();
                if name.is_empty() {
                    self.edit_error = self.ui.catalog.tr("Enter a device name.");
                    return Task::none();
                }
                if let Some(d) = self
                    .ui
                    .config
                    .devices
                    .iter_mut()
                    .find(|d| d.id == self.editing)
                {
                    use device::Kind::*;
                    if name != d.display_name(&self.ui.catalog) {
                        d.name = name;
                        d.generated = None;
                    }
                    d.kind =
                        [Mouse, Keyboard, Headset, Gamepad, Other, Phone][self.edit_kind.min(5)];
                }
                self.dialog = None;
            }
            Language(i) => {
                self.ui.config.language = i
                    .checked_sub(1)
                    .and_then(|i| self.languages.get(i).map(|(name, _)| name.clone()))
                    .unwrap_or_default();
                self.ui.catalog = Arc::new(i18n::Catalog::load(&self.ui.config.language));
            }
            Theme(i) => {
                self.ui.config.theme = ["system", "light", "dark"][i.min(2)].into();
                self.ui.palette = self.selected_palette();
                self.ui.reload_graphics();
            }
            Tiles(v) => self.ui.config.tiles = v,
            TrayAnimations(enabled) => self.ui.config.tray_animations = enabled,
            Position(i) => self.ui.config.panel_position = i.min(8) as u8,
            Orientation(i) => self.ui.config.tray_orientation = i.min(3) as u8,
            Colored(v) => self.ui.config.colored_icon = v,
            Autostart(enabled) => {
                if let Err(e) = config::apply_autostart(enabled, &config::autostart_path(), true) {
                    self.error = self.ui.catalog.failure(
                        "SHINPI-AUTOSTART",
                        "Could not write autostart: {}",
                        self.ui.catalog.message(&e.to_string()),
                    );
                    return Task::none();
                }
                self.ui.config.autostart = enabled;
            }
            Notifications(v) => {
                self.ui.config.set_notifications(v);
                self.ui.keyboard_index = None;
                if !v {
                    self.notification_epoch += 1;
                    self.notification_tasks.abort_all();
                    self.pending_notifications.clear();
                    self.testing_notification = false;
                    self.notification_test = None;
                    self.notification_error = None;
                }
                self.refresh(true);
            }
            CheckUpdate => {
                self.check_updates(false);
                return Task::none();
            }
            TestNotification => {
                if self.test_notice() {
                    return self.save_and_relayout();
                }
                return Task::none();
            }
            AutoCheckUpdates(v) => self.ui.config.auto_check_updates = v,
            OpenLink(url) => {
                let tx = self.sender.clone();
                self.runtime.spawn(async move {
                    let result = updates::open_link(&url).await.map_err(|e| e.to_string());
                    let _ = tx.send(Event(crate::Event::LinkOpened(result)));
                });
                return Task::none();
            }
            LogoTapped => {
                if !self.logo_taps.push(Instant::now()) {
                    return Task::none();
                }
                self.ui.config.dev_tab = !self.ui.config.dev_tab;
                if !self.ui.config.dev_tab && self.tab == 3 {
                    self.tab = 2;
                }
            }
            Icons => {
                self.icons_expanded = !self.icons_expanded;
                return Task::none();
            }
            Input(n, s) => {
                if s.len() <= 5 && s.bytes().all(|b| b.is_ascii_digit()) {
                    self.input = Some((n, s));
                }
                return Task::none();
            }
            CheckInput => {
                if let Some((n, _)) = self.input {
                    return iced::widget::operation::is_focused(format!("{n:?}"))
                        .map(move |focused| InputFocus(n, focused));
                }
                return Task::none();
            }
            InputFocus(n, focused) => {
                if !focused && self.input.as_ref().is_some_and(|(key, _)| *key == n) {
                    return self.handle(CommitInput);
                }
                return Task::none();
            }
            CommitInput => {
                if let Some((n, s)) = self.input.take() {
                    if let Ok(v) = s.parse() {
                        return self.update(Change(n, v));
                    }
                }
                return Task::none();
            }
            Change(n, v) => {
                self.input = None;
                match n {
                    Number::PanelScale => self.ui.config.set_panel_scale(v),
                    Number::TileColumns => self.ui.config.set_tile_columns(v),
                    Number::History => {
                        self.ui.config.set_history_count(v);
                        self.ui.config.history_hidden = false;
                    }
                    Number::Threshold => {
                        self.ui.config.low_threshold = v.min(100) as u8;
                        self.refresh(true);
                    }
                    Number::Repeat => {
                        self.ui.config.repeat_minutes = v.clamp(1, 10080);
                        self.refresh(true);
                    }
                    Number::SettingsWidth => {
                        self.ui.config.settings_width = v.clamp(360, 2200);
                        resize = true;
                    }
                    Number::SettingsHeight => {
                        self.ui.config.settings_height = v.clamp(240, 1800);
                        resize = true;
                    }
                    Number::Logo => self.ui.config.logo_size = v.clamp(32, 256),
                }
            }
            ResetAppearance => {
                self.ui.config.reset_appearance();
                self.ui.catalog = Arc::new(i18n::Catalog::load(&self.ui.config.language));
                self.ui.palette = self.selected_palette();
                self.ui.reload_graphics();
                self.input = None;
                resize = true;
            }
            ResetDev => {
                self.ui.config.reset_dev();
                self.input = None;
                resize = true;
            }
            LockWindowSize(v) => {
                self.ui.config.lock_window_size = v;
                resize = true;
            }
            ToggleHistory if !self.ui.config.history_enabled() => return Task::none(),
            ToggleHistory => {
                self.ui.config.history_hidden = !self.ui.config.history_hidden;
                return self.save_and_relayout();
            }
            DismissNotice(id) if !self.ui.config.tray_animations => {
                self.ui.keyboard_index = None;
                self.ui.config.history.retain(|n| n.id != id);
                return self.save_and_relayout();
            }
            DismissNotice(id) => {
                self.ui.keyboard_index = None;
                notices::dismiss(&mut self.ui.config.history, id, Instant::now());
                return Task::none();
            }
            _ => return Task::none(),
        }
        let save = self.commit();
        if resize {
            Task::batch([save, self.resize_settings()])
        } else {
            save
        }
    }
}
