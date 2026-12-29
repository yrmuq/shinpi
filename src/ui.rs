use super::*;
use iced::{
    widget::{
        button, checkbox, column, container, image, mouse_area, opaque, pick_list, pin, row,
        scrollable, space, stack, svg, text, text_input, tooltip,
    },
    Alignment::Center,
    Border, Color, Element, Fill, Font, Length, Theme,
};
use theme::Rgb;
use Message as M;
type El<'a> = Element<'a, Message>;

#[derive(Clone, Copy)]
enum ButtonKind {
    Control,
    Tool,
    Tab,
    TrayButton,
    TrayTool,
}

fn surface(theme: &Theme, amount: f32) -> Color {
    let palette = theme.palette();
    let mix = |a: f32, b: f32| (a + (b - a) * amount).clamp(0., 1.);
    let (a, b) = (palette.background, palette.text);
    Color::from_rgb(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b))
}

fn input_style(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let mut style = text_input::default(theme, status);
    let focused = matches!(status, text_input::Status::Focused { .. });
    style.background = if matches!(status, text_input::Status::Disabled) {
        surface(theme, 0.08)
    } else if theme.extended_palette().is_dark {
        surface(theme, -0.035)
    } else {
        theme.palette().background
    }
    .into();
    style.border.color = surface(theme, if focused { 0.8 } else { 0.23 });
    style.border.width = if focused { 2. } else { 1. };
    style
}

fn menu_style(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let mut style = pick_list::default(theme, status);
    style.background = surface(theme, 0.065).into();
    style.border.color = surface(
        theme,
        if matches!(status, pick_list::Status::Active) {
            0.22
        } else {
            0.5
        },
    );
    style
}

fn dropdown_style(theme: &Theme) -> iced::widget::overlay::menu::Style {
    let mut style = iced::widget::overlay::menu::default(theme);
    style.background = if theme.extended_palette().is_dark {
        surface(theme, 0.13)
    } else {
        theme.palette().background
    }
    .into();
    style.border.color = surface(theme, 0.45);
    style.selected_background = surface(theme, 0.24).into();
    style.selected_text_color = theme.palette().text;
    style
}

fn check_style(theme: &Theme, status: checkbox::Status) -> checkbox::Style {
    let mut style = checkbox::primary(theme, status);
    style.border.color = theme.extended_palette().background.strong.color;
    style
}

fn button_style(
    p: &theme::UiPalette,
    status: button::Status,
    selected: bool,
    kind: ButtonKind,
) -> button::Style {
    let flat = matches!(kind, ButtonKind::Tool | ButtonKind::TrayTool);
    let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let active = selected || matches!(status, button::Status::Pressed);
    let visible = hover || selected || !flat;
    button::Style {
        text_color: color(if active {
            p.accent_text
        } else if status == button::Status::Disabled {
            p.inactive
        } else {
            p.text
        }),
        background: visible.then(|| {
            color(if active {
                p.accent
            } else if hover {
                p.button_hover
            } else {
                p.button
            })
            .into()
        }),
        border: Border {
            color: if visible {
                color(match kind {
                    ButtonKind::Tab if selected => p.outline,
                    ButtonKind::TrayButton | ButtonKind::TrayTool => {
                        if hover || selected {
                            p.accent
                        } else {
                            p.outline
                        }
                    }
                    _ if hover => p.inactive,
                    _ => p.frame,
                })
            } else {
                Color::TRANSPARENT
            },
            width: 1.,
            radius: 4.into(),
        },
        ..Default::default()
    }
}
fn scroll<'a>(content: impl Into<El<'a>>) -> scrollable::Scrollable<'a, Message> {
    // The invisible margins preserve the original ten-pixel grab area.
    let width = 10. / 3.;
    let rail = scrollable::Scrollbar::new()
        .width(width)
        .scroller_width(width)
        .margin(width);
    scrollable(content).direction(scrollable::Direction::Vertical(rail))
}

fn color(c: Rgb) -> Color {
    Color::from_rgb8(c.r, c.g, c.b)
}
fn frame(bg: Rgb, line: Rgb) -> container::Style {
    container::Style {
        background: Some(color(bg).into()),
        border: Border {
            color: color(line),
            width: 1.,
            radius: 5.into(),
        },
        ..Default::default()
    }
}

impl Panel {
    fn bold(&self) -> Font {
        Font {
            weight: iced::font::Weight::Bold,
            ..self.font
        }
    }

