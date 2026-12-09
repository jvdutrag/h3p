use std::cell::{Cell, RefCell};

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::controller::UiEvt;
use crate::protocol::eq;
use crate::protocol::keys;
use crate::protocol::model::{ConnState as Conn, DeviceState};
use crate::{AppState, ConnState, KeySlot, MainWindow};

thread_local! {
    static SUBMITTED: Cell<u64> = const { Cell::new(0) };
    static SETTLED: Cell<u64> = const { Cell::new(0) };
    static LAST_NAME: RefCell<Option<String>> = const { RefCell::new(None) };
}

pub fn next_revision() -> u64 {
    SUBMITTED.with(|s| {
        s.set(s.get() + 1);
        s.get()
    })
}

pub fn apply(ui: &MainWindow, evt: UiEvt) {
    match evt {
        UiEvt::Settled(revision, s) => {
            SETTLED.set(revision);
            apply_state(ui, &s);
        }
        UiEvt::State(s) => apply_state(ui, &s),
    }
}

fn index_of<T: PartialEq + Copy>(list: &[T], v: T) -> i32 {
    list.iter().position(|x| *x == v).map_or(-1, |i| i as i32)
}

fn apply_state(ui: &MainWindow, s: &DeviceState) {
    if let Some(anc) = s.anc {
        crate::tray::confirm(anc);
    }
    let a = ui.global::<AppState>();
    a.set_conn(match s.conn {
        Conn::Idle => ConnState::Idle,
        Conn::Scanning => ConnState::Scanning,
        Conn::Connecting => ConnState::Connecting,
        Conn::Init => ConnState::Init,
        Conn::Syncing => ConnState::Syncing,
        Conn::Ready => ConnState::Ready,
        Conn::Reconnecting => ConnState::Reconnecting,
        Conn::Standby => ConnState::Standby,
        Conn::Released => ConnState::Released,
        Conn::Error => ConnState::Error,
    });
    a.set_status_text(s.status.clone().into());
    a.set_busy(s.busy);
    a.set_device_name(s.name.clone().unwrap_or_else(|| "—".into()).into());
    a.set_battery_level(s.battery.map_or(-1, |(p, _)| p.into()));
    a.set_battery_charging(s.battery.is_some_and(|(_, c)| c));
    a.set_firmware(
        s.firmware
            .map_or("—".to_string(), |f| format!("RCSP 0x{f:04X}"))
            .into(),
    );
    a.set_mac(s.classic_mac.clone().unwrap_or_else(|| "—".into()).into());

    if SUBMITTED.get() != SETTLED.get() {
        return;
    }

    if let Some((i, lvl)) = s.anc.and_then(|x| x.to_ui()) {
        a.set_anc_index(i as i32);
        // Only the noise, travel and indoor modes have an intensity. Other modes report
        // placeholder levels (e.g. 4 for transparency) that must not leak into the next switch.
        if (3..=5).contains(&i) {
            a.set_anc_level(i32::from(lvl.min(2)));
        }
    }
    if let Some(e) = &s.eq {
        a.set_eq_preset_index(
            eq::preset_ui_position(e.index).map_or(eq::PRESETS.len() as i32, |p| p as i32),
        );
        a.set_eq_label(eq::describe_index(e.index).into());
        a.set_eq_master(format!("{:.2} dB", e.master_db).into());
    }
    a.set_eq_spatial_active(
        s.spatial == Some(true) || s.eq.as_ref().is_some_and(|e| e.index == eq::SPATIAL_INDEX),
    );
    let model = a.get_eq_bands();
    for (i, g) in s.manual_gains.iter().enumerate() {
        if model
            .row_data(i)
            .is_none_or(|old| (old - *g as f32).abs() > f32::EPSILON)
        {
            model.set_row_data(i, *g as f32);
        }
    }

    if let Some(v) = s.game_mode {
        a.set_game_mode(v);
    }
    a.set_ldac(s.ldac.unwrap_or(false));
    a.set_dual(s.dual.unwrap_or(false));
    a.set_sleep_mode(s.sleep_mode.unwrap_or(false));
    if let Some(b) = s.balance {
        a.set_balance(b.into());
    }

    if let Some(n) = &s.name {
        LAST_NAME.with(|l| {
            if l.borrow().as_ref() != Some(n) {
                a.set_ble_name(SharedString::from(n.as_str()));
                *l.borrow_mut() = Some(n.clone());
            }
        });
    }
    if let Some((cur, _)) = s.prompt_volume {
        a.set_prompt_volume_index(index_of(&[3, 5, 8], cur));
    }
    if let Some(m) = s.auto_off {
        a.set_auto_off_index(match m {
            None => 4,
            Some(v) => index_of(&[5, 10, 30, 60], v),
        });
    }
    if let Some(m) = s.shutdown {
        a.set_shutdown_index(match m {
            None => 0,
            Some(v) => index_of(&[15, 30, 60, 90], v) + 1,
        });
    }
    if let Some(l) = s.language {
        a.set_language_index(l.ui_index() as i32);
    }
    if !s.keys.is_empty() {
        let slots: Vec<KeySlot> = keys::SLOTS
            .iter()
            .map(|(k, act, label)| KeySlot {
                label: (*label).into(),
                key: *k as i32,
                action: *act as i32,
                function_index: s
                    .key_func(*k, *act)
                    .and_then(keys::func_index)
                    .map_or(0, |i| i as i32),
            })
            .collect();
        let current = a.get_keys();
        if current.row_count() != slots.len() {
            a.set_keys(ModelRc::new(VecModel::from(slots)));
        } else {
            for (i, slot) in slots.into_iter().enumerate() {
                if current.row_data(i) != Some(slot.clone()) {
                    current.set_row_data(i, slot);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
    use slint::platform::{Platform, WindowAdapter};
    use std::rc::Rc;

    struct Headless;

    impl Platform for Headless {
        fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
            Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
        }
    }

    #[test]
    fn late_balance_read_keeps_the_newest_edit_until_reconciled() {
        let ui = window();
        let a = ui.global::<AppState>();
        let state = |balance| {
            Box::new(DeviceState {
                balance: Some(balance),
                ..Default::default()
            })
        };
        apply(&ui, UiEvt::State(state(50)));
        a.set_balance(51);
        let first = next_revision();
        apply(&ui, UiEvt::State(state(50)));
        assert_eq!(a.get_balance(), 51);
        a.set_balance(52);
        let second = next_revision();
        apply(&ui, UiEvt::Settled(first, state(51)));
        assert_eq!(a.get_balance(), 52);

        apply(&ui, UiEvt::Settled(second, state(51)));
        assert_eq!(a.get_balance(), 51);
    }

    fn window() -> MainWindow {
        // set_platform can only be called once per thread
        let _ = slint::platform::set_platform(Box::new(Headless));
        MainWindow::new().unwrap()
    }

    fn settle(ui: &MainWindow, s: DeviceState) {
        let rev = next_revision();
        apply(ui, UiEvt::Settled(rev, Box::new(s)));
    }

    #[test]
    fn connection_and_device_info_are_mapped() {
        use crate::protocol::model::ConnState as C;
        let ui = window();
        let a = ui.global::<AppState>();
        settle(
            &ui,
            DeviceState {
                conn: C::Ready,
                status: "ok".into(),
                name: Some("QCY H3 Pro".into()),
                battery: Some((80, true)),
                firmware: Some(0x1234),
                classic_mac: Some("AA:BB".into()),
                ..Default::default()
            },
        );
        assert_eq!(a.get_conn(), ConnState::Ready);
        assert!(a.get_can_edit());
        assert_eq!(a.get_device_name(), "QCY H3 Pro");
        assert_eq!(a.get_battery_level(), 80);
        assert!(a.get_battery_charging());
        assert_eq!(a.get_firmware(), "RCSP 0x1234");
        assert_eq!(a.get_mac(), "AA:BB");

        settle(&ui, DeviceState::default());
        assert!(!a.get_can_edit());
        assert_eq!(a.get_battery_level(), -1);
        assert_eq!(a.get_device_name(), "—");
    }

    #[test]
    fn anc_eq_and_switches_are_mapped() {
        use crate::protocol::qcy::Anc;
        let ui = window();
        let a = ui.global::<AppState>();
        let mut gains = [0.0; 10];
        gains[3] = 4.5;
        settle(
            &ui,
            DeviceState {
                anc: Anc::from_ui(4, 1),
                eq: Some(eq::preset_setting(eq::preset_by_index(3).unwrap())),
                manual_gains: gains,
                game_mode: Some(true),
                ldac: Some(true),
                sleep_mode: Some(true),
                balance: Some(40),
                ..Default::default()
            },
        );
        assert_eq!((a.get_anc_index(), a.get_anc_level()), (4, 1));
        assert_eq!(a.get_eq_preset_index(), 2);
        assert_eq!(a.get_eq_label(), "Heavy bass");
        assert_eq!(a.get_eq_master(), "-4.00 dB");
        assert_eq!(a.get_eq_bands().row_data(3), Some(4.5));
        assert!(a.get_game_mode() && a.get_ldac() && a.get_sleep_mode());
        assert!(!a.get_dual());
        assert_eq!(a.get_balance(), 40);
    }

    #[test]
    fn spatial_preset_marks_spatial_active() {
        let ui = window();
        let a = ui.global::<AppState>();
        settle(
            &ui,
            DeviceState {
                eq: Some(eq::preset_setting(
                    eq::preset_by_index(eq::SPATIAL_INDEX).unwrap(),
                )),
                ..Default::default()
            },
        );
        assert!(a.get_eq_spatial_active());
    }

    #[test]
    fn custom_eq_selects_the_manual_slot() {
        let ui = window();
        let a = ui.global::<AppState>();
        settle(
            &ui,
            DeviceState {
                eq: Some(eq::manual_setting(&[0.0; 10], 0.0)),
                ..Default::default()
            },
        );
        assert_eq!(a.get_eq_preset_index(), eq::PRESETS.len() as i32);
        assert_eq!(a.get_eq_label(), "Manual/Custom");
    }

    #[test]
    fn settings_dropdowns_are_mapped() {
        use crate::protocol::qcy::Lang;
        let ui = window();
        let a = ui.global::<AppState>();
        settle(
            &ui,
            DeviceState {
                prompt_volume: Some((5, 8)),
                auto_off: Some(Some(30)),
                shutdown: Some(Some(60)),
                language: Some(Lang::Zh),
                ..Default::default()
            },
        );
        assert_eq!(a.get_prompt_volume_index(), 1);
        assert_eq!(a.get_auto_off_index(), 2);
        assert_eq!(a.get_shutdown_index(), 3);
        assert_eq!(a.get_language_index(), 1);

        settle(
            &ui,
            DeviceState {
                auto_off: Some(None),
                shutdown: Some(None),
                ..Default::default()
            },
        );
        assert_eq!(a.get_auto_off_index(), 4);
        assert_eq!(a.get_shutdown_index(), 0);
    }

    #[test]
    fn key_slots_follow_the_device() {
        let ui = window();
        let a = ui.global::<AppState>();
        settle(
            &ui,
            DeviceState {
                keys: vec![(7, 1, 1), (3, 1, 0), (7, 5, 11)],
                ..Default::default()
            },
        );
        let slots = a.get_keys();
        assert_eq!(slots.row_count(), keys::SLOTS.len());
        let by = |k, act| {
            slots
                .iter()
                .find(|s| s.key == k && s.action == act)
                .unwrap()
                .function_index
        };
        assert_eq!(by(7, 1), 1); // Play/Pause
        assert_eq!(by(3, 1), 0); // None
        assert_eq!(by(7, 5), 8); // ANC

        settle(
            &ui,
            DeviceState {
                keys: vec![(7, 1, 3)],
                ..Default::default()
            },
        );
        assert_eq!(by(7, 1), 3); // Next
    }

    #[test]
    fn pending_edit_blocks_control_updates_but_not_status() {
        use crate::protocol::model::ConnState as C;
        let ui = window();
        let a = ui.global::<AppState>();
        settle(&ui, DeviceState::default());
        let _pending = next_revision();
        apply(
            &ui,
            UiEvt::State(Box::new(DeviceState {
                conn: C::Reconnecting,
                ldac: Some(true),
                ..Default::default()
            })),
        );
        assert_eq!(a.get_conn(), ConnState::Reconnecting);
        assert!(!a.get_ldac());
    }

    #[test]
    fn user_actions_reach_registered_callbacks() {
        use crate::Actions;
        use std::cell::Cell;
        let ui = window();
        let got = Rc::new(Cell::new((0, 0)));
        let g = got.clone();
        ui.global::<Actions>().on_set_anc(move |i, l| g.set((i, l)));
        ui.global::<Actions>().invoke_set_anc(2, 1);
        assert_eq!(got.get(), (2, 1));
    }
}
