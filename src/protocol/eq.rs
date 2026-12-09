use super::qcy::{write_req, ID_EQ};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band {
    pub freq: u16,
    pub gain_db: f64,
    pub q: f64,
    pub kind: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EqSetting {
    pub index: u8,
    pub master_db: f64,
    pub bands: Vec<Band>,
}

pub const PRESET_FREQS: [u16; 10] = [30, 45, 120, 220, 900, 1300, 2800, 6000, 7500, 11000];
pub const PRESET_KINDS: [u8; 10] = [0, 2, 2, 2, 2, 2, 2, 2, 2, 2];
pub const PRESET_MASTER_DB: f64 = -4.0;

pub struct Preset {
    pub index: u8,
    pub key: &'static str,
    pub name: &'static str,
    pub gains: [f64; 10],
    pub qs: [f64; 10],
}

pub const PRESETS: [Preset; 7] = [
    Preset {
        index: 1,
        key: "default",
        name: "Default",
        gains: [0., -3., -7., -13., 2., -5., 3., 2., -15., -4.],
        qs: [0.7, 0.7, 1., 0.7, 1.5, 2., 1.8, 2., 3., 2.5],
    },
    Preset {
        index: 2,
        key: "popular",
        name: "Popular",
        gains: [0., -8., -9., -15., 2., -5., 3., 2., -12., -2.],
        qs: [0.5, 0.5, 1., 0.7, 1.5, 2., 1.8, 1., 3., 2.5],
    },
    Preset {
        index: 3,
        key: "bass",
        name: "Heavy bass",
        gains: [0., 3., -5., -10., 2., -7., 0., -2., -15., -6.],
        qs: [0.8, 0.7, 1., 0.7, 1.5, 1.5, 1.8, 0.7, 3., 1.5],
    },
    Preset {
        index: 4,
        key: "rock",
        name: "Rock",
        gains: [0., 2., -5., -12., -3., -7., 5., 2., -10., -2.],
        qs: [0.7, 0.7, 1., 0.7, 0.5, 1.8, 1., 1., 3., 2.5],
    },
    Preset {
        index: 5,
        key: "soft",
        name: "Soft",
        gains: [0., -5., -7., -15., 2., -5., 3., 1., -15., -4.],
        qs: [0.7, 0.5, 1., 0.5, 1.5, 2., 1.8, 2., 2., 2.],
    },
    Preset {
        index: 6,
        key: "classic",
        name: "Classic",
        gains: [0., 1., -3., -8., 2., -5., 3., 2., -15., -4.],
        qs: [0.7, 0.7, 1., 0.7, 1., 2., 1.8, 2., 3., 2.5],
    },
    Preset {
        index: 10,
        key: "spatial",
        name: "Spatial sound (restarts)",
        gains: [0., -3., -7., -13., 2., -5., 3., 2., -15., -4.],
        qs: [0.7, 0.7, 1., 0.7, 1.5, 2., 1.8, 2., 3., 2.5],
    },
];

pub const SPATIAL_INDEX: u8 = 10;
pub const MANUAL_INDEX: u8 = 0xFF;
pub const MANUAL_FREQS: [u16; 10] = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
pub const MANUAL_QS: [f64; 10] = [0.4, 1.2, 1.5, 1.5, 1.2, 0.8, 1.2, 1.2, 1.2, 1.2];
pub const MANUAL_KIND: u8 = 0xFF;
pub const VOLUME_LEVEL: f64 = 4.0;
pub const GAIN_MAX_DB: f64 = 8.0;

pub fn preset_by_index(index: u8) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.index == index)
}

pub fn preset_ui_position(index: u8) -> Option<usize> {
    PRESETS.iter().position(|p| p.index == index)
}

pub fn preset_setting(p: &Preset) -> EqSetting {
    EqSetting {
        index: p.index,
        master_db: PRESET_MASTER_DB,
        bands: (0..10)
            .map(|i| Band {
                freq: PRESET_FREQS[i],
                gain_db: p.gains[i],
                q: p.qs[i],
                kind: PRESET_KINDS[i],
            })
            .collect(),
    }
}

