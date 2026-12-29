use crate::{config::Config, Message};
use iced::{window, Point, Size, Task};
use iced_exwlshell::reexport::{Anchor, LayerSize, Margin, NewLayerShellSettings, OutputOption};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, OnceLock,
};
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{
    globals::registry_queue_init, protocol::wl_registry, Connection, Dispatch, QueueHandle,
};
use x11rb::{connection::Connection as _, protocol::randr::ConnectionExt as _};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Layer,
    Wayland,
    X11,
}

struct Registry;
impl Dispatch<wl_registry::WlRegistry, wayland_client::globals::GlobalListContents> for Registry {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &wayland_client::globals::GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

pub use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1 as Activation;
wayland_client::delegate_noop!(Registry: ignore Activation);

use wayland_protocols::wp::alpha_modifier::v1::client::{
    wp_alpha_modifier_surface_v1::WpAlphaModifierSurfaceV1 as AlphaSurface,
    wp_alpha_modifier_v1::WpAlphaModifierV1 as AlphaManager,
};
wayland_client::delegate_noop!(Registry: ignore AlphaManager);
wayland_client::delegate_noop!(Registry: ignore AlphaSurface);

#[derive(Clone)]
pub struct Fade {
    manager: AlphaManager,
    queue: QueueHandle<Registry>,
    surface: Arc<OnceLock<AlphaSurface>>,
}
impl Fade {
    fn attach(&self, surface: &WlSurface) {
        self.surface
            .get_or_init(|| self.manager.get_surface(surface, &self.queue, ()));
    }

    pub fn apply(&self, panel: &crate::Panel) -> Option<Layout> {
        let alpha = self.surface.get()?;
        let layout = panel.layout?;
        let (height, opacity) = match panel.motion {
            Some(m) if m.height > 0 => {
                let line = iced::advanced::text::LineHeight::default().to_absolute(panel.font_size);
                m.slide(layout.height(), line.0 * layout.scale)
            }
            _ => (layout.height(), u32::MAX),
        };
        alpha.set_multiplier(opacity);
        Some(layout.cropped(height))
    }