    fn fit_name(&self, name: &str, width: f32) -> String {
        use iced::advanced::text::{self, Paragraph};
        type Label = <iced::Renderer as text::Renderer>::Paragraph;
        let paragraph = Label::with_text(text::Text {
            content: name,
            bounds: Size::new(f32::INFINITY, f32::INFINITY),
            size: self.font_size,
            font: self.font,
            align_x: Default::default(),
            align_y: iced::alignment::Vertical::Top,
            line_height: Default::default(),
            shaping: Default::default(),
            wrapping: text::Wrapping::None,
        });
        if paragraph.min_width() <= width {
            return name.to_owned();
        }
        let end = paragraph
            .hit_test(iced::Point::new(
                (width - self.font_size.0 * 1.35).max(0.),
                1.,
            ))
            .map_or(0, |hit| hit.cursor());
        format!("{}…", name.get(..end).unwrap_or_default().trim_end())
    }

    pub fn scale_factor(&self, id: Id) -> f32 {
        self.layout
            .filter(|_| self.panel == Some(id))
            .map_or(1., |l| l.scale)
    }

    pub fn theme(&self, id: Id) -> Theme {
        let p = &self.palette;
        Theme::custom_with_fn(
            if self.panel == Some(id) {
                "Breeze tray"
            } else {
                "Breeze"
            },
            iced::theme::Palette {
                background: color(p.window),
                text: color(p.text),
                primary: color(p.accent),
                ..Theme::Light.palette()
            },
            |palette| {
                let mut colors = iced::theme::palette::Extended::generate(palette);
                colors.background.weak.color = color(p.button);
                colors.background.strong.color = color(p.frame);
                colors.background.strongest.color = color(p.inactive);
                colors
            },
        )
    }
    pub fn style(&self, theme: &Theme) -> iced::theme::Style {
        use iced::theme::Base;
        iced::theme::Style {
            background_color: if theme.name() == "Breeze tray" {
                Color::TRANSPARENT
            } else {
                color(self.palette.window)
            },
            text_color: color(self.palette.text),
        }
    }
    pub fn reload_graphics(&mut self) {
        macro_rules! load {
            ($($name:literal),*) => {
                $(
                    let icon = icons::theme_icon($name).unwrap_or_else(|| {
                        let data = include_bytes!(concat!("../ui/icons/", $name, ".svg"));
                        icons::ThemeIcon {
                            image: icons::Graphic::Vector(svg::Handle::from_memory(data.as_slice())),
                            tint: true,
                        }
                    });
                    self.graphics.insert($name, icon);
                )*
            };
        }
        load!(
            "configure",
            "window-pin",
            "input-mouse",
            "input-keyboard",
            "audio-headphones",
            "input-gaming",
            "battery",
            "edit",
            "refresh",
            "smartphone"
        );
    }
    fn icon(&self, name: &str, size: u32, ink: Rgb) -> El<'static> {
        let Some(icon) = self.graphics.get(name) else {
            return space().width(size).into();
        };
        match &icon.image {
            icons::Graphic::Vector(h) => {
                let color = icon.tint.then(|| color(ink));
                svg(h.clone())
                    .width(size)
                    .height(size)
                    .style(move |_, _| svg::Style { color })
                    .into()
            }
            icons::Graphic::Bitmap(h) => image(h.clone()).width(size).height(size).into(),
        }
    }
    fn tr(&self, s: &str) -> String {
        self.catalog.tr(s)
    }
    fn heading(&self, s: &str) -> El<'static> {
        text(self.tr(s)).font(self.bold()).into()
    }
    fn action(&self, label: &str, msg: Option<Message>) -> El<'_> {
        button(text(self.tr(label)).width(Fill).center())
            .width(Fill)
            .padding([6, 9])
            .on_press_maybe(msg)
            .style(|_, s| button_style(&self.palette, s, false, ButtonKind::Control))
            .into()
    }
    fn icon_action(&self, content: El<'static>, msg: Option<Message>) -> El<'_> {
        button(container(content).center(32))
            .padding(0)
            .on_press_maybe(msg)
            .style(|_, s| button_style(&self.palette, s, false, ButtonKind::Tool))
            .into()
    }
    fn tool(
        &self,
        label: &str,
        content: El<'static>,
        msg: Message,
        index: usize,
        active: bool,
    ) -> El<'_> {
        let focused = self.keyboard_index == Some(index);
        let b = button(container(content).center(32))
            .padding(0)
            .on_press(msg)
            .style(move |_, s| {
                button_style(
                    &self.palette,
                    if focused { button::Status::Hovered } else { s },
                    active,
                    if index == usize::MAX {
                        ButtonKind::Tool
                    } else {
                        ButtonKind::TrayTool
                    },
                )
            });
        tooltip(b, text(self.tr(label)), tooltip::Position::Bottom)
            .style(container::rounded_box)
            .into()
    }

    pub fn panel_view(&self, layout: Layout, backend: Backend) -> El<'_> {
        let fixed = backend == Backend::Wayland;
        let cfg = &self.config;
        let p = &self.palette;
        let i = usize::from(cfg.history_enabled());
        let tools = row![
            self.tool(
                "Settings",
                self.icon("configure", 20, p.text),
                M::Settings,
                i,
                false
            ),
            self.tool(
                "Pin window",
                self.icon(
                    "window-pin",
                    20,
                    if self.pinned { p.accent_text } else { p.text }
                ),
                M::Pin,
                i + 1,
                self.pinned
            )
        ]
        .spacing(4);
        let mut header = row![container(self.heading("Devices"))
            .padding([0, 8])
            .width(Fill)]
        .align_y(Center);
        if i > 0 {
            header = header.push(
                self.tool(
                    if cfg.history_hidden {
                        "Show notifications"
                    } else {
                        "Hide notifications"
                    },
                    text(if cfg.history_hidden { "▲" } else { "▼" })
                        .size(12)
                        .into(),
                    M::ToggleHistory,
                    0,
                    false,
                ),
            );
        }
        let header = header.push(container(tools).align_right(Fill));
        let list: El = if cfg.devices.is_empty() {
            container(
                button(text(self.tr("Add")))
                    .on_press(M::Add)
                    .padding([6, 22])
                    .style(move |_, s| {
                        button_style(
                            &self.palette,
                            s,
                            self.keyboard_index == Some(i + 2),
                            ButtonKind::TrayButton,
                        )
                    }),
            )
            .center(Fill)
            .into()
        } else {
            let cols = if cfg.tiles {
                cfg.tile_columns as usize
            } else {
                1
            };
            let width = if cfg.tiles {
                shell::TILE as f32
            } else {
                layout.logical(layout.width) - 2. * shell::PADDING as f32
            };
            let mut rows = column![].spacing(shell::GAP).width(Fill);
            for chunk in cfg.devices.chunks(cols) {
                let mut line = row![].spacing(shell::GAP).width(Fill);
                for d in chunk {
                    line = line.push(self.device(d, width));
                }
                rows = rows.push(line);
            }
            scroll(rows).height(Fill).into()
        };
        let devices = container(column![header, list].spacing(4))
            .width(Fill)
            .height(Fill)
            .padding(shell::PADDING as f32)
            .style(|_| frame(p.window, p.frame));
        let history: El = if layout.history > 0 {
            let mut notes = column![].spacing(shell::NOTICE_GAP);
            for (j, n) in cfg.history.iter().rev().enumerate() {
                let close = self.tool(
                    "Dismiss notification",
                    text("×")
                        .size(21)
                        .color(Color::from_rgb8(218, 68, 83))
                        .into(),
                    M::DismissNotice(n.id),
                    i + 2 + usize::from(cfg.devices.is_empty()) + j,
                    false,
                );
                let title = self.tr(if n.test {
                    "shinpi notification test"
                } else {
                    "Low device battery"
                });
                let message = container(
                    text(&n.message)
                        .size(12)
                        .line_height(iced::widget::text::LineHeight::Absolute(14.into())),
                )
                .max_height(28)
                .width(Fill)
                .clip(true);
                let notice = column![
                    text(title)
                        .size(13)
                        .font(self.bold())
                        .wrapping(text::Wrapping::None),
                    tooltip(message, text(&n.message), tooltip::Position::FollowCursor)
                        .style(container::rounded_box),
                    text(notices::ago(n.at, now(), &self.catalog))
                        .size(12)
                        .color(color(p.inactive))
                ]
                .spacing(1)
                .width(Fill);
                let card = container(
                    row![container(notice).width(Fill).clip(true), close].align_y(Center),
                )
                .padding([4, 8])
                .center_y(shell::CARD)
                .width(Fill)
                .style(|_| frame(p.window, p.frame));
                notes = notes.push(
                    pin(card)
                        .x(n.progress() * layout.logical(layout.width))
                        .height(shell::CARD)
                        .width(Fill),
                );
            }
            container(
                scroll(notes)
                    .height(Fill)
                    .on_scroll(|v| M::HistoryScrolled(v.absolute_offset().y)),
            )
            .height(Fill)
            .width(Fill)
            .padding(if fixed || layout.top() {
                iced::Padding::default().top(shell::HISTORY_PANEL_GAP as f32)
            } else {
                iced::Padding::default().bottom(shell::HISTORY_PANEL_GAP as f32)
            })
            .into()
        } else {
            space().into()
        };
        viewport::Viewport::view(self, layout, backend, devices.into(), history)
    }

    fn battery_value(&self, reading: &device::Reading) -> El<'_> {
        let ink = reading
            .band()
            .map(icons::charge_color)
            .unwrap_or(self.palette.text);
        let mut value = row![].spacing(3).align_y(Center);
        if reading.charging {
            if let Some(bolt) = icons::svg_image(include_bytes!("../ui/icons/charging.svg")) {
                value = value.push(svg(bolt).width(16).height(16));
            }
        }
        value = value.push(
            text(
                reading
                    .percentage()
                    .map_or_else(|| self.catalog.reading(reading), |n| format!("{n}%")),
            )
            .font(self.bold())
            .color(color(ink)),
        );
        value.into()
    }

    fn device(&self, d: &config::Selected, width: f32) -> El<'_> {
        let p = &self.palette;
        let tiles = self.config.tiles;
        let icon = self.icon(d.kind.icon(), if tiles { 32 } else { 22 }, p.text);
        let value = self.battery_value(&d.reading);
        let display = d.display_name(&self.catalog);
        let name = text(self.fit_name(&display, width - if tiles { 12. } else { 116. }))
            .width(Fill)
            .wrapping(text::Wrapping::None);
        let name = container(if tiles { name.center() } else { name })
            .width(Fill)
            .clip(true);
        let name = tooltip(name, text(display), tooltip::Position::FollowCursor)
            .style(container::rounded_box);
        let body: El = if tiles {
            column![
                container(icon).center_x(Fill),
                column![name, container(value).center_x(Fill)].spacing(1)
            ]
            .spacing(4)
            .width(Fill)
            .into()
        } else {
            row![icon, name, value].spacing(8).align_y(Center).into()
        };
        container(body)
            .center_y(if tiles { shell::TILE } else { 40 })
            .width(if tiles { Length::Fixed(width) } else { Fill })
            .clip(true)
            .padding(if tiles {
                iced::Padding::from([4, 6]).top(7)
            } else {
                iced::Padding::from([4, 8])
            })
            .style(|_| frame(p.button, p.frame))
            .into()
    }
}

