use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::{sleep, sleep_until, Instant};

use crate::ble::session::{Session, READ_TRIES, REQ_TIMEOUT};
use crate::ble::transport::{BleError, Connector, Progress};
use crate::protocol::adv::{self, AdvInfo};
use crate::protocol::frame::Frame;
use crate::protocol::model::{ConnState, DeviceState};
use crate::protocol::qcy::{self, Anc, Lang, QcyValue};
use crate::protocol::target_info::{self, PID, VID};
use crate::protocol::{eq, keys, op};

pub type Emit = Arc<dyn Fn(UiEvt) + Send + Sync>;

#[derive(Debug)]
pub enum UiCmd {
    Refresh,
    Republish,
    Shutdown,
    SetAnc(Anc),
    TrayAnc(Anc),

    SetEqPreset(usize),
    SetEqBand(usize, f64),
    SetGameMode(bool),
    SetLdac(bool),
    SetDual(bool),
    SetBalance(u8),
    SetBleName(String),
    SetKey { key: u8, action: u8, func: u8 },
    SetPromptVolume(u8),
    SetAutoOff(Option<u16>),
    SetShutdownTimer(Option<u16>),
    SetLanguage(Lang),
    SetSleepMode(bool),
}

#[derive(Debug)]
pub enum UiEvt {
    State(Box<DeviceState>),
    Settled(u64, Box<DeviceState>),
}

const SCAN_TIMEOUT: Duration = Duration::from_secs(15);
const RESTART_WAIT: Duration = Duration::from_secs(8);
const RESTART_SCAN_TIMEOUT: Duration = Duration::from_secs(30);
const STALE_AFTER: Duration = Duration::from_secs(30);
const DEBOUNCE: Duration = Duration::from_millis(250);

type CmdResult = Result<(), BleError>;

enum Work {
    Cmd(UiCmd),
    FlushEq,
    FlushBalance(u8),
}

struct Controller<C: Connector> {
    connector: C,
    session: Option<Session<C::T>>,
    state: DeviceState,
    emit: Emit,
    revision: u64,
    last_sync: Option<Instant>,
    pending_eq: Option<(Instant, [f64; 10])>,
    pending_balance: Option<(Instant, u8)>,
    restart_requested: bool,
}

fn apply_progress(state: &mut DeviceState, emit: &Emit, p: Progress) {
    match p {
        Progress::Scanning => {
            state.conn = ConnState::Scanning;
            state.status = "Searching for the headset…".into();
        }
        Progress::Advert(a) => {
            state.battery = a.battery.or(state.battery);
            if a.classic_mac.is_some() {
                state.classic_mac = a.classic_mac;
            }
            state.status = match state.battery {
                Some((p, _)) => format!("Headset seen in advertisement (battery {p}%)"),
                None => "Headset seen in advertisement".into(),
            };
        }
        Progress::Connecting => {
            state.conn = ConnState::Connecting;
            state.status = "Connecting…".into();
        }
    }
    emit(UiEvt::State(Box::new(state.clone())));
}

impl<C: Connector> Controller<C> {
    fn publish(&self) {
        (self.emit)(UiEvt::State(Box::new(self.state.clone())));
    }

    fn log(&self, s: impl AsRef<str>) {
        tracing::debug!("{}", s.as_ref());
    }

    fn set_conn(&mut self, c: ConnState, status: impl Into<String>) {
        self.state.conn = c;
        self.state.status = status.into();
        self.publish();
    }

    fn sess(&mut self) -> Result<&mut Session<C::T>, BleError> {
        self.session.as_mut().ok_or(BleError::Disconnected)
    }

    async fn open_session(&mut self, scan_timeout: Duration) -> CmdResult {
        self.set_conn(ConnState::Scanning, "Searching for the headset…");
        let transport = {
            let (state, emit) = (&mut self.state, &self.emit);
            let mut progress = |p: Progress| apply_progress(state, emit, p);
            self.connector.connect(scan_timeout, &mut progress).await?
        };
        let mut s = Session::new(transport);
        self.set_conn(ConnState::Init, "Initializing (GetTargetInfo)…");

        let f = match s
            .request_retry(
                op::GET_TARGET_INFO,
                &target_info::get_target_info(),
                READ_TRIES,
            )
            .await
        {
            Ok(f) => f,
            Err(e) => {
                s.disconnect().await;
                return Err(e);
            }
        };
        let t = target_info::parse_target_info(f.body());
        self.state.firmware = t.firmware;
        if let Some(m) = t.mac_string() {
            self.state.classic_mac = Some(m);
        }
        if let (Some(v), Some(p)) = (t.vid, t.pid) {
            self.state.vid_pid = Some((v, p));
        }
        self.state.supported = t.is_supported();
        match t.is_supported() {
            Some(false) => {
                s.disconnect().await;
                let (v, p) = self.state.vid_pid.unwrap_or_default();
                return Err(BleError::Other(format!(
                    "unsupported model (VID/PID {v:04X}/{p:04X}; expected {VID:04X}/{PID:04X})"
                )));
            }
            None => self.log("warning: the headset did not report VID/PID; continuing anyway"),
            Some(true) => self.log(format!("model confirmed: VID/PID {VID:04X}/{PID:04X}")),
        }
        self.session = Some(s);
        Ok(())
    }

