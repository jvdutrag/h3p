use futures::Stream;
use std::pin::Pin;
use std::time::Duration;

use crate::protocol::advert::Advert;

#[derive(Debug, thiserror::Error)]
pub enum BleError {
    #[error("Bluetooth is off or missing")]
    NoAdapter,
    #[error("no Bluetooth access: allow the app in Settings → Privacy & Security → Bluetooth")]
    NoPermission,
    #[error("headset not found: busy (close the QCY app on the phone) or powered off")]
    NotFound,
    #[error("no response from the headset (timeout)")]
    Timeout,
    #[error("headset disconnected")]
    Disconnected,
    #[error("the headset replied with status {0}")]
    Status(u8),
    #[error("GATT A002 service/characteristics not found")]
    NoService,
    #[error("{0}")]
    Other(String),
}

impl From<btleplug::Error> for BleError {
    fn from(e: btleplug::Error) -> Self {
        BleError::Other(e.to_string())
    }
}

#[derive(Debug)]
pub enum TransportEvent {
    Data(Vec<u8>),
    Disconnected,
}

#[derive(Debug, Clone)]
pub enum Progress {
    Scanning,
    Advert(Advert),
    Connecting,
}

#[allow(async_fn_in_trait)]
pub trait Transport: Send {
    async fn write(&mut self, bytes: &[u8]) -> Result<(), BleError>;

    fn events(&mut self) -> Pin<Box<dyn Stream<Item = TransportEvent> + Send>>;
    async fn disconnect(&mut self) -> Result<(), BleError>;
    fn is_connected(&self) -> bool;
}

#[allow(async_fn_in_trait)]
pub trait Connector: Send {
    type T: Transport;
    async fn release(&mut self);

    async fn connect(
        &mut self,
        scan_timeout: Duration,
        progress: &mut (dyn FnMut(Progress) + Send),
    ) -> Result<Self::T, BleError>;

    async fn scan(
        &mut self,
        timeout: Duration,
        progress: &mut (dyn FnMut(Progress) + Send),
    ) -> Result<Option<Advert>, BleError>;
}
