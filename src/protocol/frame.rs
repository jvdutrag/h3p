pub const HEADER: [u8; 3] = [0xFE, 0xDC, 0xBA];
pub const TRAILER: u8 = 0xEF;

pub const OVERHEAD: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub flags: u8,
    pub op: u8,
    pub payload: Vec<u8>,
}

impl Frame {
    pub fn is_command(&self) -> bool {
        self.flags & 0x80 != 0
    }

    pub fn wants_response(&self) -> bool {
        self.flags & 0x40 != 0
    }

    pub fn sn(&self) -> Option<u8> {
        if self.is_command() {
            self.payload.first().copied()
        } else {
            self.payload.get(1).copied()
        }
    }

    pub fn status(&self) -> Option<u8> {
        if self.is_command() {
            None
        } else {
            self.payload.first().copied()
        }
    }

    pub fn body(&self) -> &[u8] {
        let skip = if self.is_command() { 1 } else { 2 };
        self.payload.get(skip..).unwrap_or(&[])
    }

    pub fn describe(&self) -> String {
        if self.is_command() {
            format!(
                "CMD op=0x{:02X} sn={} params={}",
                self.op,
                self.sn().map_or("-".into(), |s| s.to_string()),
                hex::encode_upper(self.body())
            )
        } else {
            format!(
                "RSP op=0x{:02X} status={} sn={} data={}",
                self.op,
                self.status().map_or("-".into(), |s| s.to_string()),
                self.sn().map_or("-".into(), |s| s.to_string()),
                hex::encode_upper(self.body())
            )
        }
    }
}

fn pack(flags: u8, op: u8, payload: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(OVERHEAD + payload.len());
    v.extend_from_slice(&HEADER);
    v.push(flags);
    v.push(op);
    v.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    v.extend_from_slice(payload);
    v.push(TRAILER);
    v
}

pub fn encode_command(op: u8, params: &[u8], sn: u8, need_resp: bool) -> Vec<u8> {
    let mut payload = Vec::with_capacity(1 + params.len());
    payload.push(sn);
    payload.extend_from_slice(params);
    pack(0x80 | if need_resp { 0x40 } else { 0 }, op, &payload)
}

pub fn encode_response(op: u8, sn: u8, status: u8, data: &[u8]) -> Vec<u8> {
    let mut payload = Vec::with_capacity(2 + data.len());
    payload.push(status);
    payload.push(sn);
    payload.extend_from_slice(data);
    pack(0x00, op, &payload)
}

pub fn parse_ltv(mut d: &[u8]) -> Vec<(u8, &[u8])> {
    let mut out = Vec::new();
    while d.len() >= 2 {
        let len = d[0] as usize;
        if len == 0 || d.len() < 1 + len {
            break;
        }
        out.push((d[1], &d[2..1 + len]));
        d = &d[1 + len..];
    }
    out
}