    async fn ensure(&mut self, force_sync: bool) -> CmdResult {
        if self.session.as_ref().is_some_and(|s| !s.is_connected()) {
            self.log("old session was already disconnected: reconnecting");
            self.session = None;
        }
        if self.session.is_none() {
            self.open_session(SCAN_TIMEOUT).await?;
            let stale = self.last_sync.is_none_or(|t| t.elapsed() > STALE_AFTER);
            if force_sync || stale {
                self.sync().await?;
            } else {
                self.set_conn(
                    ConnState::Ready,
                    "Connected (recent state, no full re-read)",
                );
            }
        } else if force_sync {
            self.sync().await?;
        }
        Ok(())
    }

    async fn reconnect_after_restart(&mut self) -> CmdResult {
        if let Some(mut s) = self.session.take() {
            s.disconnect().await;
        }
        self.set_conn(
            ConnState::Reconnecting,
            "The headset is restarting (~10–20 s)… reconnecting",
        );
        sleep(RESTART_WAIT).await;
        self.open_session(RESTART_SCAN_TIMEOUT).await?;
        self.sync().await
    }

    async fn recover(&mut self) {
        self.session = None;
        self.log("unexpected disconnect: trying to reconnect (1×)");
        self.set_conn(ConnState::Reconnecting, "Connection lost: reconnecting…");
        let r = async {
            self.open_session(SCAN_TIMEOUT).await?;
            self.sync().await
        }
        .await;
        if let Err(e) = r {
            self.session = None;
            tracing::error!("reconnection failed: {e}");
            self.set_conn(ConnState::Error, format!("Disconnected: {e}"));
        }
    }

