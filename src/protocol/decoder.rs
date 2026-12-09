use super::frame::{Frame, HEADER, OVERHEAD, TRAILER};

const MAX_PAYLOAD: usize = 1024;

#[derive(Default)]
pub struct Decoder {
    buf: Vec<u8>,
}

impl Decoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, data: &[u8]) -> Vec<Frame> {
        self.buf.extend_from_slice(data);
        let mut out = Vec::new();
        loop {
            let Some(start) = self.buf.windows(3).position(|w| w == HEADER) else {
                let keep = self.partial_header_len();
                let cut = self.buf.len() - keep;
                self.buf.drain(..cut);
                return out;
            };
            self.buf.drain(..start);
            if self.buf.len() < OVERHEAD - 1 {
                return out;
            }
            let len = u16::from_be_bytes([self.buf[5], self.buf[6]]) as usize;
            if len > MAX_PAYLOAD {
                self.buf.drain(..1);
                continue;
            }
            let total = OVERHEAD + len;
            if self.buf.len() < total {
                return out;
            }
            if self.buf[total - 1] != TRAILER {
                self.buf.drain(..1);
                continue;
            }
            out.push(Frame {
                flags: self.buf[3],
                op: self.buf[4],
                payload: self.buf[7..7 + len].to_vec(),
            });
            self.buf.drain(..total);
        }
    }

    fn partial_header_len(&self) -> usize {
        for n in (1..=2).rev() {
            if self.buf.len() >= n && self.buf[self.buf.len() - n..] == HEADER[..n] {
                return n;
            }
        }
        0
    }
}
