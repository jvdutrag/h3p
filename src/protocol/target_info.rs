use super::frame::parse_ltv;

pub const VID: u16 = 0x1C52;
pub const PID: u16 = 0x4177;

pub fn get_target_info() -> Vec<u8> {
    vec![0xFF, 0xFF, 0xFF, 0xFF, 0x00]
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TargetInfo {
    pub rcsp_version: Option<u8>,
    pub edr_mac: Option<[u8; 6]>,
    pub edr_connected: Option<bool>,
    pub firmware: Option<u16>,
    pub vid: Option<u16>,
    pub pid: Option<u16>,
    pub project: Option<String>,
    pub flags: Option<Vec<u8>>,
}

impl TargetInfo {
    pub fn is_supported(&self) -> Option<bool> {
        Some(self.vid? == VID && self.pid? == PID)
    }
    pub fn mac_string(&self) -> Option<String> {
        self.edr_mac.map(fmt_mac)
    }
}

pub fn fmt_mac(m: [u8; 6]) -> String {
    m.iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

pub fn parse_target_info(data: &[u8]) -> TargetInfo {
    let mut t = TargetInfo::default();
    for (kind, d) in parse_ltv(data) {
        match kind {
            0x00 if !d.is_empty() => t.rcsp_version = Some(d[0]),
            0x02 if d.len() >= 6 => {
                t.edr_mac = Some(d[..6].try_into().unwrap());
                t.edr_connected = d.get(7).map(|s| *s == 1);
            }
            0x05 if d.len() >= 2 => t.firmware = Some(u16::from_be_bytes([d[0], d[1]])),
            0x0A if d.len() >= 4 => {
                t.vid = Some(u16::from_be_bytes([d[0], d[1]]));
                t.pid = Some(u16::from_be_bytes([d[2], d[3]]));
            }
            0x0C => t.project = Some(String::from_utf8_lossy(d).into_owned()),
            0x13 => t.flags = Some(d.to_vec()),
            _ => {}
        }
    }
    t
}
