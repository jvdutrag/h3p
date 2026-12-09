use std::sync::Arc;

use crate::prefs::Locale;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub mod wayland;
#[cfg(target_os = "linux")]
use linux::{install, NativeMenu};
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod desktop;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use desktop::{install, NativeMenu};

#[derive(Clone, Copy)]
pub enum Action {
    Mode(usize),
    Settings,
    Quit,
}

/// Menu mode indices (same as `Anc::from_ui`).
const MODES: [usize; 3] = [1, 2, 3];

/// Native menu texts, which live outside the Slint UI and are therefore translated here.
#[derive(Clone, Copy)]
pub struct Labels {
    pub heading: &'static str,
    pub modes: [&'static str; 3],
    pub settings: &'static str,
    pub quit: &'static str,
}

pub fn labels(locale: Locale) -> Labels {
    match locale {
        Locale::En => Labels {
            heading: "Listening Mode",
            modes: ["Transparency", "Adaptive", "Noise Cancellation"],
            settings: "Settings...",
            quit: "Quit H3P",
        },
        Locale::PtBr => Labels {
            heading: "Modo de escuta",
            modes: ["Transparência", "Adaptativo", "Cancelamento de ruído"],
            settings: "Configurações...",
            quit: "Sair do H3P",
        },
    }
}

pub type Dispatch = Arc<dyn Fn(Action) + Send + Sync>;

thread_local! {
    static MENU: std::cell::OnceCell<NativeMenu> = const { std::cell::OnceCell::new() };
    static CONFIRMED: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    static LOCALE: std::cell::Cell<Locale> = const { std::cell::Cell::new(Locale::En) };
    static VISIBLE: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

pub fn start(dispatch: Dispatch) -> anyhow::Result<()> {
    let menu = install(dispatch, &labels(LOCALE.get()))?;
    menu.select(CONFIRMED.get());
    if !VISIBLE.get() {
        menu.set_visible(false);
    }
    MENU.with(|slot| {
        let _ = slot.set(menu);
    });
    Ok(())
}

pub fn confirm(anc: crate::protocol::qcy::Anc) {
    let mode = match anc.to_ui() {
        Some((index @ 1..=2, _)) => Some(index),
        Some((3..=6, _)) => Some(3),
        _ => None,
    };
    if CONFIRMED.replace(mode) != mode {
        restore_selection();
    }
}

pub fn restore_selection() {
    MENU.with(|slot| {
        if let Some(menu) = slot.get() {
            menu.select(CONFIRMED.get());
        }
    });
}

/// Troca o idioma do menu. Pode ser chamada antes de `start`.
pub fn set_locale(locale: Locale) {
    if LOCALE.replace(locale) != locale {
        MENU.with(|slot| {
            if let Some(menu) = slot.get() {
                menu.set_labels(&labels(locale));
            }
        });
    }
}

/// Shows or hides the icon. Can be called before `start`.
pub fn set_visible(visible: bool) {
    VISIBLE.set(visible);
    MENU.with(|slot| {
        if let Some(menu) = slot.get() {
            menu.set_visible(visible);
        }
    });
}

/// Whether the icon is in the menu bar, so a hidden window can still be reopened.
pub fn is_available() -> bool {
    VISIBLE.get() && MENU.with(|slot| slot.get().is_some())
}