pub fn manual_setting(gains: &[f64; 10], master_db: f64) -> EqSetting {
    EqSetting {
        index: MANUAL_INDEX,
        master_db,
        bands: (0..10)
            .map(|i| Band {
                freq: MANUAL_FREQS[i],
                gain_db: gains[i],
                q: MANUAL_QS[i],
                kind: MANUAL_KIND,
            })
            .collect(),
    }
}

fn s16(v: f64) -> [u8; 2] {
    (v.round() as i64 as i16).to_le_bytes()
}

pub fn encode_tlv(eq: &EqSetting) -> Vec<u8> {
    let mut body = vec![eq.index];
    body.extend_from_slice(&s16(eq.master_db * 100.0));
    for b in &eq.bands {
        let g100 = (b.gain_db * 100.0).round().clamp(-1270.0, 1270.0);
        body.extend_from_slice(&b.freq.to_le_bytes());
        body.extend_from_slice(&s16(g100));
        body.extend_from_slice(&((b.q * 100.0).round() as u16).to_le_bytes());
        body.push(b.kind);
    }
    write_req(ID_EQ, &body)
}

pub fn decode(d: &[u8]) -> Option<EqSetting> {
    if d.len() < 3 {
        return None;
    }
    let master_db = i16::from_le_bytes([d[1], d[2]]) as f64 / 100.0;
    let bands = d[3..]
        .chunks_exact(7)
        .map(|c| Band {
            freq: u16::from_le_bytes([c[0], c[1]]),
            gain_db: i16::from_le_bytes([c[2], c[3]]) as f64 / 100.0,
            q: u16::from_le_bytes([c[4], c[5]]) as f64 / 100.0,
            kind: c[6],
        })
        .collect();
    Some(EqSetting {
        index: d[0],
        master_db,
        bands,
    })
}

pub fn describe_index(index: u8) -> String {
    match index {
        SPATIAL_INDEX => "Spatial sound".into(),
        1..=6 => preset_by_index(index).map_or("?".into(), |p| p.name.into()),
        0xFF | 0x7E | 0x80 => "Manual/Custom".into(),
        129..=239 => "EQ saved in app".into(),
        n => format!("Unknown ({n})"),
    }
}

fn peak_db(f0: f64, q: f64, g: f64, f: f64) -> f64 {
    let fs = 44100.0;
    let w = 2.0 * std::f64::consts::PI * f0 / fs;
    let alpha = w.sin() / (2.0 * q);
    let a = 10f64.powf(g / 40.0);
    let cw = w.cos();
    let (b0, b1, b2) = (1.0 + alpha * a, -2.0 * cw, 1.0 - alpha * a);
    let (a0, a1, a2) = (1.0 + alpha / a, -2.0 * cw, 1.0 - alpha / a);

    let wz = 2.0 * std::f64::consts::PI * f / fs;
    let (c1, s1) = (wz.cos(), -wz.sin());
    let (c2, s2) = ((2.0 * wz).cos(), -(2.0 * wz).sin());
    let num = ((b0 + b1 * c1 + b2 * c2).powi(2) + (b1 * s1 + b2 * s2).powi(2)).sqrt();
    let den = ((a0 + a1 * c1 + a2 * c2).powi(2) + (a1 * s1 + a2 * s2).powi(2)).sqrt();
    20.0 * (num / den).log10()
}

pub fn master_gain(gains: &[f64; 10], base: f64, v: f64) -> f64 {
    let (mut best, mut best_f) = (f64::MIN, 0.0);
    let mut f = 20.0;
    while f <= 20000.0 {
        let s: f64 = (0..10)
            .map(|i| peak_db(MANUAL_FREQS[i] as f64, MANUAL_QS[i], gains[i], f))
            .sum();
        if s > best {
            best = s;
            best_f = f;
        }
        f += 5.0;
    }
    let d = best + 0.5;
    if d > v && best_f < 1500.0 {
        base + (v - d)
    } else if d > v + 4.0 && best_f >= 1500.0 {
        base + (v + 4.0 - d)
    } else {
        base
    }
}
