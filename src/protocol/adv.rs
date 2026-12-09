use super::frame::parse_ltv;

pub const T_BATTERY: u8 = 0;
pub const T_NAME: u8 = 1;
pub const T_KEYS: u8 = 2;
pub const T_MIC: u8 = 4;
pub const T_WORK_MODE: u8 = 5;
pub const T_IDS: u8 = 6;
pub const T_SLEEP: u8 = 10;
pub const T_BALANCE: u8 = 12;

pub const NAME_MAX_BYTES: usize = 20;

pub const MASK_ALL: u32 = 0xFFFF_FFFF;

pub fn get_adv(mask: u32) -> Vec<u8> {
    mask.to_be_bytes().to_vec()
}

pub fn set_adv(kind: u8, data: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(2 + data.len());
    v.push(1 + data.len() as u8);
    v.push(kind);
    v.extend_from_slice(data);
    v
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AdvInfo {
    pub battery: Option<(u8, bool)>,
    pub name: Option<String>,

    pub keys: Vec<(u8, u8, u8)>,
    pub mic: Option<u8>,
    pub game_mode: Option<bool>,

    pub ids: Option<[u16; 3]>,
    pub sleep_mode: Option<bool>,
    pub balance: Option<u8>,
}

pub fn parse_adv(data: &[u8]) -> AdvInfo {
    let mut a = AdvInfo::default();
    for (kind, d) in parse_ltv(data) {
        match kind {
            T_BATTERY if !d.is_empty() => a.battery = Some((d[0] & 0x7F, d[0] & 0x80 != 0)),
            T_NAME => a.name = Some(String::from_utf8_lossy(d).into_owned()),
            T_KEYS => {
                for t in d.chunks_exact(3) {
                    a.keys.push((t[0], t[1], super::keys::from_wire(t[2])));
                }
            }
            T_MIC if !d.is_empty() => a.mic = Some(d[0]),
            T_WORK_MODE if !d.is_empty() => a.game_mode = Some(d[0] == 2),
            T_IDS if d.len() >= 6 => {
                a.ids = Some([
                    u16::from_be_bytes([d[0], d[1]]),
                    u16::from_be_bytes([d[2], d[3]]),
                    u16::from_be_bytes([d[4], d[5]]),
                ])
            }
            T_SLEEP if !d.is_empty() => a.sleep_mode = Some(d[0] == 1),
            T_BALANCE if !d.is_empty() => a.balance = Some(d[0]),
            _ => {}
        }
    }
    a
}
