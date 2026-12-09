use crate::protocol::{
    adv,
    decoder::Decoder,
    eq,
    frame::{encode_command, Frame},
    keys, op, qcy, target_info,
};
use std::collections::BTreeMap;

fn cmd(op: u8, params: &[u8]) -> String {
    hex::encode(encode_command(op, params, 1, true))
}

fn json_str(s: &str) -> String {
    format!("\"{s}\"")
}

fn frames() {
    let mut command_frames: BTreeMap<&str, String> = BTreeMap::new();
    command_frames.insert(
        "GetTargetInfo",
        cmd(op::GET_TARGET_INFO, &target_info::get_target_info()),
    );
    command_frames.insert(
        "GetADVInfo_all",
        cmd(op::GET_ADV, &adv::get_adv(adv::MASK_ALL)),
    );
    command_frames.insert(
        "GetADVInfo_keys",
        cmd(op::GET_ADV, &adv::get_adv(1 << adv::T_KEYS)),
    );
    command_frames.insert(
        "GetADVInfo_battery",
        cmd(op::GET_ADV, &adv::get_adv(1 << adv::T_BATTERY)),
    );
    command_frames.insert(
        "ADV_balance_50",
        cmd(op::SET_ADV, &adv::set_adv(adv::T_BALANCE, &[50])),
    );
    command_frames.insert(
        "ADV_game_mode_on",
        cmd(op::SET_ADV, &adv::set_adv(adv::T_WORK_MODE, &[2])),
    );
    command_frames.insert(
        "ADV_game_mode_off",
        cmd(op::SET_ADV, &adv::set_adv(adv::T_WORK_MODE, &[1])),
    );
    command_frames.insert(
        "ADV_sleep_mode_on_DANGEROUS",
        cmd(op::SET_ADV, &adv::set_adv(adv::T_SLEEP, &[1])),
    );
    command_frames.insert(
        "ADV_sleep_mode_off",
        cmd(op::SET_ADV, &adv::set_adv(adv::T_SLEEP, &[2])),
    );
    command_frames.insert(
        "ADV_name_QCY_H3_Pro",
        cmd(op::SET_ADV, &adv::set_adv(adv::T_NAME, b"QCY H3 Pro")),
    );
    command_frames.insert(
        "ADV_key_multi_2x_game",
        cmd(op::SET_ADV, &keys::set_key(7, 2, 7)),
    );
    command_frames.insert(
        "ADV_key_multi_3x_none",
        cmd(op::SET_ADV, &keys::set_key(7, 3, 0)),
    );
    command_frames.insert(
        "ADV_key_multi_hold_anc",
        cmd(op::SET_ADV, &keys::set_key(7, 5, 11)),
    );
    command_frames.insert(
        "ADV_key_volup_hold_next",
        cmd(op::SET_ADV, &keys::set_key(5, 5, 3)),
    );

    let anc = |i, n| qcy::set_anc(qcy::Anc::from_ui(i, n).unwrap());
    let tlv: Vec<(&str, Vec<u8>)> = vec![
        ("anc_normal", anc(0, 0)),
        ("anc_transparency", anc(1, 0)),
        ("anc_adaptive", anc(2, 0)),
        ("anc_noise_n2", anc(3, 2)),
        ("anc_travel_n2", anc(4, 2)),
        ("anc_indoor_n2", anc(5, 2)),
        ("anc_wind", anc(6, 0)),
        ("read_anc", qcy::read_req(qcy::ID_ANC)),
        ("read_eq", qcy::read_req(qcy::ID_EQ)),
        ("read_ldac", qcy::read_req(qcy::ID_LDAC)),
        ("read_dual", qcy::read_req(qcy::ID_DUAL)),
        ("read_prompt_volume", qcy::read_req(qcy::ID_PROMPT_VOLUME)),
        ("read_auto_off", qcy::read_req(qcy::ID_AUTO_OFF)),
        ("read_scheduled_shutdown", qcy::read_req(qcy::ID_SHUTDOWN)),
        ("read_language", qcy::read_req(qcy::ID_LANGUAGE)),
        ("read_spatial_audio", qcy::read_req(qcy::ID_SPATIAL)),
        ("ldac_on_RESTARTS", qcy::set_ldac(true)),
        ("ldac_off_RESTARTS", qcy::set_ldac(false)),
        ("dual_on_RESTARTS", qcy::set_dual(true)),
        ("dual_off_RESTARTS", qcy::set_dual(false)),
        ("prompt_volume_5", qcy::set_prompt_volume(5)),
        ("auto_off_10min", qcy::set_auto_off(Some(10))),
        ("auto_off_never", qcy::set_auto_off(None)),
        ("scheduled_shutdown_30min", qcy::set_shutdown(Some(30))),
        ("scheduled_shutdown_off", qcy::set_shutdown(None)),
        ("language_english", qcy::set_language(qcy::Lang::En)),
        ("language_chinese", qcy::set_language(qcy::Lang::Zh)),
    ];

    println!("{{");
    println!(" \"command_frames\": {{");
    let n = command_frames.len();
    for (i, (k, v)) in command_frames.iter().enumerate() {
        println!(
            "  {}: {{\"hex\": {}}}{}",
            json_str(k),
            json_str(v),
            if i + 1 < n { "," } else { "" }
        );
    }
    println!(" }},");
    println!(" \"tlv_qcy\": {{");
    for (i, (k, t)) in tlv.iter().enumerate() {
        println!(
            "  {}: {{\"tlv\": {}, \"frame\": {}}}{}",
            json_str(k),
            json_str(&hex::encode(t)),
            json_str(&cmd(op::QCY_CUSTOM, t)),
            if i + 1 < tlv.len() { "," } else { "" }
        );
    }
    println!(" }},");
    println!(" \"eq\": {{");
    println!("  \"presets\": {{");
    for (i, p) in eq::PRESETS.iter().enumerate() {
        let t = eq::encode_tlv(&eq::preset_setting(p));
        println!(
            "   {}: {{\"index\": {}, \"tlv\": {}, \"frame\": {}}}{}",
            json_str(p.key),
            p.index,
            json_str(&hex::encode(&t)),
            json_str(&cmd(op::QCY_CUSTOM, &t)),
            if i + 1 < eq::PRESETS.len() { "," } else { "" }
        );
    }
    println!("  }},");
    let cases: [[f64; 10]; 5] = [
        [5., 2., 0., 0., 0., 0., 0., 1., 2., 3.],
        [6., 4., 1., 0., 0., 0., 0., 0., 0., 0.],
        [0.; 10],
        [0., 0., 0., 0., 0., 0., 0., 0., 8., 8.],
        [-8.; 10],
    ];
    println!("  \"master_gain\": [");
    for (i, g) in cases.iter().enumerate() {
        let m = eq::master_gain(g, 0.0, eq::VOLUME_LEVEL);
        let t = eq::encode_tlv(&eq::manual_setting(g, m));
        println!(
            "   {{\"gains_db\": {:?}, \"base\": 0, \"master_db\": {:.4}, \"manual_tlv\": {}}}{}",
            g.iter().map(|x| *x as i32).collect::<Vec<_>>(),
            m,
            json_str(&hex::encode(&t)),
            if i + 1 < cases.len() { "," } else { "" }
        );
    }
    println!("  ]");
    println!(" }}");
    println!("}}");
}

