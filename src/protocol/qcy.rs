pub const ID_ANC: u8 = 0x17;
pub const ID_EQ: u8 = 0x22;
pub const ID_LDAC: u8 = 0x23;
pub const ID_DUAL: u8 = 0x24;
pub const ID_SPATIAL: u8 = 0x2D;
pub const ID_PROMPT_VOLUME: u8 = 0x1D;
pub const ID_AUTO_OFF: u8 = 0x1F;
pub const ID_SHUTDOWN: u8 = 0x14;
pub const ID_LANGUAGE: u8 = 0x19;

pub fn read_req(id: u8) -> Vec<u8> {
    vec![0xFE, 0x01, id]
}

pub fn write_req(id: u8, data: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(2 + data.len());
    v.push(id);
    v.push(data.len() as u8);
    v.extend_from_slice(data);
    v
}

pub fn parse_tlv(d: &[u8]) -> Option<(u8, &[u8])> {
    let id = *d.first()?;
    let len = *d.get(1)? as usize;
    Some((id, d.get(2..2 + len)?))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Anc {
    pub mode: u8,
    pub scene: u8,
    pub level: u8,
}

impl Anc {
    pub fn from_ui(index: usize, level: u8) -> Option<Anc> {
        let n = level.min(2);
        Some(match index {
            0 => Anc {
                mode: 2,
                scene: 0,
                level: 0,
            },
            1 => Anc {
                mode: 3,
                scene: 1,
                level: 4,
            },
            2 => Anc {
                mode: 1,
                scene: 5,
                level: 0,
            },
            3 => Anc {
                mode: 1,
                scene: 1,
                level: n,
            },
            4 => Anc {
                mode: 1,
                scene: 2,
                level: n,
            },
            5 => Anc {
                mode: 1,
                scene: 3,
                level: n,
            },
            6 => Anc {
                mode: 1,
                scene: 4,
                level: 0,
            },
            _ => return None,
        })
    }

    pub fn to_ui(self) -> Option<(usize, u8)> {
        let idx = match (self.mode, self.scene) {
            (2, 0) => 0,
            (3, 1) => 1,
            (1, 5) => 2,
            (1, 1) => 3,
            (1, 2) => 4,
            (1, 3) => 5,
            (1, 4) => 6,
            _ => return None,
        };
        Some((idx, self.level))
    }

    pub fn tlv_data(self) -> [u8; 3] {
        [self.mode, self.scene, self.level]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Zh,
}

impl Lang {
    pub fn wire(self) -> [u8; 4] {
        match self {
            Lang::En => *b"JL00",
            Lang::Zh => *b"JL01",
        }
    }
    pub fn from_wire(d: &[u8]) -> Option<Lang> {
        match d {
            b"JL00" => Some(Lang::En),
            b"JL01" => Some(Lang::Zh),
            _ => None,
        }
    }
    pub fn from_ui(i: usize) -> Lang {
        if i == 1 {
            Lang::Zh
        } else {
            Lang::En
        }
    }
    pub fn ui_index(self) -> usize {
        match self {
            Lang::En => 0,
            Lang::Zh => 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum QcyValue {
    Anc(Anc),
    Eq(super::eq::EqSetting),
    Ldac(bool),
    Dual(bool),
    Spatial(bool),
    PromptVolume {
        cur: u8,
        max: u8,
    },

    AutoOff(Option<u16>),

    Shutdown {
        conf: Option<u16>,
        remaining: Option<u16>,
    },
    Language(Lang),
}

fn opt_min(v: u16) -> Option<u16> {
    (v != 0xFFFF).then_some(v)
}

pub fn parse_value(id: u8, d: &[u8]) -> Option<QcyValue> {
    let u16le =
        |i: usize| -> Option<u16> { Some(u16::from_le_bytes([*d.get(i)?, *d.get(i + 1)?])) };
    Some(match id {
        ID_ANC if d.len() >= 3 => QcyValue::Anc(Anc {
            mode: d[0],
            scene: d[1],
            level: d[2],
        }),
        ID_EQ => QcyValue::Eq(super::eq::decode(d)?),
        ID_LDAC => QcyValue::Ldac(*d.first()? != 0),
        ID_DUAL => QcyValue::Dual(*d.first()? != 0),
        ID_SPATIAL => QcyValue::Spatial(*d.first()? != 0),
        ID_PROMPT_VOLUME => QcyValue::PromptVolume {
            cur: *d.first()?,
            max: d.get(1).copied().unwrap_or(0),
        },
        ID_AUTO_OFF => QcyValue::AutoOff(opt_min(u16le(0)?)),
        ID_SHUTDOWN => QcyValue::Shutdown {
            conf: opt_min(u16le(0)?),
            remaining: u16le(2).and_then(opt_min),
        },
        ID_LANGUAGE => QcyValue::Language(Lang::from_wire(d)?),
        _ => return None,
    })
}

pub fn set_anc(a: Anc) -> Vec<u8> {
    write_req(ID_ANC, &a.tlv_data())
}
pub fn set_ldac(on: bool) -> Vec<u8> {
    write_req(ID_LDAC, &[on as u8])
}
pub fn set_dual(on: bool) -> Vec<u8> {
    write_req(ID_DUAL, &[on as u8])
}

pub fn set_prompt_volume(v: u8) -> Vec<u8> {
    write_req(ID_PROMPT_VOLUME, &[v, 0])
}

pub fn set_auto_off(min: Option<u16>) -> Vec<u8> {
    write_req(ID_AUTO_OFF, &min.unwrap_or(0xFFFF).to_le_bytes())
}

pub fn set_shutdown(min: Option<u16>) -> Vec<u8> {
    let m = min.unwrap_or(0xFFFF).to_le_bytes();
    write_req(ID_SHUTDOWN, &[m[0], m[1], 0, 0])
}
pub fn set_language(l: Lang) -> Vec<u8> {
    write_req(ID_LANGUAGE, &l.wire())
}
