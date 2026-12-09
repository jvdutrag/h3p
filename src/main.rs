#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod audio_link;
mod ble;
mod controller;
mod diag;
mod prefs;
mod protocol;
mod tray;
mod ui_bridge;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use slint::{ComponentHandle, ModelRc, VecModel};
use tokio::sync::mpsc::unbounded_channel;

use controller::{Emit, UiCmd};
use protocol::keys::FUNCS;
use protocol::qcy::{Anc, Lang};

slint::include_modules!();

fn main() -> anyhow::Result<()> {
    // A release build has no console of its own. Attach to the parent terminal, when there is
    // one, so `--scan` and the logs still print. A double-click has no parent console.
    #[cfg(windows)]
    windows_console::attach_parent();

    let args: Vec<String> = std::env::args().skip(1).collect();
    if diag::run(&args) {
        return Ok(());
    }

    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("h3p=debug"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();

    if args.iter().any(|a| a == "--scan") {
        return scan_cli();
    }

    use slint::winit_030::{winit::event::WindowEvent, EventResult, WinitWindowAccessor};
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .select()?;
    let ui = MainWindow::new()?;
    ui.global::<AppState>()
        .set_eq_bands(ModelRc::from(Rc::new(VecModel::from(vec![0f32; 10]))));
    setup_prefs(&ui);

    let (cmd_tx, cmd_rx) = unbounded_channel::<(u64, UiCmd)>();
    let weak = ui.as_weak();
    let emit: Emit = Arc::new(move |evt| {
        let _ = weak.upgrade_in_event_loop(move |ui| ui_bridge::apply(&ui, evt));
    });
    let (focus_tx, focus_rx) = tokio::sync::watch::channel(false);
    let events = focus_tx.clone();
    let weak = ui.as_weak();
    ui.window().on_winit_window_event(move |_, event| {
        if let WindowEvent::ThemeChanged(theme) = event {
            if let Some(ui) = weak.upgrade() {
                let p = ui.global::<Prefs>();
                if p.get_theme_index() == 0 {
                    p.set_system_dark(*theme == slint::winit_030::winit::window::Theme::Dark);
                }
            }
        }
        if let WindowEvent::Focused(focused) = event {
            events.send_if_modified(|old| {
                let changed = *old != *focused;
                *old = *focused;
                changed
            });
        }
        EventResult::Propagate
    });

    let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
    {
        std::thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().expect("runtime tokio");
            rt.block_on(controller::run(
                ble::btle::BtleConnector::new(),
                cmd_rx,
                focus_rx,
                emit,
            ));
            let _ = done_tx.send(());
        });
    }

    let a = ui.global::<Actions>();
    macro_rules! send {
        ($tx:expr, $cmd:expr) => {{
            let _ = $tx.send((ui_bridge::next_revision(), $cmd));
        }};
    }
    {
        let tx = cmd_tx.clone();
        a.on_refresh(move || send!(tx, UiCmd::Refresh));
        let tx = cmd_tx.clone();
        a.on_republish(move || send!(tx, UiCmd::Republish));
        let tx = cmd_tx.clone();
        a.on_set_anc(move |mode, level| {
            if let Some(anc) = Anc::from_ui(mode.max(0) as usize, level.clamp(0, 2) as u8) {
                send!(tx, UiCmd::SetAnc(anc));
            }
        });
        let tx = cmd_tx.clone();
        a.on_set_eq_preset(move |i| send!(tx, UiCmd::SetEqPreset(i.max(0) as usize)));
        let tx = cmd_tx.clone();
        a.on_set_eq_band(move |i, v| send!(tx, UiCmd::SetEqBand(i.max(0) as usize, v as f64)));
        let tx = cmd_tx.clone();
        a.on_set_game_mode(move |on| send!(tx, UiCmd::SetGameMode(on)));
        let tx = cmd_tx.clone();
        a.on_set_ldac(move |on| send!(tx, UiCmd::SetLdac(on)));
        let tx = cmd_tx.clone();
        a.on_set_dual(move |on| send!(tx, UiCmd::SetDual(on)));
        let tx = cmd_tx.clone();
        a.on_set_sleep_mode(move |on| send!(tx, UiCmd::SetSleepMode(on)));
        let tx = cmd_tx.clone();
        a.on_set_balance(move |v| send!(tx, UiCmd::SetBalance(v.clamp(0, 100) as u8)));
        a.on_limit_ble_name(|name| {
            if name.len() <= protocol::adv::NAME_MAX_BYTES {
                return name;
            }
            let end = name
                .char_indices()
                .map(|(i, _)| i)
                .take_while(|&i| i <= protocol::adv::NAME_MAX_BYTES)
                .last()
                .unwrap_or(0);
            name[..end].into()
        });
        let tx = cmd_tx.clone();
        a.on_set_ble_name(move |s| send!(tx, UiCmd::SetBleName(s.to_string())));
        let tx = cmd_tx.clone();
        a.on_set_key(move |key, action, func_idx| {
            if let Some((func, _)) = FUNCS.get(func_idx.max(0) as usize) {
                send!(
                    tx,
                    UiCmd::SetKey {
                        key: key as u8,
                        action: action as u8,
                        func: *func
                    }
                );
            }
        });
        let tx = cmd_tx.clone();
        a.on_set_prompt_volume(move |i| {
            if let Some(v) = [3u8, 5, 8].get(i.max(0) as usize) {
                send!(tx, UiCmd::SetPromptVolume(*v));
            }
        });
        let tx = cmd_tx.clone();
        a.on_set_auto_off(move |i| {
            if let Some(v) = [Some(5u16), Some(10), Some(30), Some(60), None].get(i.max(0) as usize)
            {
                send!(tx, UiCmd::SetAutoOff(*v));
            }
        });
        let tx = cmd_tx.clone();
        a.on_set_shutdown(move |i| {
            if let Some(v) =
                [None, Some(15u16), Some(30), Some(60), Some(90)].get(i.max(0) as usize)
            {
                send!(tx, UiCmd::SetShutdownTimer(*v));
            }
        });
        let tx = cmd_tx.clone();
        a.on_set_language(move |i| send!(tx, UiCmd::SetLanguage(Lang::from_ui(i.max(0) as usize))));
    }

    ui.show()?;
    apply_theme(
        &ui.as_weak(),
        prefs::Theme::from_ui(ui.global::<Prefs>().get_theme_index()),
    );
    if let Some(focused) = ui.window().with_winit_window(|w| w.has_focus()) {
        focus_tx.send_replace(focused);
    }
    let weak = ui.as_weak();
    let tx = cmd_tx.clone();
    let dispatch: tray::Dispatch = Arc::new(move |action| {
        #[cfg(target_os = "linux")]
        let token = ksni::current_xdg_activation_token();
        let tx = tx.clone();
        let _ = weak.upgrade_in_event_loop(move |ui| match action {
            tray::Action::Settings => {
                if let Err(e) = ui.show() {
                    tracing::warn!("Failed to open the window: {e}");
                    return;
                }
                ui.window().with_winit_window(|w| {
                    w.set_minimized(false);
                    w.focus_window();
                    #[cfg(target_os = "linux")]
                    if let Err(e) = tray::wayland::present(w, token) {
                        tracing::warn!("Failed to activate the Wayland window: {e}");
                    }
                });
            }
            tray::Action::Quit => {
                let _ = slint::quit_event_loop();
            }
            tray::Action::Mode(index) => {
                tray::restore_selection();
                let state = ui.global::<AppState>();
                let level = state.get_anc_level().clamp(0, 2) as u8;
                if let Some(anc) = Anc::from_ui(index, level) {
                    state.set_anc_index(index as i32);
                    send!(tx, UiCmd::TrayAnc(anc));
                }
            }
        });
    });
    slint::Timer::single_shot(Duration::ZERO, move || {
        if let Err(e) = tray::start(dispatch) {
            tracing::warn!("System menu unavailable: {e}");
        }
    });
    let _audio_poll = watch_audio_link(&ui);
    let focus = focus_tx.clone();
    ui.window().on_close_requested(move || {
        if !tray::is_available() {
            let _ = slint::quit_event_loop();
        }
        focus.send_replace(false);
        slint::CloseRequestResponse::HideWindow
    });
    slint::run_event_loop_until_quit()?;

    focus_tx.send_replace(false);
    let _ = cmd_tx.send((ui_bridge::next_revision(), UiCmd::Shutdown));
    let _ = done_rx.recv_timeout(Duration::from_secs(3));
    Ok(())
}

