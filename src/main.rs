mod about;
mod app;
mod channel;
mod config;
mod device;
mod hid;
mod i18n;
mod icons;
mod instance;
mod layer;
mod motion;
mod notices;
mod notify;
mod protocols;
mod shell;
mod system;
mod theme;
mod tray;
mod ui;
mod updates;
mod viewport;

use iced::{
    window::{self, Id},
    Size, Subscription, Task,
};
use iced_exwlshell::{
    settings::{ExWlSettings, LayerShellSettings, StartMode},
    shell::ShellEvent,
    to_exwlshell_message,
};
use motion::{Kind as Transition, Motion};
use shell::{Backend, Layout, Screen};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dialog {
    Add,
    Edit,
    Diagnostics,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Number {
    PanelScale,
    TileColumns,
    History,
    Threshold,
    Repeat,
    SettingsWidth,
    SettingsHeight,
    Logo,
}

#[to_exwlshell_message]
#[derive(Debug, Clone)]
enum Message {
    Toggle(Option<(i32, i32)>, Option<String>),
    Pin,
    Refresh,
    ShowPanel,
    ResizeSettings(window::Direction),
    HistoryScrolled(f32),
    Settings,
    Quit,
    CheckUpdate,
    TestNotification,
    AutoCheckUpdates(bool),
    OpenLink(String),
    LogoTapped,
    ResetAppearance,
    ResetDev,
    LockWindowSize(bool),
    Add,
    Select(String),
    Edit(String),
    Remove(String),
    SaveEdit,
    EditName(String),
    EditKind(usize),
    Language(usize),
    Theme(usize),
    Tiles(bool),
    Orientation(usize),
    Colored(bool),
    Autostart(bool),
    Notifications(bool),
    Position(usize),
    TrayAnimations(bool),
    ToggleHistory,
    DismissNotice(i32),
    Tab(usize),
    CloseDialog,
    Diagnostics,
    Icons,
    Change(Number, u32),
    Input(Number, String),
    CommitInput,
    CheckInput,
    CheckBlur(Id, Instant),
    InputFocus(Number, bool),
    LayerStopped(String),
    Press(String),
    Hover(usize),
    Release,
    Mapped(Id),
    Window(Id, iced::window::Event),
    Key(Id, iced::keyboard::Key, bool),
    Render(Option<Arc<Panel>>),
    Shell(ShellEvent),
    Event(Event),
    Frame(Id),
    Tick,
    ThemePoll,
    SystemPalette(Option<theme::UiPalette>),
}

#[derive(Clone, Debug)]
enum Event {
    Started,
    Scanned(device::Scan, u64),
    UpdateChecked(Result<Option<String>, updates::Failure>),
    LinkOpened(Result<(), String>),
    Notified(u64, String, u64, String, Result<(), String>),
    NotificationTested(u64, Result<u32, String>),
}

async fn scan(scanner: &mut hid::Scanner, manual: bool) -> device::Scan {
    let mut worker = std::mem::take(scanner);
    let data = system::scan().await;
    let result = tokio::task::spawn_blocking(move || {
        let mut hid = device::Scan::default();
        worker.scan(&mut hid, manual);
        (hid, worker)
    })
    .await;
    merge_readings(data, scanner, result)
}

fn merge_readings(
    mut data: device::Scan,
    scanner: &mut hid::Scanner,
    result: Result<(device::Scan, hid::Scanner), impl std::fmt::Display>,
) -> device::Scan {
    match result {
        Ok((hid, worker)) => {
            *scanner = worker;
            data.devices.extend(hid.devices);
            data.warnings.extend(hid.warnings);
        }
        Err(e) => data
            .warnings
            .push(format!("[SHINPI-HID-SCAN] HID scan failed: {e}")),
    }
    data.devices
        .sort_by_key(|d| (d.name.to_lowercase(), d.source.clone(), d.id.clone()));
    data
}

async fn next_refresh(rx: &mut tokio::sync::mpsc::UnboundedReceiver<bool>) -> Option<bool> {
    let mut manual = match tokio::time::timeout(Duration::from_secs(60), rx.recv()).await {
        Ok(request) => request?,
        Err(_) => false,
    };
    while let Ok(force) = rx.try_recv() {
        manual |= force;
    }
    Some(manual)
}

fn notification_error(catalog: &i18n::Catalog, detail: &str) -> String {
    format!(
        "[SHINPI-NOTIFY] {}",
        catalog.trf("Notifications unavailable: {}", &[detail])
    )
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
#[derive(Clone)]
struct Panel {
    font: iced::Font,
    font_size: iced::Pixels,
    activation: Option<Arc<str>>,
    panel: Option<Id>,
    layout: Option<Layout>,
    config: config::Config,
    catalog: Arc<i18n::Catalog>,
    pinned: bool,
    palette: theme::UiPalette,
    graphics: HashMap<&'static str, icons::ThemeIcon>,
    motion: Option<Motion>,
    keyboard_index: Option<usize>,
}
impl Panel {
    fn surface(&self) -> Option<Layout> {
        self.layout.map(|l| match self.motion {
            Some(m) if m.height > 0 => l.cropped(m.height),
            _ => l,
        })
    }
    fn closing(&self) -> bool {
        self.motion.is_some_and(|m| m.kind == Transition::Close)
    }
}
impl std::fmt::Debug for Panel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Panel")
            .field("layout", &self.layout)
            .finish_non_exhaustive()
    }
}

