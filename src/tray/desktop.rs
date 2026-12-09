use super::{Action, Dispatch, Labels, MODES};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub struct NativeMenu {
    tray: TrayIcon,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    menu: Menu,
    heading: MenuItem,
    modes: Vec<(usize, CheckMenuItem)>,
    settings: MenuItem,
    quit: MenuItem,
}

#[cfg(target_os = "windows")]
fn mode_label(index: usize, label: &str) -> String {
    format!("{}   {label}", ["◌", "≈", "⊘"][index - 1])
}

#[cfg(not(target_os = "windows"))]
fn mode_label(_index: usize, label: &str) -> String {
    label.to_string()
}

impl NativeMenu {
    pub fn select(&self, selected: Option<usize>) {
        for (index, item) in &self.modes {
            item.set_checked(Some(*index) == selected);
        }
    }

    pub fn set_visible(&self, visible: bool) {
        if let Err(e) = self.tray.set_visible(visible) {
            tracing::warn!("Failed to change the menu bar icon visibility: {e}");
        }
    }

    pub fn set_labels(&self, labels: &Labels) {
        self.heading.set_text(labels.heading);
        for ((index, item), label) in self.modes.iter().zip(labels.modes) {
            item.set_text(mode_label(*index, label));
        }
        self.settings.set_text(labels.settings);
        self.quit.set_text(labels.quit);
        #[cfg(target_os = "macos")]
        retitle_heading(&self.menu, labels.heading);
    }
}

pub fn install(dispatch: Dispatch, labels: &Labels) -> anyhow::Result<NativeMenu> {
    let menu = Menu::new();
    let heading = MenuItem::new(labels.heading, false, None);
    menu.append(&heading)?;
    let mut modes = Vec::new();
    let mut actions = Vec::new();
    for (index, label) in MODES.into_iter().zip(labels.modes) {
        let item = CheckMenuItem::new(mode_label(index, label), true, false, None);
        actions.push((item.id().clone(), Action::Mode(index)));
        menu.append(&item)?;
        modes.push((index, item));
    }
    let settings = MenuItem::new(labels.settings, true, None);
    actions.push((settings.id().clone(), Action::Settings));
    let quit = MenuItem::new(labels.quit, true, None);
    actions.push((quit.id().clone(), Action::Quit));
    menu.append_items(&[
        &PredefinedMenuItem::separator(),
        &settings,
        &PredefinedMenuItem::separator(),
        &quit,
    ])?;
    #[cfg(target_os = "macos")]
    decorate(&menu, labels.heading);
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu.clone()))
        .with_tooltip("H3P")
        .with_icon(Icon::from_rgba(
            include_bytes!("headphones.rgba").to_vec(),
            32,
            32,
        )?)
        .with_icon_as_template(true)
        .build()?;
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        if let Some((_, action)) = actions.iter().find(|(id, _)| *id == event.id) {
            dispatch(*action);
        }
    }));
    Ok(NativeMenu {
        tray,
        menu,
        heading,
        modes,
        settings,
        quit,
    })
}

#[cfg(target_os = "macos")]
fn native_menu(menu: &Menu) -> &objc2_app_kit::NSMenu {
    use tray_icon::menu::ContextMenu;
    unsafe { &*menu.ns_menu().cast::<objc2_app_kit::NSMenu>() }
}

#[cfg(target_os = "macos")]
fn decorate(menu: &Menu, heading: &str) {
    use objc2::MainThreadOnly;
    use objc2_app_kit::{NSImage, NSMenuItem};
    use objc2_foundation::NSString;

    let native = native_menu(menu);
    if objc2::available!(macos = 14.0) {
        let item = NSMenuItem::sectionHeaderWithTitle(&NSString::from_str(heading), native.mtm());
        native.removeItemAtIndex(0);
        native.insertItem_atIndex(&item, 0);
    }
    for (offset, symbol) in ["ear", "waveform", "speaker.slash"].into_iter().enumerate() {
        if let Some(item) = native.itemAtIndex(1 + offset as isize) {
            let icon = NSImage::imageWithSystemSymbolName_accessibilityDescription(
                &NSString::from_str(symbol),
                None,
            );
            item.setImage(icon.as_deref());
        }
    }
}

/// On macOS 14+ the title is a native section header, outside `muda`'s control.
#[cfg(target_os = "macos")]
fn retitle_heading(menu: &Menu, heading: &str) {
    use objc2_foundation::NSString;
    if objc2::available!(macos = 14.0) {
        if let Some(item) = native_menu(menu).itemAtIndex(0) {
            item.setTitle(&NSString::from_str(heading));
        }
    }
}
