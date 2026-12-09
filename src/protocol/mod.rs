pub mod adv;
pub mod advert;
pub mod decoder;
pub mod eq;
pub mod frame;
pub mod keys;
pub mod model;
pub mod qcy;
pub mod target_info;

pub mod op {
    pub const GET_TARGET_INFO: u8 = 0x03;
    pub const PLAY_STATE: u8 = 0x09;
    pub const SET_ADV: u8 = 0xC0;
    pub const GET_ADV: u8 = 0xC1;
    pub const ADV_NOTIFY: u8 = 0xC4;
    pub const QCY_CUSTOM: u8 = 0xFF;
}

#[cfg(test)]
mod tests;