fn interpret(f: &Frame) {
    println!("{}", f.describe());
    let body = f.body();
    match (f.op, f.is_command()) {
        (op::GET_TARGET_INFO, false) => {
            let t = target_info::parse_target_info(body);
            println!("  {t:#?}");
            println!(
                "  supported: {:?}  mac: {:?}",
                t.is_supported(),
                t.mac_string()
            );
        }
        (op::GET_ADV, false) => println!("  {:#?}", adv::parse_adv(body)),
        (op::SET_ADV, false) => println!(
            "  ADV write result: status={:?} data={}",
            f.status(),
            hex::encode(body)
        ),
        (op::QCY_CUSTOM, _) => {
            if let Some((id, d)) = qcy::parse_tlv(body) {
                println!("  TLV id=0x{id:02X} data={}", hex::encode(d));
                match qcy::parse_value(id, d) {
                    Some(v) => println!("  {v:#?}"),
                    None => println!("  (TLV not interpreted)"),
                }
            } else {
                println!("  (no TLV: status={:?})", f.status());
            }
        }
        (op::ADV_NOTIFY, true) => {
            println!("  headset requests ADV re-read; type={:?}", body.first())
        }
        (op::PLAY_STATE, true) => println!("  playback state: {}", hex::encode(body)),
        _ => {}
    }
}

fn parse(hex_in: &str, chunks: usize) {
    let clean: String = hex_in.chars().filter(|c| !c.is_whitespace()).collect();
    let Ok(bytes) = hex::decode(&clean) else {
        eprintln!("invalid hex");
        std::process::exit(2);
    };
    if !bytes.windows(3).any(|w| w == [0xFE, 0xDC, 0xBA]) {
        match qcy::parse_tlv(&bytes) {
            Some((id, d)) => {
                println!("TLV id=0x{id:02X} data={}", hex::encode(d));
                println!("{:#?}", qcy::parse_value(id, d));
                if let Some(qcy::QcyValue::Eq(e)) = qcy::parse_value(id, d) {
                    let again = eq::encode_tlv(&e);
                    println!("re-encode identical: {}", again == bytes);
                }
            }
            None => println!("invalid TLV"),
        }
        return;
    }
    let mut dec = Decoder::new();
    let chunks = chunks.max(1);
    let size = bytes.len().div_ceil(chunks);
    let mut n = 0;
    for piece in bytes.chunks(size) {
        for f in dec.push(piece) {
            n += 1;
            println!("--- frame {n}");
            interpret(&f);
        }
    }
    println!("{n} frame(s) in {chunks} chunk(s)");
}

pub fn run(args: &[String]) -> bool {
    if args.iter().any(|a| a == "--frames") {
        frames();
        return true;
    }
    if let Some(i) = args.iter().position(|a| a == "--parse") {
        let Some(h) = args.get(i + 1) else {
            eprintln!("usage: --parse <hex> [--chunks N]");
            std::process::exit(2);
        };
        let chunks = args
            .iter()
            .position(|a| a == "--chunks")
            .and_then(|j| args.get(j + 1))
            .and_then(|s| s.parse().ok())
            .unwrap_or(1);
        parse(h, chunks);
        return true;
    }
    false
}
