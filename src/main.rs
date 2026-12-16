mod about;
mod app;
mod config;
mod device;
mod hid;
mod i18n;
mod icons;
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
    fs::File,
    os::fd::AsRawFd,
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
    match tokio::task::spawn_blocking(move || {
        let mut data = data;
        worker.scan(&mut data, manual);
        data.devices
            .sort_by_key(|d| (d.name.to_lowercase(), d.source.clone(), d.id.clone()));
        (data, worker)
    })
    .await
    {
        Ok((data, worker)) => {
            *scanner = worker;
            data
        }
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
    last_toggle: Option<Instant>,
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
        print!(
            "{}",
            include_str!(concat!(env!("OUT_DIR"), "/70-shinpi.rules"))
        );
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

    let backend = shell::backend();
    let (sender, commands) = unbounded_channel();
    let (refresh, mut refresh_rx) = unbounded_channel();
    let mut cfg = config::load();
    if !cfg.notifications && !cfg.history.is_empty() {
        cfg.history.clear();
        config::save(&cfg)
            .map_err(|e| catalog.failure("SHINPI-CONFIG-SAVE", "Could not save settings: {}", e))?;
    }
    if cfg.autostart {
        if let Err(e) = config::apply_autostart(true, &config::autostart_path()) {
            eprintln!(
                "{}",
                catalog.failure("SHINPI-AUTOSTART", "Could not write autostart: {}", e)
            );
        }
    }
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
            manual = match tokio::time::timeout(Duration::from_secs(60), refresh_rx.recv()).await {
                Ok(None) => break,
                Ok(Some(force)) => force,
                Err(_) => false,
            };
            while let Ok(force) = refresh_rx.try_recv() {
                manual |= force;
            }
        }
    });
    let font = theme::system_font();
    let settings = iced::Settings {
        id: Some("io.github.yrmuq.shinpi".into()),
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
    if args.iter().any(|a| a == "--window") {
        let _ = sender.send(Message::Toggle(None, None));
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
            last_toggle: None,
        };
        (app, task)
    };
    let result = iced::daemon(boot, App::update, App::view)
        .settings(settings)
        .title(|app: &App, id| {
            if app.ui.panel == Some(id) {
                "shinpi-devices".to_string()
            } else {
                "shinpi".to_string()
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
        eprintln!("shinpi: {error}");
        std::process::exit(1);
    }
}