struct App {
    portal_palette: Option<theme::UiPalette>,
    backend: Backend,
    ui: Panel,
    settings: Option<Id>,
    languages: Vec<(String, String)>,
    layer: Option<tokio::sync::watch::Sender<Option<Arc<Panel>>>>,
    click: Option<(i32, i32)>,
    screens: Vec<Screen>,
    scan: device::Scan,
    tray: ksni::Handle<tray::Tray>,
    refresh: UnboundedSender<bool>,
    notification_tasks: tokio::task::JoinSet<()>,
    runtime: tokio::runtime::Handle,
    sender: UnboundedSender<Message>,
    notification_epoch: u64,
    pending_notifications: HashSet<String>,
    notification_error: Option<String>,
    notification_test: Option<Result<u32, String>>,
    testing_notification: bool,
    update: updates::Status,
    logo_taps: about::LogoTaps,
    busy: bool,
    tab: usize,
    dialog: Option<Dialog>,
    editing: String,
    edit_name: String,
    edit_kind: usize,
    edit_error: String,
    error: String,
    icons_expanded: bool,
    input: Option<(Number, String)>,
    drag: Option<(String, usize)>,
    last_blur: Option<Instant>,
    panel_focused: bool,
    history_scroll: f32,
    reopen_panel: bool,
    last_toggle: Option<Instant>,
}

