use std::collections::VecDeque;
use std::pin::Pin;
use std::time::Duration;

use futures::{Stream, StreamExt};
use tokio::time::{timeout_at, Instant};

use super::transport::{BleError, Transport, TransportEvent};
use crate::protocol::decoder::Decoder;
use crate::protocol::frame::{encode_command, encode_response, Frame};

pub const REQ_TIMEOUT: Duration = Duration::from_secs(2);
pub const READ_TRIES: usize = 3;
pub const WRITE_TRIES: usize = 2;

pub struct Session<T: Transport> {
    transport: T,
    events: Pin<Box<dyn Stream<Item = TransportEvent> + Send>>,
    decoder: Decoder,
    decoded: VecDeque<Frame>,

    pub inbox: VecDeque<Frame>,
    sn: u8,
}

impl<T: Transport> Session<T> {
    pub fn new(mut transport: T) -> Self {
        let events = transport.events();
        Self {
            transport,
            events,
            decoder: Decoder::new(),
            decoded: VecDeque::new(),
            inbox: VecDeque::new(),
            sn: 0,
        }
    }

    fn log(&self, line: String) {
        tracing::debug!("{line}");
    }

    fn next_sn(&mut self) -> u8 {
        self.sn = self.sn.wrapping_add(1);
        self.sn
    }

    pub fn is_connected(&self) -> bool {
        self.transport.is_connected()
    }

    pub async fn disconnect(&mut self) {
        if let Err(e) = self.transport.disconnect().await {
            self.log(format!("disconnect: {e}"));
        }
    }

    pub async fn next_frame(&mut self) -> Result<Frame, BleError> {
        loop {
            if let Some(f) = self.decoded.pop_front() {
                return Ok(f);
            }
            match self.events.next().await {
                Some(TransportEvent::Data(bytes)) => {
                    self.log(format!("RX {}", hex::encode_upper(&bytes)));
                    for f in self.decoder.push(&bytes) {
                        self.log(format!("   ↳ {}", f.describe()));
                        self.decoded.push_back(f);
                    }
                }
                Some(TransportEvent::Disconnected) | None => {
                    self.log("disconnected by the transport".into());
                    return Err(BleError::Disconnected);
                }
            }
        }
    }

    pub async fn request(
        &mut self,
        op: u8,
        params: &[u8],
        timeout: Duration,
    ) -> Result<Frame, BleError> {
        let sn = self.next_sn();
        let bytes = encode_command(op, params, sn, true);
        let desc = Frame {
            flags: 0xC0,
            op,
            payload: [&[sn][..], params].concat(),
        }
        .describe();
        self.log(format!("TX {}   ↳ {}", hex::encode_upper(&bytes), desc));
        self.transport.write(&bytes).await?;

        let deadline = Instant::now() + timeout;
        loop {
            match timeout_at(deadline, self.next_frame()).await {
                Err(_) => return Err(BleError::Timeout),
                Ok(Err(e)) => return Err(e),
                Ok(Ok(f)) => {
                    if !f.is_command() && f.op == op && f.sn() == Some(sn) {
                        return Ok(f);
                    }
                    self.inbox.push_back(f);
                }
            }
        }
    }

    pub async fn request_retry(
        &mut self,
        op: u8,
        params: &[u8],
        tries: usize,
    ) -> Result<Frame, BleError> {
        let mut last = BleError::Timeout;
        for attempt in 1..=tries {
            match self.request(op, params, REQ_TIMEOUT).await {
                Ok(f) => {
                    return match f.status() {
                        Some(0) => Ok(f),
                        Some(s) => Err(BleError::Status(s)),
                        None => Err(BleError::Other("response without status".into())),
                    }
                }
                Err(BleError::Timeout) => {
                    self.log(format!("timeout (attempt {attempt}/{tries}) op=0x{op:02X}"));
                    last = BleError::Timeout;
                }
                Err(e) => return Err(e),
            }
        }
        Err(last)
    }

