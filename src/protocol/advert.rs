pub const COMPANY_ID: u16 = 0x521C;

#[derive(Debug, Clone, PartialEq)]
pub struct Advert {
    pub battery: Option<(u8, bool)>,
    pub classic_mac: Option<String>,
}

pub fn normalize(data: &[u8]) -> &[u8] {
    if data.len() >= 4 && data[0] == 0x1C && data[1] == 0x52 && data[2] == 0x41 && data[3] == 0x77 {
        &data[2..]
    } else {
        data
    }
}

pub fn parse(data: &[u8]) -> Option<Advert> {
    let d = normalize(data);
    if d.len() < 2 || d[0] != 0x41 || d[1] != 0x77 {
        return None;
    }
    let battery = d.get(5).map(|b| (b & 0x7F, b & 0x80 != 0));
    let classic_mac = (d.len() >= 17)
        .then(|| super::target_info::fmt_mac([d[12], d[11], d[13], d[16], d[15], d[14]]));
    Some(Advert {
        battery,
        classic_mac,
    })
}
