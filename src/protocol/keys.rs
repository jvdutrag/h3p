pub const SLOTS: [(u8, u8, &str); 9] = [
    (3, 1, "Volume − · 1 click"),
    (5, 1, "Volume + · 1 click"),
    (3, 5, "Volume − · hold"),
    (5, 5, "Volume + · hold"),
    (7, 1, "Multi · 1 click"),
    (7, 2, "Multi · 2 clicks"),
    (7, 3, "Multi · 3 clicks"),
    (7, 4, "Multi · 4 clicks"),
    (7, 5, "Multi · hold"),
];

pub const FUNCS: [(u8, &str); 9] = [
    (0, "None"),
    (1, "Play/Pause"),
    (2, "Previous"),
    (3, "Next"),
    (4, "Assistant"),
    (5, "Volume +"),
    (6, "Volume −"),
    (7, "Game mode"),
    (11, "ANC"),
];

pub fn to_wire(func: u8) -> u8 {
    if func == 0 {
        0x7F
    } else {
        func
    }
}

pub fn from_wire(b: u8) -> u8 {
    if b == 0x7F {
        0
    } else {
        b
    }
}

pub fn func_index(func: u8) -> Option<usize> {
    FUNCS.iter().position(|(c, _)| *c == func)
}

pub fn set_key(key: u8, action: u8, func: u8) -> Vec<u8> {
    super::adv::set_adv(super::adv::T_KEYS, &[key, action, to_wire(func)])
}

pub fn is_known_slot(key: u8, action: u8) -> bool {
    SLOTS.iter().any(|(k, a, _)| *k == key && *a == action)
}