    pub async fn respond(&mut self, op: u8, sn: u8, status: u8) -> Result<(), BleError> {
        let bytes = encode_response(op, sn, status, &[]);
        self.log(format!(
            "TX {}   ↳ response op=0x{op:02X} sn={sn} status={status}",
            hex::encode_upper(&bytes)
        ));
        self.transport.write(&bytes).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

    type Writes = Arc<Mutex<Vec<Vec<u8>>>>;
    type MockParts = (Mock, UnboundedSender<TransportEvent>, Writes);
    type Responder = Box<dyn FnMut(&Frame) -> Vec<Vec<u8>> + Send>;

    /// Simulated transport: each write is decoded and passed to
    /// `responder`, which returns the BLE chunks the "headphones" would send back.
    struct Mock {
        tx: UnboundedSender<TransportEvent>,
        rx: Option<tokio::sync::mpsc::UnboundedReceiver<TransportEvent>>,
        responder: Responder,
        writes: Writes,
    }

    fn mock(responder: Responder) -> MockParts {
        let (tx, rx) = unbounded_channel();
        let writes = Arc::new(Mutex::new(Vec::new()));
        (
            Mock {
                tx: tx.clone(),
                rx: Some(rx),
                responder,
                writes: writes.clone(),
            },
            tx,
            writes,
        )
    }

    impl Transport for Mock {
        async fn write(&mut self, bytes: &[u8]) -> Result<(), BleError> {
            self.writes.lock().unwrap().push(bytes.to_vec());
            for f in Decoder::new().push(bytes) {
                for r in (self.responder)(&f) {
                    self.tx.send(TransportEvent::Data(r)).unwrap();
                }
            }
            Ok(())
        }
        fn events(&mut self) -> Pin<Box<dyn Stream<Item = TransportEvent> + Send>> {
            Box::pin(futures::stream::unfold(
                self.rx.take().unwrap(),
                |mut rx| async { rx.recv().await.map(|v| (v, rx)) },
            ))
        }
        async fn disconnect(&mut self) -> Result<(), BleError> {
            self.tx.send(TransportEvent::Disconnected).unwrap();
            Ok(())
        }
        fn is_connected(&self) -> bool {
            true
        }
    }

    fn echo(status: u8) -> Responder {
        Box::new(move |f| vec![encode_response(f.op, f.sn().unwrap(), status, &[0xAB])])
    }

    #[tokio::test]
    async fn request_sends_command_and_matches_response_by_sn() {
        let (m, _tx, writes) = mock(echo(0));
        let mut s = Session::new(m);
        let r = s.request(0x03, &[1, 2], REQ_TIMEOUT).await.unwrap();
        assert_eq!(r.status(), Some(0));
        assert_eq!(r.body(), &[0xAB]);
        assert_eq!(
            writes.lock().unwrap()[0],
            encode_command(0x03, &[1, 2], 1, true)
        );
    }

    #[tokio::test]
    async fn sequence_number_increments_and_wraps() {
        let (m, _tx, writes) = mock(echo(0));
        let mut s = Session::new(m);
        s.sn = 254;
        s.request(1, &[], REQ_TIMEOUT).await.unwrap();
        s.request(1, &[], REQ_TIMEOUT).await.unwrap();
        let w = writes.lock().unwrap();
        assert_eq!(Decoder::new().push(&w[0])[0].sn(), Some(255));
        assert_eq!(Decoder::new().push(&w[1])[0].sn(), Some(0));
    }

    #[tokio::test]
    async fn unrelated_frames_go_to_inbox() {
        let (m, tx, _w) = mock(Box::new(|f| {
            vec![
                // unsolicited notification from the headphones, before the reply
                encode_command(0xC4, &[9], 77, false),
                // reply with the wrong sn
                encode_response(f.op, 200, 0, &[]),
                encode_response(f.op, f.sn().unwrap(), 0, &[]),
            ]
        }));
        let _ = tx;
        let mut s = Session::new(m);
        s.request(0x09, &[], REQ_TIMEOUT).await.unwrap();
        assert_eq!(s.inbox.len(), 2);
        assert!(s.inbox[0].is_command());
        assert_eq!(s.inbox[0].op, 0xC4);
        assert_eq!(s.inbox[1].sn(), Some(200));
    }

    #[tokio::test]
    async fn response_split_across_notifications() {
        let (m, _tx, _w) = mock(Box::new(|f| {
            let raw = encode_response(f.op, f.sn().unwrap(), 0, &[1, 2, 3, 4]);
            vec![raw[..5].to_vec(), raw[5..].to_vec()]
        }));
        let mut s = Session::new(m);
        let r = s.request(5, &[], REQ_TIMEOUT).await.unwrap();
        assert_eq!(r.body(), &[1, 2, 3, 4]);
    }

    #[tokio::test(start_paused = true)]
    async fn request_times_out_without_response() {
        let (m, _tx, _w) = mock(Box::new(|_| vec![]));
        let mut s = Session::new(m);
        let e = s.request(1, &[], Duration::from_millis(500)).await;
        assert!(matches!(e, Err(BleError::Timeout)));
    }

    #[tokio::test(start_paused = true)]
    async fn retry_recovers_after_a_lost_response() {
        let calls = Arc::new(Mutex::new(0));
        let c = calls.clone();
        let (m, _tx, writes) = mock(Box::new(move |f| {
            let mut n = c.lock().unwrap();
            *n += 1;
            if *n == 1 {
                vec![]
            } else {
                vec![encode_response(f.op, f.sn().unwrap(), 0, &[])]
            }
        }));
        let mut s = Session::new(m);
        s.request_retry(1, &[], READ_TRIES).await.unwrap();
        assert_eq!(writes.lock().unwrap().len(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn retry_gives_up_with_timeout() {
        let (m, _tx, writes) = mock(Box::new(|_| vec![]));
        let mut s = Session::new(m);
        let e = s.request_retry(1, &[], WRITE_TRIES).await;
        assert!(matches!(e, Err(BleError::Timeout)));
        assert_eq!(writes.lock().unwrap().len(), WRITE_TRIES);
    }

    #[tokio::test]
    async fn nonzero_status_is_an_error_and_not_retried() {
        let (m, _tx, writes) = mock(echo(3));
        let mut s = Session::new(m);
        let e = s.request_retry(1, &[], READ_TRIES).await;
        assert!(matches!(e, Err(BleError::Status(3))));
        assert_eq!(writes.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn disconnect_event_fails_the_request() {
        let (m, tx, _w) = mock(Box::new(|_| vec![]));
        tx.send(TransportEvent::Disconnected).unwrap();
        let mut s = Session::new(m);
        let e = s.request(1, &[], REQ_TIMEOUT).await;
        assert!(matches!(e, Err(BleError::Disconnected)));
    }

    #[tokio::test]
    async fn closed_stream_counts_as_disconnect() {
        let (m, tx, _w) = mock(Box::new(|_| vec![]));
        let mut s = Session::new(m);
        // also drops the mock's internal sender
        drop(tx);
        s.transport.tx = unbounded_channel().0;
        assert!(matches!(s.next_frame().await, Err(BleError::Disconnected)));
    }

    #[tokio::test]
    async fn respond_writes_a_response_frame() {
        let (m, _tx, writes) = mock(Box::new(|_| vec![]));
        let mut s = Session::new(m);
        s.respond(0xC4, 9, 0).await.unwrap();
        assert_eq!(writes.lock().unwrap()[0], encode_response(0xC4, 9, 0, &[]));
    }
}