    pub fn detach(&mut self) {
        if let Some(alpha) = std::mem::take(&mut self.surface).get() {
            alpha.destroy();
        }
    }
}

pub fn protocols() -> (Option<Activation>, Option<Fade>) {
    let connection = iced_exwlshell::get_wlconnection();
    let Ok((globals, queue)) = registry_queue_init::<Registry>(&connection) else {
        return (None, None);
    };
    let queue = queue.handle();
    let activation = globals.bind(&queue, 1..=1, ()).ok();
    let fade = globals.bind(&queue, 1..=1, ()).ok().map(|manager| Fade {
        manager,
        queue,
        surface: Default::default(),
    });
    (activation, fade)
}

fn with_surface(
    id: window::Id,
    f: impl FnOnce(Option<WlSurface>) + Send + 'static,
) -> Task<Message> {
    use raw_window_handle::RawWindowHandle;
    use wayland_client::{backend::ObjectId, Proxy};
    window::run(id, move |window| {
        let surface = || {
            let handle = window.window_handle().ok()?;
            let RawWindowHandle::Wayland(raw) = handle.as_raw() else {
                return None;
            };
            // SAFETY: window::run borrows the live layer surface and no raw handle escapes.
            let object =
                unsafe { ObjectId::from_ptr(WlSurface::interface(), raw.surface.as_ptr().cast()) }
                    .ok()?;
            WlSurface::from_id(&iced_exwlshell::get_wlconnection(), object).ok()
        };
        f(surface());
    })
    .discard()
}

// Pass the tray's one-shot activation token to the mapped layer without grabbing the keyboard.
pub fn activate(id: window::Id, protocol: Activation, token: Arc<str>) -> Task<Message> {
    with_surface(id, move |surface| {
        if let Some(surface) = surface {
            protocol.activate(token.to_string(), &surface);
        }
    })
}

// Wait for the compositor before moving a bottom-anchored surface with its previous buffer.
pub fn next_frame(
    id: window::Id,
    sender: tokio::sync::mpsc::UnboundedSender<Message>,
    fade: Option<Fade>,
    pending: Arc<AtomicBool>,
) -> Task<Message> {
    use wayland_client::{
        backend::{self, ObjectData, ObjectId},
        protocol::{wl_callback::WlCallback, wl_surface},
        Proxy,
    };
    struct Frame {
        id: window::Id,
        sender: tokio::sync::mpsc::UnboundedSender<Message>,
        pending: Arc<AtomicBool>,
    }
    impl Frame {
        fn ready(&self) {
            self.pending.store(false, Ordering::Relaxed);
            let _ = self.sender.send(Message::Frame(self.id));
        }
    }
    impl ObjectData for Frame {
        fn event(
            self: Arc<Self>,
            _: &backend::Backend,
            _: backend::protocol::Message<ObjectId, std::os::fd::OwnedFd>,
        ) -> Option<Arc<dyn ObjectData>> {
            self.ready();
            None
        }
        fn destroyed(&self, _: ObjectId) {}
    }
    with_surface(id, move |surface| {
        let frame = Arc::new(Frame {
            id,
            sender,
            pending,
        });
        if let Some(surface) = surface {
            if let Some(fade) = fade {
                fade.attach(&surface);
            }
            if surface
                .send_constructor::<WlCallback>(wl_surface::Request::Frame {}, frame.clone())
                .is_ok()
            {
                surface.commit();
                return;
            }
        }
        frame.ready();
    })
}

pub fn backend() -> Backend {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("WAYLAND_SOCKET").is_none()
    {
        return Backend::X11;
    }
    // A registry probe must not consume an inherited one-shot socket.
    if std::env::var_os("WAYLAND_SOCKET").is_none() {
        if let Ok(conn) = Connection::connect_to_env() {
            if let Ok((globals, _)) = registry_queue_init::<Registry>(&conn) {
                if globals.contents().with_list(|list| {
                    list.iter()
                        .any(|g| g.interface == "zwlr_layer_shell_v1" && g.version >= 4)
                }) {
                    return Backend::Layer;
                }
            }
        }
    }
    Backend::Wayland
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub id: u32,
    pub origin: (i32, i32),
    pub size: (i32, i32),
}

impl Screen {
    fn contains(&self, (x, y): (i32, i32)) -> bool {
        x >= self.origin.0
            && y >= self.origin.1
            && x < self.origin.0.saturating_add(self.size.0)
            && y < self.origin.1.saturating_add(self.size.1)
    }
}

pub fn x11_screens() -> Vec<Screen> {
    let Ok((conn, index)) = x11rb::connect(None) else {
        return vec![];
    };
    let root = &conn.setup().roots[index];
    if let Some(reply) = conn
        .randr_get_monitors(root.root, true)
        .ok()
        .and_then(|c| c.reply().ok())
    {
        if !reply.monitors.is_empty() {
            return reply
                .monitors
                .iter()
                .map(|m| Screen {
                    id: m.name,
                    origin: (m.x.into(), m.y.into()),
                    size: (m.width.into(), m.height.into()),
                })
                .collect();
        }
    }
    vec![Screen {
        id: 0,
        origin: (0, 0),
        size: (root.width_in_pixels.into(), root.height_in_pixels.into()),
    }]
}

pub const POSITIONS: [&str; 9] = [
    "Automatic",
    "Top left",
    "Top center",
    "Top right",
    "Left center",
    "Right center",
    "Bottom left",
    "Bottom center",
    "Bottom right",
];

pub const TILE: u32 = 92;
pub const GAP: u32 = 6;
pub const PADDING: u32 = 8;
pub const CARD: u32 = 71;
pub const NOTICE_GAP: u32 = 4;
pub const HISTORY_PANEL_GAP: u32 = 5;
pub const HEADER: u32 = 52;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub scale: f32,
    pub width: u32,
    pub devices: u32,
    pub history: u32,
    layer_height: u32,
    height: u32,
    pub anchor: Anchor,
    pub margin: Margin,
    pub output: Option<u32>,
    pub point: Point,
}

