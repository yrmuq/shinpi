// Lay out both cards at full size and reveal only the area configured by the compositor.
use crate::{Backend, Layout as PanelLayout, Message, Panel, Transition};
use iced::{
    advanced::{
        layout, mouse, overlay, renderer,
        widget::{tree, Tree},
        Clipboard, Layout, Renderer as _, Shell, Widget,
    },
    window, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector,
};

pub struct Viewport<'a> {
    children: [Element<'a, Message>; 2],
    geometry: PanelLayout,
    backend: Backend,
    requested: f32,
    transition: Option<Transition>,
    animate: Option<window::Id>,
}

#[derive(Default)]
struct Pointer {
    sample: Option<(Point, f32)>,
    sizes: Vec<f32>,
}

impl Pointer {
    // Wayland may deliver motion from an intermediate resize with the next button press.
    fn resized(&mut self, height: f32) {
        if !self.sizes.contains(&height) {
            self.sizes.push(height);
        }
    }

    fn observe(&mut self, cursor: mouse::Cursor, height: f32) {
        if let mouse::Cursor::Available(p) = cursor {
            self.resized(height);
            if self.sample.is_none_or(|(last, h)| {
                let at = h + (p.y - last.y);
                let matches = |size: &f32| (at - size).abs() < 0.01;
                last.x != p.x
                    || !self.sizes.iter().any(matches)
                    || (matches(&height) && h != height)
            }) {
                self.sizes.clear();
                self.sizes.push(height);
                self.sample = Some((p, height));
            }
        }
    }

    fn local(&self, cursor: mouse::Cursor, height: f32, top: bool) -> mouse::Cursor {
        match (cursor, self.sample) {
            (mouse::Cursor::Available(_), Some((last, h))) if !top => {
                mouse::Cursor::Available(Point::new(last.x, last.y + height - h))
            }
            _ => cursor,
        }
    }
}

// In an ordinary Wayland window keep the header in place and scroll within the available space.
fn fixed_heights(height: f32, geometry: PanelLayout, requested: f32) -> (f32, f32) {
    let full = geometry.logical(geometry.history);
    let history = full.min((height - crate::shell::HEADER as f32).max(0.));
    let progress = ((requested - geometry.logical(geometry.devices)) / full.max(1.)).clamp(0., 1.);
    (height - history * progress, history)
}

impl<'a> Viewport<'a> {
    pub fn view(
        panel: &Panel,
        surface: PanelLayout,
        backend: Backend,
        devices: Element<'a, Message>,
        history: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let geometry = panel.layout.unwrap_or(surface);
        let visible = if backend == Backend::Layer {
            surface.height()
        } else {
            panel.motion.map_or(geometry.height(), |m| m.height.max(1))
        };
        Element::new(Self {
            children: [devices, history],
            geometry,
            backend,
            requested: geometry.logical(visible),
            transition: panel.motion.map(|m| m.kind),
            animate: panel
                .panel
                .filter(|_| panel.motion.is_some_and(|m| m.height > 0)),
        })
    }

    fn visible(&self, mut bounds: Rectangle) -> Rectangle {
        if self.backend == Backend::Layer {
            let height = self.requested.min(bounds.height);
            if !self.geometry.top() {
                bounds.y += bounds.height - height;
            }
            bounds.height = height;
        }
        bounds
    }

    fn offsets(&self, h: f32) -> [f32; 2] {
        let d = self.geometry.logical(self.geometry.devices);
        let n = self.geometry.logical(self.geometry.history);
        if self.transition == Some(Transition::Notice) {
            // Clip the incoming row at the outer edge, leaving existing rows in place.
            if self.geometry.top() {
                [0., d]
            } else {
                [h - d, h - d - n]
            }
        } else if matches!(self.transition, Some(Transition::Open | Transition::Close)) {
            let full = self.geometry.logical(self.geometry.height());
            if self.geometry.top() {
                [h - full, h - full + d]
            } else {
                [full - d, full - d - n]
            }
        } else if self.geometry.top() {
            [0., h - n]
        } else {
            [h - d, 0.]
        }
    }
    fn clips(&self, layout: Layout<'_>) -> [Rectangle; 2] {
        let bounds = self.visible(layout.bounds());
        let devices = layout.children().next().unwrap().bounds();
        let mut history = bounds;
        if self.backend == Backend::Wayland || self.geometry.top() {
            history.y = devices.y + devices.height;
            history.height = (bounds.y + bounds.height - history.y).max(0.);
        } else {
            history.height = (devices.y - bounds.y).max(0.);
        }
        [devices.intersection(&bounds).unwrap_or_default(), history]
    }
    fn cursor(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor) -> mouse::Cursor {
        tree.state.downcast_ref::<Pointer>().local(
            cursor,
            layout.bounds().height,
            self.backend != Backend::X11 || self.geometry.top(),
        )
    }
}

