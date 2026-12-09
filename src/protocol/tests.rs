use super::adv::*;
use super::decoder::Decoder;
use super::eq::*;
use super::frame::*;
use super::qcy::*;
use super::{advert, keys, target_info};

// ---------- frame ----------

#[test]
fn encode_command_vector() {
    let f = encode_command(0x03, &[0xFF, 0xFF, 0xFF, 0xFF, 0x00], 1, true);
    assert_eq!(
        f,
        [0xFE, 0xDC, 0xBA, 0xC0, 0x03, 0x00, 0x06, 0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xEF]
    );
}

#[test]
fn encode_command_without_response_flag() {
    let f = encode_command(0xC0, &[], 7, false);
    assert_eq!(f, [0xFE, 0xDC, 0xBA, 0x80, 0xC0, 0x00, 0x01, 0x07, 0xEF]);
}

#[test]
fn response_accessors() {
    let raw = encode_response(0x03, 5, 0, &[0xAA, 0xBB]);
    let frames = Decoder::new().push(&raw);
    assert_eq!(frames.len(), 1);
    let f = &frames[0];
    assert!(!f.is_command());
    assert_eq!(f.status(), Some(0));
    assert_eq!(f.sn(), Some(5));
    assert_eq!(f.body(), &[0xAA, 0xBB]);
    assert_eq!(f.describe(), "RSP op=0x03 status=0 sn=5 data=AABB");
}

#[test]
fn command_accessors() {
    let raw = encode_command(0x09, &[1, 2], 9, true);
    let f = Decoder::new().push(&raw).remove(0);
    assert!(f.is_command() && f.wants_response());
    assert_eq!(f.sn(), Some(9));
    assert_eq!(f.status(), None);
    assert_eq!(f.body(), &[1, 2]);
    assert_eq!(f.describe(), "CMD op=0x09 sn=9 params=0102");
}

#[test]
fn empty_payload_accessors_do_not_panic() {
    let f = Frame {
        flags: 0,
        op: 1,
        payload: vec![],
    };
    assert_eq!(f.sn(), None);
    assert_eq!(f.status(), None);
    assert!(f.body().is_empty());
}

#[test]
fn ltv_parsing() {
    let d = [2, 0x01, 0xAA, 3, 0x02, 1, 2, 0, 9, 9];
    let v = parse_ltv(&d);
    assert_eq!(v, vec![(0x01, &[0xAA][..]), (0x02, &[1, 2][..])]);
}

#[test]
fn ltv_truncated_stops() {
    assert!(parse_ltv(&[5, 1, 2]).is_empty());
    assert!(parse_ltv(&[1]).is_empty());
}

// ---------- decoder ----------

#[test]
fn decoder_roundtrip_command() {
    let raw = encode_command(0xFF, &[1, 2, 3], 4, true);
    let frames = Decoder::new().push(&raw);
    assert_eq!(
        frames,
        vec![Frame {
            flags: 0xC0,
            op: 0xFF,
            payload: vec![4, 1, 2, 3]
        }]
    );
}

#[test]
fn decoder_byte_by_byte() {
    let raw = encode_response(0x03, 1, 0, &[9; 20]);
    let mut d = Decoder::new();
    let mut out = Vec::new();
    for b in &raw {
        out.extend(d.push(&[*b]));
    }
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].body(), &[9; 20]);
}

#[test]
fn decoder_two_frames_in_one_chunk() {
    let mut raw = encode_response(1, 1, 0, &[1]);
    raw.extend(encode_response(2, 2, 0, &[2]));
    let frames = Decoder::new().push(&raw);
    assert_eq!(frames.iter().map(|f| f.op).collect::<Vec<_>>(), [1, 2]);
}

#[test]
fn decoder_skips_garbage_prefix() {
    let mut raw = vec![0x00, 0xFE, 0x01, 0xDC, 0x55];
    raw.extend(encode_response(7, 1, 0, &[]));
    let frames = Decoder::new().push(&raw);
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].op, 7);
}

#[test]
fn decoder_header_split_across_pushes() {
    let raw = encode_response(7, 1, 0, &[]);
    let mut d = Decoder::new();
    assert!(d.push(&[0x01, 0x02, raw[0], raw[1]]).is_empty());
    let frames = d.push(&raw[2..]);
    assert_eq!(frames.len(), 1);
}

#[test]
fn decoder_resyncs_after_bad_trailer() {
    let mut bad = encode_response(1, 1, 0, &[1, 2]);
    let last = bad.len() - 1;
    bad[last] = 0x00;
    let mut raw = bad;
    raw.extend(encode_response(2, 1, 0, &[3]));
    let frames = Decoder::new().push(&raw);
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].op, 2);
}