    async fn read_adv(&mut self) -> CmdResult {
        let r = self
            .sess()?
            .request_retry(op::GET_ADV, &adv::get_adv(adv::MASK_ALL), READ_TRIES)
            .await;
        match r {
            Ok(f) => {
                self.apply_adv(adv::parse_adv(f.body()));
                Ok(())
            }
            Err(BleError::Timeout) | Err(BleError::Status(_)) => {
                self.log("GetADVInfo returned no valid response; keeping the previous state");
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    fn apply_adv(&mut self, a: AdvInfo) {
        let s = &mut self.state;
        s.battery = a.battery.or(s.battery);
        if a.name.is_some() {
            s.name = a.name;
        }
        if !a.keys.is_empty() {
            s.keys = a.keys;
        }
        s.game_mode = a.game_mode.or(s.game_mode);
        s.sleep_mode = a.sleep_mode.or(s.sleep_mode);
        s.balance = a.balance.or(s.balance);
        self.publish();
    }

    async fn qread(&mut self, id: u8) -> CmdResult {
        let r = self
            .sess()?
            .request_retry(op::QCY_CUSTOM, &qcy::read_req(id), READ_TRIES)
            .await;
        match r {
            Ok(f) => {
                match qcy::parse_tlv(f.body())
                    .filter(|(i, _)| *i == id)
                    .and_then(|(i, d)| qcy::parse_value(i, d))
                {
                    Some(v) => self.apply_value(v),
                    None => self.log(format!("TLV 0x{id:02X}: response not interpreted")),
                }
                Ok(())
            }
            Err(BleError::Timeout) | Err(BleError::Status(_)) => {
                self.log(format!("TLV 0x{id:02X} read returned no valid response"));
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    fn apply_value(&mut self, v: QcyValue) {
        let s = &mut self.state;
        match v {
            QcyValue::Anc(a) => s.anc = Some(a),
            QcyValue::Eq(e) => {
                if matches!(e.index, 0xFF | 0x80 | 0x7E) && e.bands.len() == 10 {
                    for (i, b) in e.bands.iter().enumerate() {
                        s.manual_gains[i] = b.gain_db.clamp(-eq::GAIN_MAX_DB, eq::GAIN_MAX_DB);
                    }
                }
                s.eq = Some(e);
            }
            QcyValue::Ldac(b) => s.ldac = Some(b),
            QcyValue::Dual(b) => s.dual = Some(b),
            QcyValue::Spatial(b) => s.spatial = Some(b),
            QcyValue::PromptVolume { cur, max } => s.prompt_volume = Some((cur, max)),
            QcyValue::AutoOff(m) => s.auto_off = Some(m),
            QcyValue::Shutdown { conf, .. } => s.shutdown = Some(conf),
            QcyValue::Language(l) => s.language = Some(l),
        }
        self.publish();
    }

    async fn sync(&mut self) -> CmdResult {
        self.set_conn(ConnState::Syncing, "Syncing…");
        self.read_adv().await?;
        for id in [
            qcy::ID_ANC,
            qcy::ID_EQ,
            qcy::ID_LDAC,
            qcy::ID_DUAL,
            qcy::ID_SPATIAL,
            qcy::ID_PROMPT_VOLUME,
            qcy::ID_AUTO_OFF,
            qcy::ID_SHUTDOWN,
            qcy::ID_LANGUAGE,
        ] {
            self.qread(id).await?;
        }
        self.process_inbox().await?;
        self.last_sync = Some(Instant::now());
        self.set_conn(ConnState::Ready, "Connected");
        Ok(())
    }

    async fn write(&mut self, op: u8, params: &[u8]) -> CmdResult {
        self.sess()?
            .request_retry(op, params, crate::ble::session::WRITE_TRIES)
            .await?;
        self.process_inbox().await
    }

    async fn write_restart(&mut self, op: u8, params: &[u8]) -> CmdResult {
        match self.sess()?.request(op, params, REQ_TIMEOUT).await {
            Ok(f) => {
                if let Some(s) = f.status().filter(|s| *s != 0) {
                    return Err(BleError::Status(s));
                }
            }
            Err(BleError::Timeout) | Err(BleError::Disconnected) => {
                self.log("no response to the command: the headset is probably already restarting");
            }
            Err(e) => return Err(e),
        }
        self.reconnect_after_restart().await
    }

    async fn process_inbox(&mut self) -> CmdResult {
        while let Some(f) = self.session.as_mut().and_then(|s| s.inbox.pop_front()) {
            self.on_frame(f).await?;
        }
        Ok(())
    }

    async fn on_frame(&mut self, f: Frame) -> CmdResult {
        if !f.is_command() {
            self.log(format!(
                "response without a pending request (ignored): {}",
                f.describe()
            ));
            return Ok(());
        }
        let sn = f.sn().unwrap_or(0);
        match f.op {
            op::QCY_CUSTOM => {
                match qcy::parse_tlv(f.body()) {
                    Some((id, d)) => match qcy::parse_value(id, d) {
                        Some(v) => {
                            self.log(format!("headset event: {v:?}"));
                            self.apply_value(v);
                        }
                        None => self.log(format!("headset event: unknown TLV 0x{id:02X}")),
                    },
                    None => self.log("event 0xFF without TLV"),
                }
                if f.wants_response() {
                    self.sess()?.respond(f.op, sn, 0).await?;
                }
            }
            op::ADV_NOTIFY => {
                self.sess()?.respond(f.op, sn, 0).await?;
                match f.body().first().copied().unwrap_or(0) {
                    0 => {
                        self.log("headset requested an ADV re-read (game mode/keys changed)");
                        self.read_adv().await?;
                    }
                    1 => {
                        self.log("headset announced it is restarting");
                        self.restart_requested = true;
                    }
                    n => self.log(format!("C4 type {n}: ignored")),
                }
            }
            op::PLAY_STATE => {
                self.log("playback state (ignored)");
                if f.wants_response() {
                    self.sess()?.respond(f.op, sn, 0).await?;
                }
            }
            other => {
                if f.wants_response() {
                    self.log(format!(
                        "unhandled command 0x{other:02X}: replying with status 0"
                    ));
                    self.sess()?.respond(other, sn, 0).await?;
                }
            }
        }
        Ok(())
    }

    async fn exec(&mut self, w: Work) -> CmdResult {
        match w {
            Work::FlushEq => {
                let Some((_, gains)) = self.pending_eq.take() else {
                    return Ok(());
                };
                self.ensure(false).await?;

                let master = eq::master_gain(&gains, 0.0, eq::VOLUME_LEVEL);
                self.log(format!("manual EQ {gains:?} → master {master:.2} dB"));
                let tlv = eq::encode_tlv(&eq::manual_setting(&gains, master));
                self.write(op::QCY_CUSTOM, &tlv).await?;
                self.qread(qcy::ID_EQ).await
            }
            Work::FlushBalance(v) => {
                self.pending_balance = None;
                self.ensure(false).await?;
                self.write(op::SET_ADV, &adv::set_adv(adv::T_BALANCE, &[v]))
                    .await?;
                self.read_adv().await
            }
            Work::Cmd(c) => self.exec_cmd(c).await,
        }
    }

    async fn set_anc(&mut self, anc: Anc) -> CmdResult {
        self.write(op::QCY_CUSTOM, &qcy::set_anc(anc)).await?;
        let reply = self
            .sess()?
            .request_retry(op::QCY_CUSTOM, &qcy::read_req(qcy::ID_ANC), READ_TRIES)
            .await?;
        let Some(QcyValue::Anc(actual)) =
            qcy::parse_tlv(reply.body()).and_then(|(id, data)| qcy::parse_value(id, data))
        else {
            return Err(BleError::Other(
                "The headset did not confirm the listening mode".into(),
            ));
        };
        self.apply_value(QcyValue::Anc(actual));
        Ok(())
    }

    async fn exec_cmd(&mut self, cmd: UiCmd) -> CmdResult {
        match cmd {
            UiCmd::Refresh => self.ensure(true).await,
            UiCmd::Republish => {
                self.publish();
                Ok(())
            }
            UiCmd::Shutdown => Ok(()),
            UiCmd::SetAnc(a) => {
                self.ensure(false).await?;
                self.set_anc(a).await
            }
            UiCmd::TrayAnc(a) => {
                if !self
                    .session
                    .as_ref()
                    .is_some_and(|session| session.is_connected())
                {
                    self.session = None;
                    self.open_session(SCAN_TIMEOUT).await?;
                }
                self.set_anc(a).await
            }
            UiCmd::SetEqPreset(pos) => {
                let spatial_now = self.state.spatial == Some(true)
                    || self
                        .state
                        .eq
                        .as_ref()
                        .is_some_and(|e| e.index == eq::SPATIAL_INDEX);
                let Some(p) = eq::PRESETS.get(pos) else {
                    let manual_now = !spatial_now
                        && self.pending_eq.is_none()
                        && self
                            .state
                            .eq
                            .as_ref()
                            .is_some_and(|e| eq::preset_ui_position(e.index).is_none());
                    if manual_now {
                        self.publish();
                        return Ok(());
                    }
                    self.ensure(false).await?;
                    self.pending_eq = None;
                    let gains = self.state.manual_gains;
                    let master = eq::master_gain(&gains, 0.0, eq::VOLUME_LEVEL);
                    self.log(format!("manual EQ {gains:?} → master {master:.2} dB"));
                    let tlv = eq::encode_tlv(&eq::manual_setting(&gains, master));
                    return if spatial_now {
                        self.write_restart(op::QCY_CUSTOM, &tlv).await
                    } else {
                        self.write(op::QCY_CUSTOM, &tlv).await?;
                        self.qread(qcy::ID_EQ).await
                    };
                };
                self.ensure(false).await?;
                self.pending_eq = None;
                if p.index == eq::SPATIAL_INDEX && spatial_now {
                    self.publish();
                    return Ok(());
                }
                let tlv = eq::encode_tlv(&eq::preset_setting(p));
                if p.index == eq::SPATIAL_INDEX || spatial_now {
                    self.write_restart(op::QCY_CUSTOM, &tlv).await
                } else {
                    self.write(op::QCY_CUSTOM, &tlv).await?;
                    self.qread(qcy::ID_EQ).await
                }
            }
            UiCmd::SetEqBand(i, v) => {
                if i >= 10 {
                    return Ok(());
                }
                let spatial = self.state.spatial == Some(true)
                    || self
                        .state
                        .eq
                        .as_ref()
                        .is_some_and(|e| e.index == eq::SPATIAL_INDEX);
                if spatial {
                    tracing::warn!(
                        "Spatial sound is active: pick another preset before editing the bands"
                    );
                    self.publish();
                    return Ok(());
                }
                let v = v.clamp(-eq::GAIN_MAX_DB, eq::GAIN_MAX_DB);

                if self.pending_eq.is_none() && (self.state.manual_gains[i] - v).abs() < 1e-6 {
                    return Ok(());
                }
                let mut gains = self
                    .pending_eq
                    .map_or(self.state.manual_gains, |(_, gains)| gains);
                gains[i] = v;
                self.pending_eq = Some((Instant::now() + DEBOUNCE, gains));
                Ok(())
            }
            UiCmd::SetGameMode(on) => {
                self.ensure(false).await?;
                self.write(
                    op::SET_ADV,
                    &adv::set_adv(adv::T_WORK_MODE, &[if on { 2 } else { 1 }]),
                )
                .await?;
                self.read_adv().await
            }
            UiCmd::SetLdac(on) => {
                self.ensure(false).await?;
                self.write_restart(op::QCY_CUSTOM, &qcy::set_ldac(on)).await
            }
            UiCmd::SetDual(on) => {
                self.ensure(false).await?;
                self.write_restart(op::QCY_CUSTOM, &qcy::set_dual(on)).await
            }
            UiCmd::SetBalance(v) => {
                let v = v.min(100);
                let current = self.pending_balance.map(|p| p.1).or(self.state.balance);
                if current != Some(v) {
                    self.pending_balance = Some((Instant::now() + DEBOUNCE, v));
                }
                Ok(())
            }
            UiCmd::SetBleName(name) => {
                let name = name.trim().to_string();
                if name.is_empty() || name.len() > adv::NAME_MAX_BYTES {
                    return Err(BleError::Other(format!(
                        "invalid BLE name: must be 1 to {} UTF-8 bytes (has {})",
                        adv::NAME_MAX_BYTES,
                        name.len()
                    )));
                }
                self.ensure(false).await?;
                self.write(op::SET_ADV, &adv::set_adv(adv::T_NAME, name.as_bytes()))
                    .await?;
                self.read_adv().await
            }
            UiCmd::SetKey { key, action, func } => {
                if !keys::is_known_slot(key, action) || keys::func_index(func).is_none() {
                    return Err(BleError::Other(format!(
                        "invalid key {key}/{action} function {func}"
                    )));
                }
                self.ensure(false).await?;
                self.write(op::SET_ADV, &keys::set_key(key, action, func))
                    .await?;
                self.read_adv().await
            }
            UiCmd::SetPromptVolume(v) => {
                self.ensure(false).await?;
                self.write(op::QCY_CUSTOM, &qcy::set_prompt_volume(v))
                    .await?;
                self.qread(qcy::ID_PROMPT_VOLUME).await
            }
            UiCmd::SetAutoOff(m) => {
                self.ensure(false).await?;
                self.write(op::QCY_CUSTOM, &qcy::set_auto_off(m)).await?;
                self.qread(qcy::ID_AUTO_OFF).await
            }
            UiCmd::SetShutdownTimer(m) => {
                self.ensure(false).await?;
                self.write(op::QCY_CUSTOM, &qcy::set_shutdown(m)).await?;
                self.qread(qcy::ID_SHUTDOWN).await
            }
            UiCmd::SetLanguage(l) => {
                self.ensure(false).await?;
                self.write(op::QCY_CUSTOM, &qcy::set_language(l)).await?;
                self.qread(qcy::ID_LANGUAGE).await
            }
            UiCmd::SetSleepMode(on) => {
                self.ensure(false).await?;
                self.write(
                    op::SET_ADV,
                    &adv::set_adv(adv::T_SLEEP, &[if on { 1 } else { 2 }]),
                )
                .await?;
                self.read_adv().await
            }
        }
    }

    async fn run_work(&mut self, w: Work) {
        self.state.busy = true;
        self.publish();
        let r = self.exec(w).await;
        self.finish(r).await;
        self.state.busy = false;
        self.publish();
    }

    async fn finish(&mut self, r: CmdResult) {
        self.handle_result(r).await;
        let mut guard = 0;
        while self.restart_requested && guard < 2 {
            guard += 1;
            self.restart_requested = false;
            let r = self.reconnect_after_restart().await;
            self.handle_result(r).await;
        }
        self.restart_requested = false;
    }

    async fn handle_result(&mut self, r: CmdResult) {
        match r {
            Ok(()) => {}
            Err(BleError::Disconnected) => self.recover().await,
            Err(e) => {
                tracing::error!("{e}");
                if self.session.is_none() {
                    self.set_conn(ConnState::Error, e.to_string());
                } else {
                    self.publish();
                }
            }
        }
    }

    async fn on_idle_frame(&mut self, fr: Result<Frame, BleError>) {
        let r = match fr {
            Ok(f) => {
                if let Some(s) = self.session.as_mut() {
                    s.inbox.push_back(f);
                }
                self.process_inbox().await
            }
            Err(e) => Err(e),
        };
        self.finish(r).await;
    }
}

async fn at(t: Option<Instant>) {
    match t {
        Some(t) => sleep_until(t).await,
        None => std::future::pending().await,
    }
}

const FOCUS_GRACE: Duration = Duration::from_secs(20);

pub async fn run<C: Connector>(
    connector: C,
    mut rx: UnboundedReceiver<(u64, UiCmd)>,
    mut focus: tokio::sync::watch::Receiver<bool>,
    emit: Emit,
) {
    let mut c = Controller {
        connector,
        session: None,
        state: DeviceState {
            status: "Disconnected".into(),
            manual_gains: [0.0; 10],
            ..Default::default()
        },
        emit,
        revision: 0,
        last_sync: None,
        pending_eq: None,
        pending_balance: None,
        restart_requested: false,
    };
    c.publish();
    let mut in_use = false;
    let mut grace_until: Option<Instant> = None;
    loop {
        let focused = *focus.borrow_and_update();
        if focused {
            grace_until = None;
        } else if in_use && grace_until.is_none() {
            grace_until = Some(Instant::now() + FOCUS_GRACE);
        }

        let expired = c.session.is_none() || grace_until.is_some_and(|t| t <= Instant::now());
        let active = focused || (in_use && !expired);
        if !focused && in_use && expired {
            grace_until = None;
            c.session = None;
            c.connector.release().await;
            c.pending_eq = None;
            c.pending_balance = None;
            c.restart_requested = false;
            c.state.busy = false;
            if c.state.conn != ConnState::Error {
                c.set_conn(ConnState::Released, "Window unfocused · BLE released");
            }
            c.settled();
            in_use = false;
        }
        let quick = if active {
            let refresh_on_focus = !in_use || c.session.is_none();
            in_use = true;
            tokio::select! {
                biased;
                changed = focus.changed() => {
                    if changed.is_err() { break }
                    None
                },
                _ = at(grace_until) => None,
                result = c.while_focused(&mut rx, refresh_on_focus) => match result {
                    Some(quick) => Some(quick),
                    None => break,
                },
            }
        } else {
            tokio::select! {
                change = focus.changed() => {
                    if change.is_err() { break }
                    continue;
                },
                message = rx.recv() => match message {
                    Some((_, UiCmd::Shutdown)) | None => break,
                    Some((revision, UiCmd::TrayAnc(anc))) => Some((revision, anc)),
                    Some((revision, _)) => {
                        c.revision = revision;
                        c.settled();
                        continue;
                    }
                }
            }
        };

        if let Some((revision, anc)) = quick {
            c.revision = revision;
            c.state.busy = true;
            c.publish();
            let result = c.exec_cmd(UiCmd::TrayAnc(anc)).await;
            c.session = None;
            c.connector.release().await;
            c.state.busy = false;
            in_use = active && *focus.borrow();
            match result {
                Ok(()) => {
                    let state = if in_use && c.last_sync.is_some() {
                        ConnState::Standby
                    } else {
                        ConnState::Released
                    };
                    c.set_conn(state, "BLE released after the mode switch");
                }
                Err(e) => c.set_conn(ConnState::Error, e.to_string()),
            }
            c.settled();
        }
    }
    c.connector.release().await;
}

impl<C: Connector> Controller<C> {
    fn settled(&self) {
        if self.pending_eq.is_none() && self.pending_balance.is_none() {
            (self.emit)(UiEvt::Settled(self.revision, Box::new(self.state.clone())));
        }
    }

    async fn while_focused(
        &mut self,
        rx: &mut UnboundedReceiver<(u64, UiCmd)>,
        refresh: bool,
    ) -> Option<(u64, Anc)> {
        let mut retry_connection = refresh || self.session.is_some();
        if refresh {
            self.run_work(Work::Cmd(UiCmd::Refresh)).await;
        }

        loop {
            let debounce_at = [
                self.pending_eq.map(|p| p.0),
                self.pending_balance.map(|p| p.0),
            ]
            .into_iter()
            .flatten()
            .min();
            tokio::select! {
                cmd = rx.recv() => match cmd {
                    None | Some((_, UiCmd::Shutdown)) => return None,
                    Some((revision, UiCmd::TrayAnc(anc))) => return Some((revision, anc)),
                    Some((revision, cmd)) => { retry_connection = true; self.revision = revision; self.run_work(Work::Cmd(cmd)).await; },
                },
                fr = async {
                    match self.session.as_mut() {
                        Some(s) => s.next_frame().await,
                        None => std::future::pending().await,
                    }
                } => self.on_idle_frame(fr).await,
                _ = at(debounce_at) => {
                    let now = Instant::now();
                    if self.pending_eq.is_some_and(|(t, _)| t <= now) {
                        self.run_work(Work::FlushEq).await;
                    } else if let Some((_, v)) = self.pending_balance.filter(|(t, _)| *t <= now) {
                        self.run_work(Work::FlushBalance(v)).await;
                    }
                },
                _ = sleep(Duration::from_secs(5)), if self.session.is_none() && retry_connection => self.run_work(Work::Cmd(UiCmd::Refresh)).await,
            }
            self.settled();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::advert::Advert;
    use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

    struct Scanning {
        events: UnboundedSender<&'static str>,
        found_nothing: bool,
    }

    impl Connector for Scanning {
        type T = crate::ble::btle::BtleTransport;

        async fn connect(
            &mut self,
            _: Duration,
            _: &mut (dyn FnMut(Progress) + Send),
        ) -> Result<Self::T, BleError> {
            self.events.send("scan").unwrap();
            if self.found_nothing {
                return Err(BleError::NotFound);
            }
            std::future::pending().await
        }

        async fn scan(
            &mut self,
            _: Duration,
            _: &mut (dyn FnMut(Progress) + Send),
        ) -> Result<Option<Advert>, BleError> {
            unreachable!()
        }

        async fn release(&mut self) {
            self.events.send("release").unwrap();
        }
    }

    struct ScriptedHeadset {
        writes: UnboundedSender<Vec<u8>>,
        replies: Option<
            futures::stream::Iter<std::vec::IntoIter<crate::ble::transport::TransportEvent>>,
        >,
    }

    impl crate::ble::transport::Transport for ScriptedHeadset {
        async fn write(&mut self, bytes: &[u8]) -> CmdResult {
            self.writes.send(bytes.to_vec()).unwrap();
            Ok(())
        }
        fn events(
            &mut self,
        ) -> std::pin::Pin<
            Box<dyn futures::Stream<Item = crate::ble::transport::TransportEvent> + Send>,
        > {
            Box::pin(self.replies.take().unwrap())
        }
        async fn disconnect(&mut self) -> CmdResult {
            Ok(())
        }
        fn is_connected(&self) -> bool {
            true
        }
    }

    struct OneConnection {
        headset: Option<ScriptedHeadset>,
        released: UnboundedSender<()>,
    }
    impl Connector for OneConnection {
        type T = ScriptedHeadset;
        async fn connect(
            &mut self,
            _: Duration,
            _: &mut (dyn FnMut(Progress) + Send),
        ) -> Result<Self::T, BleError> {
            Ok(self.headset.take().expect("a single connection"))
        }
        async fn scan(
            &mut self,
            _: Duration,
            _: &mut (dyn FnMut(Progress) + Send),
        ) -> Result<Option<Advert>, BleError> {
            unreachable!()
        }
        async fn release(&mut self) {
            self.released.send(()).unwrap();
        }
    }

    #[tokio::test]
    async fn quick_mode_reads_actual_anc_and_releases_without_full_sync() {
        use crate::ble::transport::TransportEvent;
        use crate::protocol::frame::{encode_command, encode_response};

        let requested = Anc::from_ui(3, 2).unwrap();
        let actual = Anc::from_ui(2, 0).unwrap();
        let replies = vec![
            encode_response(op::GET_TARGET_INFO, 1, 0, &[]),
            encode_response(op::QCY_CUSTOM, 2, 0, &[]),
            encode_response(op::QCY_CUSTOM, 3, 0, &qcy::set_anc(actual)),
        ]
        .into_iter()
        .map(TransportEvent::Data)
        .collect::<Vec<_>>();
        let (writes, mut written) = unbounded_channel();
        let (released, mut release) = unbounded_channel();
        let connector = OneConnection {
            headset: Some(ScriptedHeadset {
                writes,
                replies: Some(futures::stream::iter(replies)),
            }),
            released,
        };
        let (cmd, rx) = unbounded_channel();
        let (_focus, focus_rx) = tokio::sync::watch::channel(false);
        let (updates, mut events) = unbounded_channel();
        let task = tokio::spawn(run(
            connector,
            rx,
            focus_rx,
            Arc::new(move |event| {
                updates.send(event).unwrap();
            }),
        ));
        cmd.send((1, UiCmd::TrayAnc(requested))).unwrap();
        tokio::time::timeout(Duration::from_secs(2), async {
            release.recv().await.unwrap();
            assert_eq!(
                written.recv().await.unwrap(),
                encode_command(
                    op::GET_TARGET_INFO,
                    &target_info::get_target_info(),
                    1,
                    true
                )
            );
            assert_eq!(
                written.recv().await.unwrap(),
                encode_command(op::QCY_CUSTOM, &qcy::set_anc(requested), 2, true)
            );
            assert_eq!(
                written.recv().await.unwrap(),
                encode_command(op::QCY_CUSTOM, &qcy::read_req(qcy::ID_ANC), 3, true)
            );
            assert!(written.try_recv().is_err());
            loop {
                if let UiEvt::Settled(1, state) = events.recv().await.unwrap() {
                    assert_eq!(state.anc, Some(actual));
                    assert_eq!(state.conn, ConnState::Released);
                    break;
                }
            }
            cmd.send((2, UiCmd::Shutdown)).unwrap();
            task.await.unwrap();
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn background_menu_attempts_connection_and_releases_after_failure() {
        let (events, mut seen) = unbounded_channel();
        let (commands, rx) = unbounded_channel();
        let (_active, focus) = tokio::sync::watch::channel(false);
        let task = tokio::spawn(run(
            Scanning {
                events,
                found_nothing: true,
            },
            rx,
            focus,
            Arc::new(|_| {}),
        ));
        let anc = Anc::from_ui(2, 0).unwrap();
        commands.send((1, UiCmd::TrayAnc(anc))).unwrap();
        tokio::time::timeout(Duration::from_secs(2), async {
            assert_eq!(seen.recv().await, Some("scan"));
            assert_eq!(seen.recv().await, Some("release"));
            commands.send((2, UiCmd::Shutdown)).unwrap();
            task.await.unwrap();
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn focus_interrupts_scan_and_starts_a_fresh_connection() {
        let (events, mut seen) = unbounded_channel();
        let (commands, rx) = unbounded_channel();
        let (active, focus) = tokio::sync::watch::channel(false);
        let task = tokio::spawn(run(
            Scanning {
                events,
                found_nothing: false,
            },
            rx,
            focus,
            Arc::new(|_| {}),
        ));
        tokio::time::timeout(Duration::from_secs(2), async {
            active.send_replace(true);
            assert_eq!(seen.recv().await, Some("scan"));
            active.send_replace(false);
            assert_eq!(seen.recv().await, Some("release"));
            active.send_replace(true);
            assert_eq!(seen.recv().await, Some("scan"));
            active.send_replace(false);
            commands.send((1, UiCmd::Shutdown)).unwrap();
            task.await.unwrap();
        })
        .await
        .unwrap();
    }

    struct Quiet(Option<UnboundedSender<()>>);
    impl crate::ble::transport::Transport for Quiet {
        async fn write(&mut self, _: &[u8]) -> CmdResult {
            Ok(())
        }
        fn events(
            &mut self,
        ) -> std::pin::Pin<
            Box<dyn futures::Stream<Item = crate::ble::transport::TransportEvent> + Send>,
        > {
            use crate::ble::transport::TransportEvent;
            use futures::StreamExt;
            let hello = crate::protocol::frame::encode_response(op::GET_TARGET_INFO, 1, 0, &[]);
            Box::pin(
                futures::stream::once(async move { TransportEvent::Data(hello) })
                    .chain(futures::stream::pending()),
            )
        }
        async fn disconnect(&mut self) -> CmdResult {
            Ok(())
        }
        fn is_connected(&self) -> bool {
            self.0.is_some()
        }
    }

    struct QuietConnector(UnboundedSender<&'static str>);
    impl Connector for QuietConnector {
        type T = Quiet;
        async fn connect(
            &mut self,
            _: Duration,
            _: &mut (dyn FnMut(Progress) + Send),
        ) -> Result<Self::T, BleError> {
            self.0.send("connect").unwrap();
            Ok(Quiet(Some(unbounded_channel().0)))
        }
        async fn scan(
            &mut self,
            _: Duration,
            _: &mut (dyn FnMut(Progress) + Send),
        ) -> Result<Option<Advert>, BleError> {
            unreachable!()
        }
        async fn release(&mut self) {
            self.0.send("release").unwrap();
        }
    }

    #[tokio::test(start_paused = true)]
    async fn brief_focus_loss_keeps_the_session_and_long_loss_releases() {
        let (events, mut seen) = unbounded_channel();
        let (commands, rx) = unbounded_channel();
        let (active, focus) = tokio::sync::watch::channel(false);
        let task = tokio::spawn(run(QuietConnector(events), rx, focus, Arc::new(|_| {})));
        active.send_replace(true);
        assert_eq!(seen.recv().await, Some("connect"));
        tokio::time::sleep(Duration::from_secs(1)).await;

        active.send_replace(false);
        tokio::time::sleep(FOCUS_GRACE / 2).await;
        active.send_replace(true);
        tokio::time::sleep(FOCUS_GRACE).await;
        assert!(seen.try_recv().is_err(), "session should have been kept");

        active.send_replace(false);
        let t0 = Instant::now();
        assert_eq!(seen.recv().await, Some("release"));
        assert!(t0.elapsed() >= FOCUS_GRACE);
        commands.send((1, UiCmd::Shutdown)).unwrap();
        task.await.unwrap();
    }
}