/// Polls whether the headset's audio link is connected to this computer.
fn watch_audio_link(ui: &MainWindow) -> slint::Timer {
    use std::sync::atomic::{AtomicBool, Ordering};
    let in_flight = Arc::new(AtomicBool::new(false));
    let weak = ui.as_weak();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_secs(3),
        move || {
            let Some(ui) = weak.upgrade() else { return };
            let mac = ui.global::<AppState>().get_mac().to_string();
            if mac == "—" || in_flight.swap(true, Ordering::SeqCst) {
                return;
            }
            let (weak, in_flight) = (weak.clone(), in_flight.clone());
            std::thread::spawn(move || {
                let link = match audio_link::query(&mac) {
                    audio_link::AudioLink::Unknown => AudioLink::Unknown,
                    audio_link::AudioLink::Connected => AudioLink::Connected,
                    audio_link::AudioLink::Disconnected => AudioLink::Disconnected,
                };
                in_flight.store(false, Ordering::SeqCst);
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    ui.global::<AppState>().set_audio_link(link);
                });
            });
        },
    );
    timer
}

/// Applies the saved preferences and wires up the settings page controls.
fn setup_prefs(ui: &MainWindow) {
    let saved = prefs::Prefs::load();
    apply_language(saved.language);
    tray::set_visible(saved.show_tray_icon);

    let p = ui.global::<Prefs>();
    p.set_language_index(saved.language.ui_index());
    p.set_show_tray_icon(saved.show_tray_icon);
    p.set_theme_index(saved.theme.ui_index());
    p.set_app_version(env!("CARGO_PKG_VERSION").into());

    let current = Rc::new(std::cell::RefCell::new(saved));
    let state = current.clone();
    p.on_set_language(move |i| {
        let mut prefs = state.borrow_mut();
        prefs.language = prefs::Language::from_ui(i);
        apply_language(prefs.language);
        prefs.save();
    });
    let state = current.clone();
    let weak = ui.as_weak();
    p.on_set_theme(move |i| {
        let mut prefs = state.borrow_mut();
        prefs.theme = prefs::Theme::from_ui(i);
        apply_theme(&weak, prefs.theme);
        prefs.save();
    });
    p.on_set_show_tray_icon(move |visible| {
        let mut prefs = current.borrow_mut();
        prefs.show_tray_icon = visible;
        tray::set_visible(visible);
        prefs.save();
    });
}