#[test]
fn decoder_rejects_oversized_length() {
    let mut raw = vec![0xFE, 0xDC, 0xBA, 0x00, 0x01, 0xFF, 0xFF];
    raw.extend(encode_response(2, 1, 0, &[]));
    let frames = Decoder::new().push(&raw);
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].op, 2);
}

// ---------- qcy ----------

#[test]
fn read_write_requests() {
    assert_eq!(read_req(ID_EQ), [0xFE, 0x01, 0x22]);
    assert_eq!(write_req(ID_LDAC, &[1]), [0x23, 1, 1]);
}

#[test]
fn parse_tlv_bounds() {
    assert_eq!(parse_tlv(&[0x17, 2, 9, 8, 7]), Some((0x17, &[9, 8][..])));
    assert_eq!(parse_tlv(&[0x17, 3, 9]), None);
    assert_eq!(parse_tlv(&[0x17]), None);
    assert_eq!(parse_tlv(&[]), None);
}

#[test]
fn anc_ui_roundtrip() {
    for i in 0..7 {
        let a = Anc::from_ui(i, 1).unwrap();
        assert_eq!(a.to_ui().unwrap().0, i);
    }
    assert_eq!(Anc::from_ui(7, 0), None);
}

#[test]
fn anc_level_is_clamped() {
    assert_eq!(Anc::from_ui(3, 200).unwrap().level, 2);
    assert_eq!(Anc::from_ui(0, 2).unwrap().level, 0);
}

#[test]
fn anc_unknown_combo() {
    assert_eq!(
        Anc {
            mode: 9,
            scene: 9,
            level: 0
        }
        .to_ui(),
        None
    );
}

#[test]
fn anc_write_vector() {
    let a = Anc::from_ui(1, 0).unwrap();
    assert_eq!(set_anc(a), [0x17, 3, 3, 1, 4]);
}

#[test]
fn lang_wire() {
    assert_eq!(Lang::En.wire(), *b"JL00");
    assert_eq!(Lang::from_wire(b"JL01"), Some(Lang::Zh));
    assert_eq!(Lang::from_wire(b"xxxx"), None);
    assert_eq!(Lang::from_ui(1), Lang::Zh);
    assert_eq!(Lang::from_ui(5), Lang::En);
    assert_eq!(Lang::Zh.ui_index(), 1);
}

#[test]
fn parse_value_variants() {
    assert_eq!(
        parse_value(ID_ANC, &[1, 2, 1]),
        Some(QcyValue::Anc(Anc {
            mode: 1,
            scene: 2,
            level: 1
        }))
    );
    assert_eq!(parse_value(ID_ANC, &[1, 2]), None);
    assert_eq!(parse_value(ID_LDAC, &[1]), Some(QcyValue::Ldac(true)));
    assert_eq!(parse_value(ID_DUAL, &[0]), Some(QcyValue::Dual(false)));
    assert_eq!(parse_value(ID_SPATIAL, &[]), None);
    assert_eq!(
        parse_value(ID_PROMPT_VOLUME, &[3]),
        Some(QcyValue::PromptVolume { cur: 3, max: 0 })
    );
    assert_eq!(
        parse_value(ID_AUTO_OFF, &[0xFF, 0xFF]),
        Some(QcyValue::AutoOff(None))
    );
    assert_eq!(
        parse_value(ID_AUTO_OFF, &[30, 0]),
        Some(QcyValue::AutoOff(Some(30)))
    );
    assert_eq!(
        parse_value(ID_SHUTDOWN, &[10, 0]),
        Some(QcyValue::Shutdown {
            conf: Some(10),
            remaining: None
        })
    );
    assert_eq!(
        parse_value(ID_SHUTDOWN, &[10, 0, 0xFF, 0xFF]),
        Some(QcyValue::Shutdown {
            conf: Some(10),
            remaining: None
        })
    );
    assert_eq!(
        parse_value(ID_LANGUAGE, b"JL00"),
        Some(QcyValue::Language(Lang::En))
    );
    assert_eq!(parse_value(0x99, &[1]), None);
}

#[test]
fn setter_vectors() {
    assert_eq!(set_ldac(true), [0x23, 1, 1]);
    assert_eq!(set_dual(false), [0x24, 1, 0]);
    assert_eq!(set_prompt_volume(5), [0x1D, 2, 5, 0]);
    assert_eq!(set_auto_off(None), [0x1F, 2, 0xFF, 0xFF]);
    assert_eq!(set_auto_off(Some(0x0102)), [0x1F, 2, 0x02, 0x01]);
    assert_eq!(set_shutdown(Some(60)), [0x14, 4, 60, 0, 0, 0]);
    assert_eq!(set_language(Lang::Zh), [0x19, 4, b'J', b'L', b'0', b'1']);
}

// ---------- eq ----------