fn argument(args: &[String]) -> Option<&str> {
    match args {
        [] => Some(""),
        [value]
            if matches!(
                value.as_str(),
                "--window" | "--settings" | "--once" | "--help" | "--print-udev-rules"
            ) =>
        {
            Some(value)
        }
        _ => None,
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let initial = config::load();
    let catalog = i18n::Catalog::load(initial.as_ref().map_or("", |cfg| &cfg.language));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = argument(&args).ok_or_else(|| {
        format!(
            "[SHINPI-ARGUMENT] {}",
            catalog.tr("Use at most one supported option. See --help.")
        )
    })?;
    if mode == "--help" {
        println!("{} [--window | --settings | --once | --print-udev-rules]\n  --window             {}\n  --settings           {}\n  --once               {}\n  --print-udev-rules   {}\n  --help               {}",
            crate::channel::NAME, catalog.tr("Open the popup at startup"), catalog.tr("Open settings"), catalog.tr("Print current readings as JSON without starting the GUI"),
            catalog.tr("Print access rules for supported HID devices"), catalog.tr("Show help"));
        return Ok(());
    }
    if mode == "--print-udev-rules" {
        print!(
            "{}",
            include_str!(concat!(env!("OUT_DIR"), "/70-shinpi.rules"))
        );
        return Ok(());
    }
    let runtime = tokio::runtime::Runtime::new().map_err(|error| {
        catalog.failure(
            "SHINPI-RUNTIME",
            "Could not start background work: {}",
            error,
        )
    })?;
    if mode == "--once" {
        println!(
            "{}",
            serde_json::to_string_pretty(
                &runtime.block_on(scan(&mut hid::Scanner::default(), true))
            )
            .map_err(|error| {
                catalog.failure(
                    "SHINPI-READINGS-OUTPUT",
                    "Could not encode device readings: {}",
                    error,
                )
            })?
        );
        return Ok(());
    }
    drop(initial);
    let Some((_lock, listener)) = instance::acquire(mode, &catalog)? else {
        return Ok(());
    };

    let backend = shell::backend();
    let (sender, commands) = unbounded_channel();
    let (refresh, mut refresh_rx) = unbounded_channel();
    let mut cfg = config::load().map_err(|error| error.message(&catalog))?;
    let mut changed = cfg.restore_intervals(now());
    if !cfg.notifications && !cfg.history.is_empty() {
        cfg.history.clear();
        changed = true;
    }
    if changed {
        config::save(&cfg)
            .map_err(|e| catalog.failure("SHINPI-CONFIG-SAVE", "Could not save settings: {}", e))?;
    }
    if cfg.autostart {
        match config::apply_autostart(true, &config::autostart_path(), false) {
            Ok(active) => cfg.autostart = active,
            Err(e) => eprintln!(
                "{}",
                catalog.failure("SHINPI-AUTOSTART", "Could not write autostart: {}", e)
            ),
        }
    }
    runtime.spawn(instance::listen(listener, sender.clone()));
    let palette = theme::system_palette(&cfg.theme, None);
    let dark = palette.window.is_dark();
    let tray = runtime
        .block_on(async {
            use ksni::TrayMethods;
            tray::Tray {
                sender: sender.clone(),
                icons: icons::tray(cfg.minimum(), cfg.tray_orientation, cfg.colored_icon, dark),
                summary: catalog.tr("Scanning for devices…"),
                labels: ["Refresh", "Settings", "Quit"].map(|s| catalog.tr(s)),
            }
            .assume_sni_available(true)
            .disable_dbus_name(config::in_flatpak())
            .spawn()
            .await
        })
        .map_err(|error| {
            catalog.failure("SHINPI-TRAY", "Could not start the tray service: {}", error)
        })?;
    runtime.spawn(theme::portal::watch(sender.clone()));
    let tx = sender.clone();
    runtime.spawn(async move {
        let mut scanner = hid::Scanner::default();
        let mut manual = false;
        loop {
            if tx.send(Message::Event(Event::Started)).is_err() {
                break;
            }
            let result = scan(&mut scanner, manual).await;
            if tx
                .send(Message::Event(Event::Scanned(result, now())))
                .is_err()
            {
                break;
            }
            let Some(force) = next_refresh(&mut refresh_rx).await else {
                break;
            };
            manual = force;
        }
    });
    let font = theme::system_font();
    let settings = iced::Settings {
        id: Some(crate::channel::ID.into()),
        default_text_size: font.size_px.into(),
        default_font: iced::Font {
            family: iced::font::Family::Name(Box::leak(font.family.into_boxed_str())),
            weight: match font.weight {
                0..=349 => iced::font::Weight::Light,
                550.. => iced::font::Weight::Bold,
                _ => iced::font::Weight::Normal,
            },
            ..Default::default()
        },
        ..Default::default()
    };
    let font = settings.default_font;
    let font_size = settings.default_text_size;
    let layer = (backend == Backend::Layer).then(|| layer::start(settings.clone(), sender.clone()));
    if mode == "--window" {
        let _ = sender.send(Message::ShowPanel);
    } else if mode == "--settings" {
        let _ = sender.send(Message::Settings);
    }
    let handle = runtime.handle().clone();
    let commands = std::cell::RefCell::new(Some(commands));
    let boot = move || {
        let commands = commands.take().expect("single event loop");
        let task = Task::run(
            iced::futures::stream::unfold(commands, |mut rx| async move {
                rx.recv().await.map(|msg| (msg, rx))
            }),
            std::convert::identity,
        );
        let app = App {
            backend,
            settings: None,
            languages: Vec::new(),
            click: None,
            screens: vec![],
            portal_palette: None,
            layer: layer.clone(),
            scan: Default::default(),
            ui: Panel {
                font,
                font_size,
                activation: None,
                panel: None,
                layout: None,
                pinned: false,
                config: cfg.clone(),
                catalog: Arc::new(i18n::Catalog::load(&cfg.language)),
                palette: palette.clone(),
                graphics: HashMap::new(),
                motion: None,
                keyboard_index: None,
            },
            tray: tray.clone(),
            refresh: refresh.clone(),
            notification_tasks: Default::default(),
            runtime: handle.clone(),
            sender: sender.clone(),
            notification_epoch: 0,
            pending_notifications: Default::default(),
            notification_error: None,
            notification_test: None,
            testing_notification: false,
            update: Default::default(),
            logo_taps: Default::default(),
            busy: true,
            tab: 0,
            dialog: None,
            editing: String::new(),
            edit_name: String::new(),
            edit_kind: 0,
            edit_error: String::new(),
            error: String::new(),
            icons_expanded: false,
            input: None,
            drag: None,
            last_blur: None,
            panel_focused: false,
            history_scroll: 0.,
            reopen_panel: false,
            last_toggle: None,
        };
        (app, task)
    };
    let result = iced::daemon(boot, App::update, App::view)
        .settings(settings)
        .title(|app: &App, id| {
            if app.ui.panel == Some(id) {
                crate::channel::TITLE.to_string()
            } else {
                crate::channel::NAME.to_string()
            }
        })
        .subscription(App::subscription)
        .scale_factor(|app: &App, id| app.ui.scale_factor(id))
        .theme(|app: &App, id| app.ui.theme(id))
        .style(|app: &App, t| app.ui.style(t))
        .run();
    result
        .map_err(|e| catalog.failure("SHINPI-EVENT-LOOP", "Could not run the event loop: {}", e))?;
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{}: {error}", crate::channel::NAME);
        std::process::exit(1);
    }
}

