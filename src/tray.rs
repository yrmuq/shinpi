use crate::Message;
use tokio::sync::mpsc::UnboundedSender;
pub struct Tray {
    pub sender: UnboundedSender<Message>,
    pub icons: Vec<ksni::Icon>,
    pub summary: String,
    pub labels: [String; 3],
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        crate::channel::SLUG.into()
    }
    fn title(&self) -> String {
        crate::channel::NAME.into()
    }
    fn category(&self) -> ksni::Category {
        ksni::Category::Hardware
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        self.icons.clone()
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: crate::channel::NAME.into(),
            description: self.summary.clone(),
            ..Default::default()
        }
    }
    fn activate(&mut self, x: i32, y: i32) {
        let _ = self.sender.send(Message::Toggle(
            Some((x, y)),
            ksni::current_xdg_activation_token(),
        ));
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        [
            (self.labels[0].clone(), Message::Refresh),
            (self.labels[1].clone(), Message::Settings),
            (self.labels[2].clone(), Message::Quit),
        ]
        .into_iter()
        .map(|(label, command)| {
            ksni::menu::StandardItem {
                label,
                activate: Box::new(move |this: &mut Self| {
                    let _ = this.sender.send(command.clone());
                }),
                ..Default::default()
            }
            .into()
        })
        .collect()
    }
}