#[test]
fn preset_table_is_consistent() {
    let mut idx: Vec<u8> = PRESETS.iter().map(|p| p.index).collect();
    idx.sort();
    idx.dedup();
    assert_eq!(idx.len(), PRESETS.len());
    for p in &PRESETS {
        assert!(p.gains.iter().all(|g| g.abs() <= GAIN_MAX_DB * 2.0));
        assert!(p.qs.iter().all(|q| *q > 0.0));
        assert_eq!(preset_by_index(p.index).unwrap().key, p.key);
    }
    assert_eq!(preset_by_index(99).map(|p| p.index), None);
    assert_eq!(preset_ui_position(10), Some(6));
}

#[test]
fn preset_encode_decode_roundtrip() {
    for p in &PRESETS {
        let s = preset_setting(p);
        let tlv = encode_tlv(&s);
        assert_eq!(tlv[0], ID_EQ);
        assert_eq!(tlv[1] as usize, 1 + 2 + 7 * 10);
        let (id, body) = parse_tlv(&tlv).unwrap();
        assert_eq!(id, ID_EQ);
        let back = decode(body).unwrap();
        // the headphones limit the gain to ±12.7 dB; the encoding saturates at that value
        let mut expected = s.clone();
        for b in &mut expected.bands {
            b.gain_db = b.gain_db.clamp(-12.7, 12.7);
        }
        assert_eq!(back, expected, "preset {}", p.key);
    }
}

#[test]
fn manual_encode_decode_roundtrip() {
    let gains = [1.5, -2.0, 0.0, 3.25, -8.0, 8.0, 0.5, -0.5, 2.0, -1.0];
    let s = manual_setting(&gains, -3.5);
    let tlv = encode_tlv(&s);
    let (_, body) = parse_tlv(&tlv).unwrap();
    let back = decode(body).unwrap();
    assert_eq!(back.index, MANUAL_INDEX);
    assert_eq!(back.master_db, -3.5);
    assert_eq!(back.bands.len(), 10);
    for (b, g) in back.bands.iter().zip(gains) {
        assert!((b.gain_db - g).abs() < 0.006);
        assert_eq!(b.kind, MANUAL_KIND);
    }
}

#[test]
fn encode_clamps_gain() {
    let mut s = manual_setting(&[0.0; 10], 0.0);
    s.bands[0].gain_db = 50.0;
    s.bands[1].gain_db = -50.0;
    let (_, body) = parse_tlv(&encode_tlv(&s))
        .map(|(i, b)| (i, b.to_vec()))
        .unwrap();
    let back = decode(&body).unwrap();
    assert_eq!(back.bands[0].gain_db, 12.7);
    assert_eq!(back.bands[1].gain_db, -12.7);
}

#[test]
fn encode_first_band_bytes() {
    let s = manual_setting(&[1.0; 10], -4.0);
    let tlv = encode_tlv(&s);
    // id, len, index, master(-400 LE), freq 32, gain 100, q 40, kind
    assert_eq!(
        &tlv[..12],
        &[0x22, 73, 0xFF, 0x70, 0xFE, 32, 0, 100, 0, 40, 0, 0xFF]
    );
}

#[test]
fn decode_short_input() {
    assert_eq!(decode(&[1, 2]), None);
    let s = decode(&[1, 0, 0]).unwrap();
    assert!(s.bands.is_empty());
    // trailing partial band is ignored
    assert_eq!(decode(&[1, 0, 0, 1, 2, 3]).unwrap().bands.len(), 0);
}

#[test]
fn describe_index_names() {
    assert_eq!(describe_index(SPATIAL_INDEX), "Spatial sound");
    assert_eq!(describe_index(1), "Default");
    assert_eq!(describe_index(0xFF), "Manual/Custom");
    assert_eq!(describe_index(150), "EQ saved in app");
    assert_eq!(describe_index(50), "Unknown (50)");
}

#[test]
fn master_gain_flat_keeps_base() {
    assert_eq!(master_gain(&[0.0; 10], -4.0, VOLUME_LEVEL), -4.0);
}

#[test]
fn master_gain_reduces_on_boost() {
    let g = master_gain(&[8.0; 10], -4.0, VOLUME_LEVEL);
    assert!(g < -4.0, "got {g}");
}

// ---------- adv ----------

#[test]
fn adv_request_encoding() {
    assert_eq!(get_adv(MASK_ALL), [0xFF; 4]);
    assert_eq!(get_adv(0x0000_1001), [0, 0, 0x10, 1]);
    assert_eq!(set_adv(T_BALANCE, &[5]), [2, 12, 5]);
}

