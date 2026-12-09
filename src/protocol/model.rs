use super::eq::EqSetting;
use super::qcy::{Anc, Lang};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConnState {
    #[default]
    Idle,
    Scanning,
    Connecting,
    Init,
    Syncing,
    Ready,
    Reconnecting,
    Released,
    Standby,
    Error,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DeviceState {
    pub conn: ConnState,
    pub status: String,
    pub busy: bool,

    pub name: Option<String>,

    pub battery: Option<(u8, bool)>,
    pub firmware: Option<u16>,
    pub classic_mac: Option<String>,
    pub vid_pid: Option<(u16, u16)>,
    pub supported: Option<bool>,

    pub anc: Option<Anc>,
    pub eq: Option<EqSetting>,

    pub manual_gains: [f64; 10],
    pub game_mode: Option<bool>,
    pub ldac: Option<bool>,
    pub dual: Option<bool>,
    pub spatial: Option<bool>,
    pub sleep_mode: Option<bool>,
    pub balance: Option<u8>,

    pub keys: Vec<(u8, u8, u8)>,
    pub prompt_volume: Option<(u8, u8)>,

    pub auto_off: Option<Option<u16>>,
    pub shutdown: Option<Option<u16>>,
    pub language: Option<Lang>,
}

impl DeviceState {
    pub fn key_func(&self, key: u8, action: u8) -> Option<u8> {
        self.keys
            .iter()
            .find(|k| k.0 == key && k.1 == action)
            .map(|k| k.2)
    }
}
