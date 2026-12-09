use super::{Action, Dispatch, Labels, MODES};
use ksni::blocking::TrayMethods;
use ksni::menu::{CheckmarkItem, StandardItem};

pub struct Indicator {
    dispatch: Dispatch,
    selected: Option<usize>,
    labels: Labels,
    visible: bool,
}

impl ksni::Tray for Indicator {
    const MENU_ON_ACTIVATE: bool = true;

    fn id(&self) -> String {
        "h3p".into()
    }
    fn title(&self) -> String {
        "H3P".into()
    }
    fn status(&self) -> ksni::Status {
        if self.visible {
            ksni::Status::Active
        } else {
            ksni::Status::Passive
        }
    }
    fn icon_name(&self) -> String {
        "audio-headphones".into()
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        let mut entries = vec![StandardItem {
            label: self.labels.heading.into(),
            enabled: false,
            ..Default::default()
        }
        .into()];
        for (index, label) in MODES.into_iter().zip(self.labels.modes) {
            entries.push(
                CheckmarkItem {
                    label: label.into(),
                    checked: self.selected == Some(index),
                    icon_name: [
                        "audio-volume-high-symbolic",
                        "audio-headphones-symbolic",
                        "audio-volume-muted-symbolic",
                    ][index - 1]
                        .into(),
                    activate: Box::new(move |tray: &mut Self| (tray.dispatch)(Action::Mode(index))),
                    ..Default::default()
                }
                .into(),
            );
        }
        entries.push(ksni::MenuItem::Separator);
        entries.push(
            StandardItem {
                label: self.labels.settings.into(),
                activate: Box::new(|tray: &mut Self| (tray.dispatch)(Action::Settings)),
                ..Default::default()
            }
            .into(),
        );
        entries.push(ksni::MenuItem::Separator);
        entries.push(
            StandardItem {
                label: self.labels.quit.into(),
                activate: Box::new(|tray: &mut Self| (tray.dispatch)(Action::Quit)),
                ..Default::default()
            }
            .into(),
        );
        entries
    }
}

pub struct NativeMenu(ksni::blocking::Handle<Indicator>);
impl NativeMenu {
    pub fn select(&self, selected: Option<usize>) {
        self.0.update(|tray| tray.selected = selected);
    }
    pub fn set_visible(&self, visible: bool) {
        self.0.update(|tray| tray.visible = visible);
    }
    pub fn set_labels(&self, labels: &Labels) {
        let labels = *labels;
        self.0.update(move |tray| tray.labels = labels);
    }
}
pub fn install(dispatch: Dispatch, labels: &Labels) -> anyhow::Result<NativeMenu> {
    Ok(NativeMenu(
        Indicator {
            dispatch,
            selected: None,
            labels: *labels,
            visible: true,
        }
        .assume_sni_available(true)
        .spawn()?,
    ))
}