impl App {
    pub fn view(&self, id: Id) -> El<'_> {
        if self.settings == Some(id) {
            self.settings_view()
        } else if let Some(layout) = self.ui.layout.filter(|_| self.ui.panel == Some(id)) {
            self.ui.panel_view(layout, self.backend)
        } else {
            space().into()
        }
    }
    fn edit_header(&self) -> El<'_> {
        row![
            container(self.ui.heading("Edit")).width(Fill),
            self.ui.tool(
                "Close",
                text("×")
                    .size(23)
                    .color(Color::from_rgb8(218, 68, 83))
                    .into(),
                M::CloseDialog,
                usize::MAX,
                false
            )
        ]
        .align_y(Center)
        .into()
    }
    fn settings_view(&self) -> El<'_> {
        let mut tabs = row![].spacing(3);
        for (i, s) in ["General", "Devices", "About", "Dev"].iter().enumerate() {
            if i == 3 && !self.ui.config.dev_tab {
                break;
            }
            tabs = tabs.push(
                button(text(self.ui.tr(s)).center().width(Fill))
                    .width(Fill)
                    .padding([7, 3])
                    .on_press(M::Tab(i))
                    .style(move |_, s| {
                        button_style(&self.ui.palette, s, self.tab == i, ButtonKind::Tab)
                    }),
            );
        }
        let content = match self.tab {
            1 => self.selected(),
            2 => self.about(),
            3 => self.dev(),
            _ => self.general(),
        };
        let mut base = column![tabs, content].spacing(12).padding(12).height(Fill);
        if !self.error.is_empty() {
            base = base.push(text(&self.error));
        }
        if self.tab == 0 {
            base = base.push(self.ui.action("Reset", Some(M::ResetAppearance)));
        }
        if let Some(dialog) = self.dialog {
            let overlay = container(self.dialog_view(dialog))
                .padding(16)
                .max_width(548)
                .max_height(456)
                .width(Fill)
                .style(|_| frame(self.ui.palette.window, self.ui.palette.frame));
            let backdrop = mouse_area(
                container(opaque(overlay))
                    .padding(12)
                    .center(Fill)
                    .style(|_| container::background(Color::BLACK.scale_alpha(0.35))),
            );
            let backdrop = if dialog == Dialog::Edit {
                backdrop.on_press(M::CloseDialog)
            } else {
                backdrop
            };
            stack![base, opaque(backdrop)].into()
        } else if self.ui.config.lock_window_size {
            base.into()
        } else {
            use iced::mouse::Interaction::*;
            use window::Direction::*;
            // These hit targets fit inside the existing 12 px of padding.
            let grip = |direction, cursor, width: Length, height: Length| {
                mouse_area(space().width(width).height(height))
                    .interaction(cursor)
                    .on_press(M::ResizeSettings(direction))
            };
            let edge = Length::Fixed(6.);
            let corner = Length::Fixed(12.);
            let band = |left, center, right| {
                row![
                    grip(
                        left,
                        if matches!(left, NorthWest) {
                            ResizingDiagonallyDown
                        } else {
                            ResizingDiagonallyUp
                        },
                        corner,
                        corner
                    ),
                    container(grip(center, ResizingVertically, Fill, edge))
                        .height(corner)
                        .align_y(if matches!(center, North) {
                            iced::alignment::Vertical::Top
                        } else {
                            iced::alignment::Vertical::Bottom
                        }),
                    grip(
                        right,
                        if matches!(right, SouthEast) {
                            ResizingDiagonallyDown
                        } else {
                            ResizingDiagonallyUp
                        },
                        corner,
                        corner
                    ),
                ]
            };
            let grips = column![
                band(NorthWest, North, NorthEast),
                row![
                    grip(West, ResizingHorizontally, edge, Fill),
                    space().width(Fill),
                    grip(East, ResizingHorizontally, edge, Fill)
                ]
                .height(Fill),
                band(SouthWest, South, SouthEast)
            ];
            stack![base, grips].into()
        }
    }
    fn field<'a>(&self, label: &str, control: impl Into<El<'a>>) -> El<'a> {
        row![
            text(self.ui.tr(label)).width(Length::FillPortion(4)),
            container(control).width(Length::FillPortion(5))
        ]
        .spacing(8)
        .align_y(Center)
        .into()
    }
    fn choices(
        &self,
        items: &[&str],
        index: usize,
        message: impl Fn(usize) -> Message + 'static,
    ) -> El<'static> {
        Self::menu(
            items.iter().map(|s| self.ui.tr(s)).collect(),
            index,
            message,
        )
    }
    fn menu(
        items: Vec<String>,
        index: usize,
        message: impl Fn(usize) -> Message + 'static,
    ) -> El<'static> {
        let selected = items.get(index).cloned();
        pick_list(items.clone(), selected, move |s| {
            message(items.iter().position(|v| *v == s).unwrap_or(0))
        })
        .style(menu_style)
        .menu_style(dropdown_style)
        .width(Fill)
        .padding(6)
        .into()
    }
    fn number(&self, label: &str, n: Number, value: u32) -> El<'_> {
        let enabled = match n {
            Number::Threshold | Number::Repeat | Number::History => self.ui.config.notifications,
            Number::TileColumns => self.ui.config.tiles,
            _ => true,
        };
        let step = if n == Number::PanelScale { 5 } else { 1 };
        let current = self
            .input
            .as_ref()
            .filter(|(k, _)| *k == n)
            .map(|(_, s)| s.clone())
            .unwrap_or_else(|| value.to_string());
        let delta = |caption: &'static str, v| {
            button(text(caption).center().width(22))
                .padding(6)
                .style(|_, s| button_style(&self.ui.palette, s, false, ButtonKind::Control))
                .on_press_maybe(enabled.then_some(M::Change(n, v)))
        };
        let input = text_input("", &current)
            .style(input_style)
            .id(format!("{n:?}"))
            .on_input_maybe(enabled.then_some(move |s| M::Input(n, s)))
            .on_submit(M::CommitInput)
            .padding(6);
        self.field(
            label,
            row![
                input,
                delta("−", value.saturating_sub(step)),
                delta("+", value + step)
            ]
            .spacing(3),
        )
    }
    fn general(&self) -> El<'_> {
        let c = &self.ui.config;
        let mut languages = vec![self.ui.tr("System language")];
        languages.extend(self.languages.iter().map(|(_, label)| label.clone()));
        let index = self
            .languages
            .iter()
            .position(|(name, _)| name == &c.language)
            .map_or(0, |i| i + 1);
        let dark = self.ui.palette.window.is_dark();
        let preview = icons::tray_svg(c.minimum(), c.tray_orientation, c.colored_icon, dark);
        let preview = svg(svg::Handle::from_memory(preview.into_bytes()))
            .width(32)
            .height(32);
        let orientation = self.choices(
            &[
                "Horizontal",
                "Horizontal reversed",
                "Vertical",
                "Vertical reversed",
            ],
            c.tray_orientation as usize,
            M::Orientation,
        );
        let form = column![
            self.ui.heading("Appearance"),
            self.field("Language", Self::menu(languages, index, M::Language)),
            self.field(
                "Theme",
                self.choices(
                    &["System default", "Light", "Dark"],
                    match c.theme.as_str() {
                        "light" => 1,
                        "dark" => 2,
                        _ => 0,
                    },
                    M::Theme
                )
            ),
            self.field(
                "Buttons type",
                self.choices(&["List", "Tiles"], c.tiles as usize, |i| M::Tiles(i == 1))
            ),
            self.field("Icon orientation", row![orientation, preview].spacing(6)),
            self.field(
                "Icon theme",
                self.choices(
                    &["Colored", "Monochrome"],
                    usize::from(!c.colored_icon),
                    |i| M::Colored(i == 0)
                )
            ),
            self.field(
                "Panel position",
                self.choices(&shell::POSITIONS, c.panel_position as usize, M::Position)
            ),
            self.field(
                "Animations",
                self.choices(
                    &["None", "Tray panel"],
                    usize::from(c.tray_animations),
                    |i| M::TrayAnimations(i == 1)
                )
            ),
            self.number("Panel size, %", Number::PanelScale, c.panel_scale),
            self.number("Tiles per row", Number::TileColumns, c.tile_columns),
            self.field(
                "Start with KDE",
                checkbox(c.autostart)
                    .style(check_style)
                    .on_toggle(M::Autostart)
            ),
            iced::widget::rule::horizontal(1),
            self.ui.heading("Notifications"),
            self.field(
                "Enable notifications",
                checkbox(c.notifications)
                    .style(check_style)
                    .on_toggle(M::Notifications)
            ),
            self.number("Recent notifications", Number::History, c.history_count),
            self.number("Threshold, ≤ %", Number::Threshold, c.low_threshold.into()),
            self.number("Repeat every, min", Number::Repeat, c.repeat_minutes)
        ]
        .spacing(6)
        .padding([2, 10]);
        scroll(form).height(Fill).into()
    }

    fn selected(&self) -> El<'_> {
        let mut rows = column![].spacing(6).padding([0, 8]);
        let p = &self.ui.palette;
        if self.ui.config.devices.is_empty() {
            rows = rows.push(text(self.ui.tr("Add devices to display in the tray.")));
        }
        for (i, d) in self.ui.config.devices.iter().enumerate() {
            let body = row![
                self.ui.icon(d.kind.icon(), 24, p.text),
                column![
                    text(d.display_name(&self.ui.catalog)),
                    text(&d.source).color(color(p.inactive)).size(12)
                ]
                .width(Fill),
                self.ui.battery_value(&d.reading)
            ]
            .spacing(14)
            .align_y(Center);
            let area = mouse_area(container(body).width(Fill).center_y(56))
                .on_press(M::Press(d.id.clone()))
                .interaction(iced::mouse::Interaction::Grab);
            let actions = row![
                self.ui.icon_action(
                    self.ui.icon("edit", 18, p.text),
                    Some(M::Edit(d.id.clone()))
                ),
                area,
                self.ui.icon_action(
                    text("×")
                        .size(21)
                        .color(Color::from_rgb8(218, 68, 83))
                        .into(),
                    Some(M::Remove(d.id.clone()))
                )
            ]
            .spacing(10)
            .align_y(Center);
            let target = self.drag.as_ref().is_some_and(|(_, to)| i == *to);
            let item = container(actions)
                .padding(iced::Padding {
                    left: 16.,
                    right: 8.,
                    top: 1.,
                    bottom: 1.,
                })
                .style(move |_| {
                    if target {
                        frame(p.button_hover, p.inactive)
                    } else {
                        frame(p.button, p.frame)
                    }
                });
            rows = rows.push(mouse_area(item).on_enter(M::Hover(i)));
        }
        column![
            scroll(rows).height(Fill),
            row![
                self.ui.action("Diagnostics", Some(M::Diagnostics)),
                self.ui.action("Add", Some(M::Add))
            ]
            .spacing(8)
        ]
        .spacing(8)
        .into()
    }

    fn dialog_view(&self, dialog: Dialog) -> El<'_> {
        let close = self.ui.action("Close", Some(M::CloseDialog));
        match dialog {
            Dialog::Edit => scroll(
                column![
                    self.edit_header(),
                    self.field(
                        "Name",
                        text_input("", &self.edit_name)
                            .style(input_style)
                            .padding(6)
                            .on_input(M::EditName)
                            .on_submit(M::SaveEdit)
                    ),
                    self.field(
                        "Device icon",
                        self.choices(
                            &[
                                "Mouse",
                                "Keyboard",
                                "Headphones",
                                "Gamepad",
                                "Battery",
                                "Phone"
                            ],
                            self.edit_kind,
                            M::EditKind
                        )
                    ),
                    text(&self.edit_error),
                    self.ui.action("Save", Some(M::SaveEdit))
                ]
                .spacing(14),
            )
            .into(),
            Dialog::Add => {
                let mut rows = column![].spacing(6).padding([0, 8]);
                if self.scan.devices.is_empty() {
                    rows = rows.push(text(self.ui.tr(if self.busy {
                        "Scanning for devices…"
                    } else {
                        "No devices found. Connect a device and refresh the list."
                    })));
                }
                for d in &self.scan.devices {
                    let added = self.ui.config.devices.iter().any(|s| d.matches_id(&s.id));
                    let body = row![
                        self.ui.icon(d.kind.icon(), 22, self.ui.palette.text),
                        column![
                            text(d.display_name(&self.ui.catalog)),
                            text(&d.source).size(12)
                        ]
                        .width(Fill),
                        self.ui.battery_value(&d.reading),
                        text(self.ui.tr(if added { "Device added" } else { "Add" }))
                    ]
                    .align_y(Center)
                    .spacing(8);
                    rows = rows.push(
                        button(body)
                            .width(Fill)
                            .padding(9)
                            .on_press_maybe((!added).then(|| M::Select(d.id.clone())))
                            .style(|_, s| {
                                button_style(&self.ui.palette, s, false, ButtonKind::Control)
                            }),
                    );
                }
                column![
                    self.ui.heading("Discovered devices"),
                    text(self.ui.tr(
                        "Each source is listed separately. Choose the one that works for you."
                    )),
                    scroll(rows).height(Fill),
                    row![self.ui.action("Refresh", Some(M::Refresh)), close].spacing(8)
                ]
                .spacing(10)
                .into()
            }
            Dialog::Diagnostics => {
                let mut lines: Vec<_> = self
                    .scan
                    .warnings
                    .iter()
                    .map(|s| self.ui.catalog.message(s))
                    .collect();
                for d in &self.scan.devices {
                    if !d.status.is_empty() {
                        lines.push(format!(
                            "{} ({}): {}",
                            d.display_name(&self.ui.catalog),
                            d.source,
                            self.ui.catalog.message(&d.status)
                        ));
                    }
                }
                if let Some(e) = &self.notification_error {
                    lines.push(notification_error(&self.ui.catalog, e));
                }
                if lines.is_empty() {
                    lines.push(self.ui.tr("All sources have been scanned."));
                }
                let mut cards = column![].spacing(8).padding([0, 8]);
                for line in lines {
                    cards = cards.push(
                        container(text(line))
                            .width(Fill)
                            .padding(10)
                            .style(|_| frame(self.ui.palette.button, self.ui.palette.frame)),
                    );
                }
                column![
                    row![
                        self.ui.heading("Diagnostics"),
                        space().width(Fill),
                        self.ui.tool(
                            "Close",
                            text("×").size(21).into(),
                            M::CloseDialog,
                            usize::MAX,
                            false
                        )
                    ]
                    .align_y(Center),
                    scroll(cards).height(Fill)
                ]
                .spacing(10)
                .into()
            }
        }
    }

    fn link(label: String, url: String) -> El<'static> {
        button(text(label).wrapping(text::Wrapping::WordOrGlyph))
            .style(|theme: &Theme, s| button::Style {
                text_color: theme.extended_palette().primary.strong.color,
                ..button::text(theme, s)
            })
            .padding(0)
            .on_press(M::OpenLink(url))
            .into()
    }
    fn about(&self) -> El<'_> {
        use updates::Status::*;
        let repo = "https://github.com/yrmuq/shinpi";
        let cfg = &self.ui.config;
        let padding = if cfg.settings_width < 540 { 12. } else { 23. };
        let width = cfg.settings_width as f32 - 24. - 2. * padding;
        let narrow = width < 470.;
        let logo = svg(svg::Handle::from_memory(
            include_bytes!("icon.svg").as_slice(),
        ))
        .width(cfg.logo_size as f32)
        .height(cfg.logo_size as f32);
        let branding = column![
            mouse_area(logo).on_press(M::LogoTapped),
            text(crate::channel::NAME).font(self.ui.bold()).size(16)
        ]
        .align_x(Center)
        .spacing(8)
        .width(Fill);
        let mut info = column![
            row![
                text(format!("{}:", self.ui.tr("Repository"))),
                Self::link("github".into(), repo.into())
            ]
            .spacing(6)
            .align_y(Center),
            row![
                text(self.ui.tr("License:")),
                Self::link(
                    "GPL-3.0-or-later".into(),
                    format!("{repo}/blob/main/LICENSE")
                )
            ]
            .spacing(6)
            .align_y(Center)
        ]
        .spacing(8)
        .width(Fill);
        let version = text(format!(
            "{}: {}",
            self.ui.tr("Version"),
            env!("CARGO_PKG_VERSION")
        ));
        if !cfg.auto_check_updates || matches!(self.update, Failed(_)) {
            let check = button(text(self.ui.tr("Check for updates")).center())
                .padding([5, 8])
                .style(|_, s| button_style(&self.ui.palette, s, false, ButtonKind::Control))
                .on_press_maybe((!matches!(self.update, Checking)).then_some(M::CheckUpdate));
            if width >= 680. || narrow && width >= 340. {
                info = info.push(row![version, check].spacing(6).align_y(Center));
            } else {
                info = info.push(version).push(check);
            }
        } else {
            info = info.push(version);
        }
        let status = match &self.update {
            Idle => None,
            Checking => Some(text(self.ui.tr("Checking for updates…"))),
            Current => Some(
                text(self.ui.tr("You are using the latest version."))
                    .color(Color::from_rgb8(39, 174, 96)),
            ),
            Available(v) => Some(text(self.ui.catalog.trf("Version {} is available.", &[v]))),
            Failed(e) => Some(text(e.message(&self.ui.catalog))),
        };
        if let Some(status) = status {
            info = info.push(status);
        }
        if matches!(self.update, Available(_)) {
            info = info.push(self.ui.action(
                "Open release",
                Some(M::OpenLink(format!("{repo}/releases/latest"))),
            ));
        }
        let header: El = if narrow {
            column![branding, info].spacing(16).into()
        } else {
            row![branding, info].spacing(20).align_y(Center).into()
        };
        let line = |a: El<'static>, b: El<'static>, c: El<'static>| {
            row![
                container(a).width((width * 0.30).min(106.)),
                container(b).width((width * 0.30).min(154.)),
                container(c).width(Fill)
            ]
            .spacing(8)
            .align_y(Center)
        };
        let label = |s: &str| text(self.ui.tr(s)).wrapping(text::Wrapping::WordOrGlyph);
        let heading = |s: &str| label(s).font(self.ui.bold()).into();
        let mut table = column![
            line(
                heading("Component"),
                heading("Upstream"),
                heading("Integration Details")
            ),
            iced::widget::rule::horizontal(1)
        ]
        .spacing(5)
        .width(Fill);
        for part in about::parts() {
            table = table
                .push(line(
                    text(part.name).wrapping(text::Wrapping::WordOrGlyph).into(),
                    Self::link(part.upstream, part.url),
                    label(&part.detail).into(),
                ))
                .push(iced::widget::rule::horizontal(1));
        }
        scroll(
            column![header, table]
                .spacing(self.ui.font_size.0 * 2. + 16.)
                .padding([23., padding])
                .width(Fill),
        )
        .height(Fill)
        .into()
    }
    fn dev(&self) -> El<'_> {
        let c = &self.ui.config;
        let mut body = column![
            self.number("Window width", Number::SettingsWidth, c.settings_width),
            self.number("Window height", Number::SettingsHeight, c.settings_height),
            self.number("Logo size", Number::Logo, c.logo_size),
            self.field(
                "Lock window resizing",
                checkbox(c.lock_window_size)
                    .style(check_style)
                    .on_toggle(M::LockWindowSize)
            ),
            self.field(
                "Automatically check for updates",
                checkbox(c.auto_check_updates)
                    .style(check_style)
                    .on_toggle(M::AutoCheckUpdates)
            ),
            self.ui.heading("Notification diagnostics"),
            self.ui.action(
                "Send test notification",
                (self.ui.config.notifications && !self.testing_notification)
                    .then_some(M::TestNotification)
            ),
        ]
        .spacing(10)
        .padding([2, 8]);
        if self.testing_notification {
            body = body.push(text(self.ui.tr("Sending a test notification…")));
        } else if let Some(result) = &self.notification_test {
            body=body.push(text(match result{
                Ok(id)=>self.ui.catalog.trf("The system accepted notification ID {}. If no popup appeared, check Do Not Disturb and shinpi notification permissions in KDE.",&[&id.to_string()]),
                Err(e)=>notification_error(&self.ui.catalog,e),
            }));
        }
        body = body
            .push(text(notify::diagnostics(
                c,
                &self.scan,
                now(),
                &self.ui.catalog,
            )))
            .push(self.ui.action("Icon sources", Some(M::Icons)));
        if self.icons_expanded {
            let mut names: Vec<_> = self.ui.graphics.keys().copied().collect();
            names.sort();
            for name in names {
                body = body.push(text(format!(
                    "{name}: {}",
                    icons::source_format(name).unwrap_or_else(|| self.ui.tr("Bundled"))
                )));
            }
        }
        scroll(body.push(self.ui.action("Reset", Some(M::ResetDev))))
            .height(Fill)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn menus_and_inputs_use_distinct_opaque_surfaces() {
        for theme in [Theme::Light, Theme::Dark] {
            let menu = dropdown_style(&theme);
            assert_eq!(menu.shadow.color.a, 0.);
            let button = menu_style(&theme, pick_list::Status::Active);
            assert_ne!(menu.background, button.background);
            for background in [
                button.background,
                menu.background,
                menu.selected_background,
                input_style(&theme, text_input::Status::Active).background,
                input_style(&theme, text_input::Status::Disabled).background,
            ] {
                assert!(matches!(background, iced::Background::Color(c) if c.a == 1.));
            }
        }
    }

    #[test]
    fn only_selected_settings_tabs_get_accent_borders() {
        for theme in ["light", "dark"] {
            let p = theme::system_palette(theme, None);
            for status in [
                button::Status::Active,
                button::Status::Hovered,
                button::Status::Pressed,
                button::Status::Disabled,
            ] {
                for selected in [true, false] {
                    let tab = button_style(&p, status, selected, ButtonKind::Tab);
                    assert_eq!(tab.border.color == color(p.outline), selected);
                    for kind in [ButtonKind::Control, ButtonKind::Tool] {
                        let style = button_style(&p, status, selected, kind);
                        assert_ne!(style.border.color, color(p.accent));
                        assert_ne!(style.border.color, color(p.outline));
                        if selected {
                            assert_eq!(style.background, Some(color(p.accent).into()));
                        }
                    }
                }
            }
        }
    }
}