#[cfg(test)]
mod startup_tests {
    use super::*;

    #[test]
    fn manual_requests_during_a_scan_share_one_forced_retry() {
        let (tx, mut rx) = unbounded_channel();
        for manual in [false, true, true, false] {
            tx.send(manual).unwrap();
        }
        let runtime = tokio::runtime::Runtime::new().unwrap();
        assert_eq!(runtime.block_on(next_refresh(&mut rx)), Some(true));
        assert!(rx.is_empty());
        tx.send(false).unwrap();
        assert_eq!(runtime.block_on(next_refresh(&mut rx)), Some(false));
        drop(tx);
        assert_eq!(runtime.block_on(next_refresh(&mut rx)), None);
    }

    #[test]
    fn hid_worker_failure_preserves_system_devices_and_warnings() {
        let mut data = device::Scan::default();
        data.insert(device::Device::new(
            "one".into(),
            "Pad".into(),
            device::Kind::Gamepad,
            "UPower",
        ));
        data.warnings.push("system warning".into());
        let output = merge_readings(data, &mut hid::Scanner::default(), Err("worker failed"));
        assert_eq!(output.devices[0].source, "UPower");
        assert_eq!(output.warnings[0], "system warning");
        assert!(output.warnings[1].starts_with("[SHINPI-HID-SCAN]"));
    }

    #[test]
    fn exclusive_commands_reject_mixed_and_unknown_options() {
        assert_eq!(super::argument(&[]), Some(""));
        for option in [
            "--window",
            "--settings",
            "--help",
            "--once",
            "--print-udev-rules",
        ] {
            assert_eq!(super::argument(&[option.into()]), Some(option));
            assert_eq!(super::argument(&["--bad".into(), option.into()]), None);
            assert_eq!(super::argument(&[option.into(), "--bad".into()]), None);
            assert_eq!(super::argument(&[option.into(), "--once".into()]), None);
        }
    }
}