/// Adjusts the native window (title bar) to the chosen theme. With "System", hands control back to the
/// system and tells the UI whether it is dark; the UI applies the scheme to `Palette`.
/// The winit window only exists after the event loop starts, so it retries until it does.
fn apply_theme(ui: &slint::Weak<MainWindow>, theme: prefs::Theme) {
    apply_theme_attempt(ui.clone(), theme, 0);
}

fn apply_theme_attempt(weak: slint::Weak<MainWindow>, theme: prefs::Theme, attempt: u32) {
    use slint::winit_030::{winit::window::Theme, WinitWindowAccessor};
    let Some(ui) = weak.upgrade() else {
        return;
    };
    let forced = match theme {
        prefs::Theme::System => None,
        prefs::Theme::Light => Some(Theme::Light),
        prefs::Theme::Dark => Some(Theme::Dark),
    };
    if ui
        .window()
        .with_winit_window(|w| w.set_theme(forced))
        .is_none()
    {
        if attempt < 40 {
            slint::Timer::single_shot(Duration::from_millis(50), move || {
                apply_theme_attempt(weak, theme, attempt + 1)
            });
        }
        return;
    }
    if forced.is_none() {
        // The effective appearance is only updated after the system processes the switch.
        slint::Timer::single_shot(Duration::from_millis(50), move || {
            if let Some(ui) = weak.upgrade() {
                if let Some(theme) = ui.window().with_winit_window(|w| w.theme()).flatten() {
                    ui.global::<Prefs>().set_system_dark(theme == Theme::Dark);
                }
            }
        });
    }
}

fn apply_language(language: prefs::Language) {
    let locale = language.resolve();
    if let Err(e) = slint::select_bundled_translation(locale.bundle()) {
        tracing::warn!(
            "Failed to select the {} translation: {e:?}",
            locale.bundle()
        );
    }
    tray::set_locale(locale);
}

#[cfg(windows)]
mod windows_console {
    use std::ffi::c_void;

    const INVALID_HANDLE: isize = -1;
    const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;
    const STD_OUTPUT_HANDLE: u32 = 0xFFFF_FFF5;
    const STD_ERROR_HANDLE: u32 = 0xFFFF_FFF4;
    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const FILE_SHARE_READ: u32 = 1;
    const FILE_SHARE_WRITE: u32 = 2;
    const OPEN_EXISTING: u32 = 3;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
        fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            security: *mut c_void,
            disposition: u32,
            flags: u32,
            template: *mut c_void,
        ) -> *mut c_void;
        fn SetStdHandle(std_handle: u32, handle: *mut c_void) -> i32;
    }

    pub fn attach_parent() {
        unsafe {
            if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
                return;
            }
            for std_handle in [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
                let name: Vec<u16> = "CONOUT$".encode_utf16().chain(Some(0)).collect();
                let handle = CreateFileW(
                    name.as_ptr(),
                    GENERIC_READ | GENERIC_WRITE,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    std::ptr::null_mut(),
                    OPEN_EXISTING,
                    0,
                    std::ptr::null_mut(),
                );
                if !handle.is_null() && handle as isize != INVALID_HANDLE {
                    SetStdHandle(std_handle, handle);
                }
            }
        }
    }
}

fn scan_cli() -> anyhow::Result<()> {
    use ble::transport::{Connector, Progress};
    let rt = tokio::runtime::Runtime::new()?;
    rt.block_on(async {
        let mut c = ble::btle::BtleConnector::new();
        let mut progress = |p: Progress| println!("{p:?}");
        let r = c.scan(Duration::from_secs(10), &mut progress).await;
        println!("resultado: {r:?}");
    });
    Ok(())
}