#[test]
fn parse_adv_fields() {
    let mut d = vec![];
    d.extend([2, T_BATTERY, 0x85]);
    d.extend([4, T_NAME, b'a', b'b', b'c']);
    d.extend([7, T_KEYS, 3, 1, 0x7F, 7, 2, 1]);
    d.extend([2, T_MIC, 1]);
    d.extend([2, T_WORK_MODE, 2]);
    d.extend([7, T_IDS, 0x1C, 0x52, 0x41, 0x77, 0, 1]);
    d.extend([2, T_SLEEP, 1]);
    d.extend([2, T_BALANCE, 50]);
    let a = parse_adv(&d);
    assert_eq!(a.battery, Some((5, true)));
    assert_eq!(a.name.as_deref(), Some("abc"));
    assert_eq!(a.keys, vec![(3, 1, 0), (7, 2, 1)]);
    assert_eq!(a.mic, Some(1));
    assert_eq!(a.game_mode, Some(true));
    assert_eq!(a.ids, Some([0x1C52, 0x4177, 1]));
    assert_eq!(a.sleep_mode, Some(true));
    assert_eq!(a.balance, Some(50));
}

#[test]
fn parse_adv_ignores_unknown_and_empty() {
    assert_eq!(parse_adv(&[]), AdvInfo::default());
    assert_eq!(parse_adv(&[2, 0x7E, 1]), AdvInfo::default());
    assert_eq!(parse_adv(&[1, T_BATTERY]), AdvInfo::default());
}

// ---------- keys ----------

#[test]
fn keys_wire_mapping() {
    assert_eq!(keys::to_wire(0), 0x7F);
    assert_eq!(keys::to_wire(11), 11);
    assert_eq!(keys::from_wire(0x7F), 0);
    for (f, _) in keys::FUNCS {
        assert_eq!(keys::from_wire(keys::to_wire(f)), f);
    }
    assert_eq!(keys::func_index(11), Some(8));
    assert_eq!(keys::func_index(99), None);
}

#[test]
fn keys_slots_and_command() {
    assert!(keys::is_known_slot(7, 5));
    assert!(!keys::is_known_slot(7, 9));
    assert_eq!(keys::set_key(7, 1, 0), [4, T_KEYS, 7, 1, 0x7F]);
}

// ---------- target info ----------

#[test]
fn target_info_parsing() {
    let mut d = vec![];
    d.extend([2, 0, 3]);
    d.extend([9, 2, 1, 2, 3, 4, 5, 6, 0, 1]);
    d.extend([3, 5, 0x01, 0x02]);
    d.extend([5, 0x0A, 0x1C, 0x52, 0x41, 0x77]);
    d.extend([3, 0x0C, b'h', b'3']);
    d.extend([3, 0x13, 9, 8]);
    let t = target_info::parse_target_info(&d);
    assert_eq!(t.rcsp_version, Some(3));
    assert_eq!(t.mac_string().as_deref(), Some("01:02:03:04:05:06"));
    assert_eq!(t.edr_connected, Some(true));
    assert_eq!(t.firmware, Some(0x0102));
    assert_eq!(t.is_supported(), Some(true));
    assert_eq!(t.project.as_deref(), Some("h3"));
    assert_eq!(t.flags, Some(vec![9, 8]));
}

#[test]
fn target_info_unsupported_and_unknown() {
    assert_eq!(target_info::TargetInfo::default().is_supported(), None);
    let t = target_info::parse_target_info(&[5, 0x0A, 0, 1, 0, 2]);
    assert_eq!(t.is_supported(), Some(false));
    assert_eq!(target_info::get_target_info(), [0xFF, 0xFF, 0xFF, 0xFF, 0]);
}

// ---------- advert ----------

#[test]
fn advert_parse_battery_and_mac() {
    let mut d = vec![0u8; 17];
    d[0] = 0x41;
    d[1] = 0x77;
    d[5] = 0x80 | 64;
    d[11] = 0xB;
    d[12] = 0xA;
    d[13] = 0xC;
    d[14] = 0x3;
    d[15] = 0x2;
    d[16] = 0x1;
    let a = advert::parse(&d).unwrap();
    assert_eq!(a.battery, Some((64, true)));
    assert_eq!(a.classic_mac.as_deref(), Some("0A:0B:0C:01:02:03"));
}

#[test]
fn advert_normalizes_company_prefix() {
    let with_prefix = [0x1C, 0x52, 0x41, 0x77, 0, 0, 0, 55];
    assert_eq!(advert::normalize(&with_prefix), &with_prefix[2..]);
    let a = advert::parse(&with_prefix).unwrap();
    assert_eq!(a.battery, Some((55, false)));
    assert_eq!(a.classic_mac, None);
}

#[test]
fn advert_rejects_foreign_data() {
    assert_eq!(advert::parse(&[0x00, 0x11, 0x22]), None);
    assert_eq!(advert::parse(&[0x41]), None);
}