impl Layout {
    // Surface dimensions include the tray zoom. Iced lays out widgets before zooming.
    pub fn logical(self, pixels: u32) -> f32 {
        pixels as f32 / self.scale
    }
    pub fn card_visible(self, index: usize, scroll: f32) -> bool {
        let start = index as f32 * (CARD + NOTICE_GAP) as f32 - scroll;
        start >= -0.01
            && start + (CARD + HISTORY_PANEL_GAP) as f32 <= self.logical(self.history) + 0.01
    }
    pub fn height(self) -> u32 {
        self.height
    }
    pub fn top(self) -> bool {
        self.anchor.contains(Anchor::Top)
    }
    pub fn cropped(mut self, height: u32) -> Self {
        if !self.top() {
            self.point.y += self.height as f32 - height as f32;
        }
        self.height = height;
        self
    }
    pub fn window_size(self) -> Size {
        Size::new(self.logical(self.width), self.logical(self.height))
    }
    pub fn layer_size(self) -> LayerSize {
        LayerSize::px(self.width, self.layer_height)
    }
    pub fn open_layer(self, id: window::Id) -> Task<Message> {
        let settings = NewLayerShellSettings {
            size: self.layer_size(),
            anchor: self.anchor,
            margin: Some(self.margin),
            exclusive_zone: Some(0),
            output_option: self
                .output
                .map(OutputOption::GlobalName)
                .unwrap_or_default(),
            namespace: Some(crate::channel::PANEL.into()),
            ..Default::default()
        };
        Task::done(Message::NewLayerShell { id, settings })
    }
    pub fn open(self, backend: Backend) -> (window::Id, Task<Message>) {
        let x11 = backend == Backend::X11;
        let (id, task) = window::open(window::Settings {
            size: self.window_size(),
            decorations: false,
            resizable: false,
            transparent: true,
            position: if x11 {
                window::Position::Specific(self.point)
            } else {
                window::Position::Default
            },
            level: window::Level::AlwaysOnTop,
            platform_specific: window::settings::PlatformSpecific {
                application_id: crate::channel::PANEL.into(),
                ..Default::default()
            },
            ..Default::default()
        });
        (id, task.map(Message::Mapped))
    }
    pub fn resize(self, backend: Backend, id: window::Id) -> Task<Message> {
        match backend {
            Backend::Layer => Task::batch([
                Task::done(Message::LayoutChange {
                    id,
                    anchor: self.anchor,
                    size: self.layer_size(),
                }),
                Task::done(Message::MarginChange {
                    id,
                    margin: self.margin,
                }),
            ]),
            Backend::X11 => Task::batch([
                window::resize(id, self.window_size()),
                window::move_to(id, self.point),
            ]),
            Backend::Wayland => window::resize(id, self.window_size()),
        }
    }
}