impl Widget<Message, Theme, Renderer> for Viewport<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Pointer>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Pointer::default())
    }
    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.children)
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let size = limits.max();
        tree.state.downcast_mut::<Pointer>().resized(self.requested);
        let visible = self.visible(Rectangle::with_size(size));
        let (offsets, heights) = if self.backend == Backend::Wayland {
            let (devices, history) = fixed_heights(size.height, self.geometry, self.requested);
            ([0., size.height - history], [devices, history])
        } else {
            (
                self.offsets(visible.height),
                [
                    self.geometry.logical(self.geometry.devices),
                    self.geometry.logical(self.geometry.history),
                ],
            )
        };
        let nodes = self
            .children
            .iter_mut()
            .enumerate()
            .map(|(i, child)| {
                let dims = Size::new(size.width, heights[i]);
                child
                    .as_widget_mut()
                    .layout(
                        &mut tree.children[i],
                        renderer,
                        &layout::Limits::new(dims, dims),
                    )
                    .move_to(Point::new(0., visible.y + offsets[i]))
            })
            .collect();
        layout::Node::with_children(size, nodes)
    }
    fn operate(
        &mut self,
        _: &mut Tree,
        layout: Layout<'_>,
        _: &Renderer,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
        use iced_exwlshell::{InputRegionActions, IntoRegionAction};
        if self.backend == Backend::Layer {
            let visible = self.visible(layout.bounds());
            let mut input = visible * self.geometry.scale;
            input.y = input.y.round();
            input.width = input.width.round();
            input.height = input.height.round();
            if let Ok(region) = input.to_add() {
                operation.custom(None, visible, &mut InputRegionActions(vec![region]));
            }
        }
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let pointer = tree.state.downcast_mut::<Pointer>();
        if matches!(
            event,
            Event::Mouse(mouse::Event::CursorLeft | mouse::Event::CursorEntered)
        ) {
            *pointer = Pointer::default();
        }
        pointer.observe(cursor, layout.bounds().height);
        if self.backend != Backend::X11
            && matches!(event, Event::Window(window::Event::RedrawRequested(_)))
        {
            if let Some(id) = self.animate {
                shell.publish(Message::Frame(id));
            }
        }
        let cursor = self.cursor(tree, layout, cursor);
        let clips = self.clips(layout);
        for (i, node) in layout.children().enumerate() {
            if let Some(clip) = clips[i].intersection(viewport) {
                let pointer = if cursor.is_over(clip) {
                    cursor
                } else {
                    mouse::Cursor::Unavailable
                };
                self.children[i].as_widget_mut().update(
                    &mut tree.children[i],
                    event,
                    node,
                    pointer,
                    renderer,
                    clipboard,
                    shell,
                    &clip,
                );
            }
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let cursor = self.cursor(tree, layout, cursor);
        let clips = self.clips(layout);
        for (i, node) in layout.children().enumerate() {
            if let Some(clip) = clips[i].intersection(viewport) {
                renderer.with_layer(clip, |renderer| {
                    self.children[i].as_widget().draw(
                        &tree.children[i],
                        renderer,
                        theme,
                        style,
                        node,
                        cursor,
                        &clip,
                    )
                });
            }
        }
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let cursor = self.cursor(tree, layout, cursor);
        let clips = self.clips(layout);
        for (i, node) in layout.children().enumerate() {
            if cursor.is_over(clips[i]) {
                return self.children[i].as_widget().mouse_interaction(
                    &tree.children[i],
                    node,
                    cursor,
                    viewport,
                    renderer,
                );
            }
        }
        mouse::Interaction::None
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        if self.animate.is_some() {
            return None;
        }
        overlay::from_children(
            &mut self.children,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordinary_wayland_window_keeps_controls_visible() {
        let mut cfg = crate::config::Config::default();
        cfg.record_notice("test".into(), 0, true);
        let geometry = crate::shell::layout(&cfg, &[], None);
        let closed = geometry.logical(geometry.devices);
        let open = geometry.height() as f32;
        assert_eq!(fixed_heights(open, geometry, closed), (open, 76.));
        assert_eq!(fixed_heights(open, geometry, open), (closed, 76.));
        assert_eq!(fixed_heights(120., geometry, open), (52., 68.));
    }

    #[test]
    fn stationary_pointer_tracks_the_header_in_both_directions() {
        for (before, after) in [(144., 232.), (232., 144.), (232., 207.)] {
            let mut pointer = Pointer::default();
            let at = |h: f32| mouse::Cursor::Available(Point::new(150., h - 120.));
            pointer.observe(at(before), before);
            let intermediate = (before + after) / 2.;
            pointer.resized(intermediate);
            pointer.observe(at(before), after);
            assert_eq!(pointer.local(at(before), after, false), at(after));
            assert_eq!(pointer.local(at(before), after, true), at(before));
            pointer.observe(at(intermediate), after);
            assert_eq!(pointer.local(at(intermediate), after, false), at(after));
            pointer.observe(at(after), after);
            assert_eq!(pointer.local(at(after), after, false), at(after));
            pointer.observe(at(intermediate), after);
            assert_eq!(
                pointer.local(at(intermediate), after, false),
                at(intermediate)
            );
        }
    }
}
