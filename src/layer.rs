use super::*;
use iced::{widget::space, Element, Theme};
use iced_exwlshell::shell::ShellReceiver;
use tokio::sync::watch;

type Snapshot = Option<Arc<Panel>>;

// Only the layer renderer owns Wayland surfaces. The main daemon owns all mutable application state.
struct Renderer {
    current: Snapshot,
    sender: UnboundedSender<Message>,
    events: ShellReceiver,
    activation: Option<shell::Activation>,
}
impl Renderer {
    fn update(&mut self, msg: Message) -> Task<Message> {
        if let Message::Shell(ShellEvent::NewShell(info)) = &msg {
            if let Some(panel) = self
                .current
                .as_ref()
                .filter(|p| p.panel == Some(info.window))
            {
                if let (Some(protocol), Some(token)) = (&self.activation, &panel.activation) {
                    return shell::activate(info.window, protocol.clone(), token.clone());
                }
            }
        }
        let Message::Render(next) = msg else {
            let _ = self.sender.send(msg);
            return Task::none();
        };
        let old = self.current.take();
        self.current = next;
        let old_id = old.as_ref().and_then(|p| p.panel);
        let id = self.current.as_ref().and_then(|p| p.panel);
        let layout = self.current.as_ref().and_then(|p| p.layout);
        if old_id != id {
            let mut work = vec![];
            if let Some(id) = old_id {
                work.push(window::close(id));
            }
            if let (Some(id), Some(layout)) = (id, layout) {
                work.push(layout.open_layer(id));
            }
            return Task::batch(work);
        }
        if let (Some(id), Some(layout)) = (id, layout) {
            if old.and_then(|p| p.layout) != Some(layout) {
                return layout.resize(Backend::Layer, id);
            }
        }
        Task::none()
    }
    fn view(&self, id: Id) -> Element<'_, Message> {
        if let Some(p) = self.current.as_ref().filter(|p| p.panel == Some(id)) {
            if let Some(layout) = p.layout {
                return p.panel_view(layout);
            }
        }
        space().into()
    }
    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            self.events.listen().map(Message::Shell),
            iced::event::listen_with(|event, _, id| match event {
                iced::Event::Window(e) => Some(Message::Window(id, e)),
                iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                    key, modifiers, ..
                }) => Some(Message::Key(id, key, modifiers.shift())),
                _ => None,
            }),
        ])
    }
    fn theme(&self, id: Id) -> Theme {
        self.current.as_ref().map_or(Theme::Light, |p| p.theme(id))
    }
    fn style(&self, theme: &Theme) -> iced::theme::Style {
        self.current
            .as_ref()
            .map_or_else(|| iced::theme::default(theme), |p| p.style(theme))
    }
}
pub fn start(
    settings: iced::Settings,
    sender: UnboundedSender<Message>,
) -> watch::Sender<Snapshot> {
    let (tx, rx) = watch::channel(None);
    std::thread::spawn(move || {
        let (shell_broadcast, events) = iced_exwlshell::shell::channel();
        let errors = sender.clone();
        let init = move || {
            let changes = iced::futures::stream::unfold(rx.clone(), |mut rx| async move {
                rx.changed().await.ok()?;
                let panel = rx.borrow_and_update().clone();
                Some((panel, rx))
            });
            (
                Renderer {
                    current: None,
                    sender: sender.clone(),
                    events: events.clone(),
                    activation: shell::activation_protocol(),
                },
                Task::run(changes, Message::Render),
            )
        };
        if let Err(e) =
            iced_exwlshell::daemon(init, || "shinpi".into(), Renderer::update, Renderer::view)
                .settings(settings)
                .subscription(Renderer::subscription)
                .theme(Renderer::theme)
                .style(Renderer::style)
                .wl_settings(ExWlSettings {
                    shell_broadcast,
                    keep_compositor_alive: true,
                    layer_settings: LayerShellSettings {
                        start_mode: StartMode::Background,
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .run()
        {
            let _ = errors.send(Message::LayerStopped(e.to_string()));
        }
    });
    tx
}