pub fn layout(cfg: &Config, screens: &[Screen], click: Option<(i32, i32)>) -> Layout {
    let hit = click
        .filter(|p| *p != (0, 0))
        .and_then(|p| screens.iter().find(|m| m.contains(p)).map(|m| (*m, p)));
    let screen = hit
        .map(|(m, _)| m)
        .or_else(|| screens.first().copied())
        .unwrap_or(Screen {
            id: 0,
            origin: (0, 0),
            size: (1920, 1080),
        });
    let (w, h) = screen.size;
    let columns = cfg.tile_columns;
    let base_width = if cfg.tiles {
        2 * PADDING + columns * TILE + (columns - 1) * GAP
    } else {
        300
    };
    let available = (w - 16).max(1) as u32;
    let (numerator, denominator) = if (base_width * cfg.panel_scale).div_ceil(100) > available {
        (available, base_width)
    } else {
        (cfg.panel_scale, 100)
    };
    let scale = numerator as f32 / denominator as f32;
    let scaled = |n: u32| (n * numerator).div_ceil(denominator);
    let width = scaled(base_width);
    let count = cfg.devices.len() as u32;
    let content = if cfg.tiles {
        (count.div_ceil(columns) * (TILE + GAP)).saturating_sub(GAP)
    } else {
        count * (40 + GAP)
    };
    let max_height = (h - 24).max(1) as u32;
    let reserve = if cfg.history_enabled() {
        let side = matches!(cfg.panel_position, 4 | 5)
            || hit.is_some_and(|(m, (cx, cy))| {
                let (x, y) = (cx - m.origin.0, cy - m.origin.1);
                cfg.panel_position == 0 && x.min(w - x) < y.min(h - y)
            });
        scaled(CARD + HISTORY_PANEL_GAP) * if side { 2 } else { 1 }
    } else {
        0
    };
    let devices = scaled(HEADER + content.clamp(88, 420))
        .min(max_height.saturating_sub(reserve).max(scaled(HEADER + 40)))
        .min(max_height);
    // Reserve room on the inward side of a side-mounted panel without moving its header.
    let side = matches!(cfg.panel_position, 4 | 5);
    let mut inset = 8;
    if side {
        inset = ((h - devices as i32) / 2).max(8);
    } else if let Some((m, (cx, cy))) = hit.filter(|_| cfg.panel_position == 0) {
        let (px, py) = (cx - m.origin.0, cy - m.origin.1);
        if px.min(w - px) < py.min(h - py) {
            inset = (py.min(h - py) - devices as i32 / 2).max(8);
        }
    }
    let room = (h - (inset + 8).max(24) - devices as i32).max(0) as u32;
    let history_height = |cards: u32| {
        if cards == 0 {
            return 0;
        }
        scaled((cards * CARD + (cards - 1) * NOTICE_GAP + HISTORY_PANEL_GAP).min(360)).min(room)
    };
    let history = history_height(cfg.history.len() as u32);
    // Keep a single buffer size while the history changes. Only visible rows accept input.
    let layer_height = devices + history_height(cfg.history_count);
    let height = devices + if cfg.history_hidden { 0 } else { history };
    let right = (w - width as i32 - 8).max(8);
    let bottom = (h - height as i32).max(8);
    let mut anchor = match cfg.panel_position {
        1 => Anchor::Top | Anchor::Left,
        2 => Anchor::Top,
        3 => Anchor::Top | Anchor::Right,
        4 => Anchor::Bottom | Anchor::Left,
        5 => Anchor::Bottom | Anchor::Right,
        6 => Anchor::Bottom | Anchor::Left,
        7 => Anchor::Bottom,
        _ => Anchor::Bottom | Anchor::Right,
    };
    let mut margin = Margin {
        top: 8,
        bottom: 0,
        left: 8,
        right: 8,
    };
    let mut x = if anchor.contains(Anchor::Left) {
        8
    } else if anchor.contains(Anchor::Right) {
        right
    } else {
        (right + 8) / 2
    };
    let mut y = if anchor.contains(Anchor::Top) {
        8
    } else if anchor.contains(Anchor::Bottom) {
        bottom
    } else {
        (bottom + 8) / 2
    };
    if side {
        margin.bottom = inset;
        y = h - height as i32 - inset;
    }
    if let Some((m, (cx, cy))) = hit.filter(|_| cfg.panel_position == 0) {
        let (px, py) = (cx - m.origin.0, cy - m.origin.1);
        if px.min(w - px) < py.min(h - py) {
            let left = px < w / 2;
            let top = py < h / 2;
            anchor = (if top { Anchor::Top } else { Anchor::Bottom })
                | if left { Anchor::Left } else { Anchor::Right };
            let offset = if top { 0 } else { (height - devices) as i32 };
            y = (py - devices as i32 / 2 - offset).clamp(8, bottom);
            if top {
                margin.top = y;
            } else {
                margin.bottom = h - y - height as i32;
            }
            x = if left {
                (px * 2 + 8).min(right)
            } else {
                (right - 2 * (w - px)).max(8)
            };
        } else {
            let top = py < h / 2;
            anchor = Anchor::Left | if top { Anchor::Top } else { Anchor::Bottom };
            x = (px - width as i32 / 2).clamp(8, right);
            margin.left = x;
            y = if top {
                (py * 2 + 8).min(bottom)
            } else {
                (bottom - 2 * (h - py)).max(8)
            };
        }
    }
    Layout {
        scale,
        width,
        devices,
        history,
        layer_height,
        height,
        anchor,
        margin,
        output: hit.map(|(m, _)| m.id),
        point: Point::new((screen.origin.0 + x) as f32, (screen.origin.1 + y) as f32),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_screens_reserve_one_visible_notice_and_ignore_scrolled_rows() {
        let mut cfg = Config::default();
        cfg.set_panel_scale(150);
        for id in 1..=10 {
            cfg.add(&crate::device::Device::new(
                id.to_string(),
                "Mouse".into(),
                crate::device::Kind::Mouse,
                "Test",
            ));
        }
        cfg.record_notice("A".into(), 1, false);
        cfg.record_notice("B".into(), 2, false);
        let screen = Screen {
            id: 1,
            origin: (0, 0),
            size: (1280, 720),
        };
        for position in 0..=8 {
            cfg.panel_position = position;
            let l = layout(&cfg, &[screen], Some((5, 360)));
            assert!(l.card_visible(0, 0.));
            assert!(!l.card_visible(1, 0.));
            assert!(!l.card_visible(0, 75.));
            assert!(l.card_visible(1, 75.));
            assert!(l.height() <= 720);
        }
    }

    #[test]
    fn layer_capacity_is_independent_of_visible_notifications() {
        let mut cfg = Config::default();
        for position in 0..=8 {
            cfg.panel_position = position;
            cfg.history.clear();
            let empty = layout(&cfg, &[], None);
            assert_eq!(empty.layer_size(), LayerSize::px(300, 366));
            for i in 1..=4 {
                cfg.record_notice(i.to_string(), i, true);
                for hidden in [false, true] {
                    cfg.history_hidden = hidden;
                    let current = layout(&cfg, &[], None);
                    assert_eq!(current.layer_size(), empty.layer_size());
                    assert_eq!(current.margin, empty.margin);
                    assert_eq!(current.height() == empty.height(), hidden);
                }
            }
        }
        cfg.set_history_count(0);
        assert_eq!(layout(&cfg, &[], None).layer_height, 140);
    }

    #[test]
    fn square_grid_reserves_empty_columns_and_grows_upward() {
        use crate::device::{Device, Kind};
        let mut cfg = Config::default();
        cfg.tiles = true;
        cfg.record_notice("test".into(), 0, true);
        cfg.record_notice("test".into(), 1, true);
        for i in 1u32..=7 {
            cfg.add(&Device::new(
                i.to_string(),
                "Mouse".into(),
                Kind::Mouse,
                "BlueZ",
            ));
            for cols in 3..=6 {
                cfg.set_tile_columns(cols);
                for scale in (75..=150).step_by(5) {
                    cfg.set_panel_scale(scale);
                    let panel = layout(&cfg, &[], None);
                    let rows = i.div_ceil(cols);
                    let window = panel.window_size();
                    assert_eq!((window.width * panel.scale).round(), panel.width as f32);
                    assert_eq!((window.height * panel.scale).round(), panel.height() as f32);
                    assert_eq!(panel.width, ((10 + 98 * cols) * scale).div_ceil(100));
                    assert_eq!(panel.devices, ((46 + 98 * rows) * scale).div_ceil(100));
                    assert_eq!(panel.history, (151 * scale).div_ceil(100));
                    assert_eq!(panel.point.y + panel.height() as f32, 1080.);
                }
            }
        }
        cfg.tiles = false;
        assert_eq!(layout(&cfg, &[], None).width, 450);
    }

    #[test]
    fn edges_and_negative_monitor_coordinates() {
        let m = Screen {
            id: 7,
            origin: (-1280, 0),
            size: (1280, 800),
        };
        for (x, y, side) in [
            (-120, 795, Anchor::Bottom),
            (-900, 2, Anchor::Top),
            (-1276, 300, Anchor::Left),
            (-3, 500, Anchor::Right),
        ] {
            let l = layout(&Config::default(), &[m], Some((x, y)));
            assert_eq!(l.output, Some(7));
            assert!(l.anchor.contains(side));
            assert!((-1272.0..=-308.0).contains(&l.point.x));
            assert!((8.0..=652.0).contains(&l.point.y));
        }
    }
    #[test]
    fn unavailable_coordinates_default_to_bottom_right() {
        for click in [None, Some((0, 0)), Some((-1, -1))] {
            let screen = Screen {
                id: 5,
                origin: (0, 0),
                size: (1920, 1080),
            };
            let panel = layout(&Config::default(), &[screen], click);
            assert_eq!(panel.anchor, Anchor::Bottom | Anchor::Right);
            assert_eq!(panel.output, None);
        }
    }

    #[test]
    fn history_and_opening_keep_the_device_panel_anchored() {
        let screen = Screen {
            id: 1,
            origin: (0, 0),
            size: (1280, 800),
        };
        let mut cfg = Config::default();
        cfg.record_notice("test".into(), 0, true);
        for position in 0..=8 {
            cfg.panel_position = position;
            for click in [(1200, 775), (200, 21), (1, 350), (1279, 510)] {
                cfg.history_hidden = true;
                let short = layout(&cfg, &[screen], Some(click));
                cfg.history_hidden = false;
                let full = layout(&cfg, &[screen], Some(click));
                assert_eq!(full.cropped(short.height()).point, short.point);
                assert_eq!(full.cropped(1).point, short.cropped(1).point);
                assert_eq!(full.margin, short.margin);
            }
        }
    }

    #[test]
    fn bottom_layer_touches_the_reserved_panel_with_or_without_history() {
        let mut cfg = Config::default();
        cfg.record_notice("test".into(), 0, true);
        let screen = Screen {
            id: 1,
            origin: (0, 0),
            size: (1280, 800),
        };
        for position in [0, 6, 7, 8] {
            cfg.panel_position = position;
            for hidden in [true, false] {
                cfg.history_hidden = hidden;
                let panel = layout(&cfg, &[screen], Some((1100, 780)));
                assert!(!panel.top());
                assert_eq!(panel.margin.bottom, 0);
                assert_eq!(panel.cropped(1).margin.bottom, 0);
                let edge = if position == 0 { 760. } else { 800. };
                assert_eq!(panel.point.y + panel.height() as f32, edge);
            }
        }
    }

    #[test]
    fn manual_anchor_overrides_tray_and_history_grows_inward() {
        let mut cfg = Config::default();
        cfg.panel_position = 2;
        let m = Screen {
            id: 1,
            origin: (0, 0),
            size: (1280, 800),
        };
        let before = layout(&cfg, &[m], Some((1200, 775)));
        cfg.record_notice("test".into(), 0, true);
        let after = layout(&cfg, &[m], Some((1200, 775)));
        assert_eq!(after.anchor, Anchor::Top);
        assert_eq!(after.point, before.point);
        assert_eq!(after.height(), before.height() + 76);
    }
}
