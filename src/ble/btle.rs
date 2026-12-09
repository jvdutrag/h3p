use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use btleplug::api::bleuuid::uuid_from_u16;
use btleplug::api::{
    Central, CentralEvent, Characteristic, Manager as _, Peripheral as _, ScanFilter, WriteType,
};
use btleplug::platform::{Adapter, Manager, Peripheral, PeripheralId};
use futures::{stream, Stream, StreamExt};
use uuid::Uuid;

use super::transport::{BleError, Connector, Progress, Transport, TransportEvent};
use crate::protocol::advert::{self, Advert, COMPANY_ID};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

const QUICK_CONNECT_TIMEOUT: Duration = Duration::from_secs(4);
const ADAPTER_TIMEOUT: Duration = Duration::from_secs(10);
const ATT_WRITE_HEADER: u16 = 3;
const CHUNK_PAUSE: Duration = Duration::from_millis(50);

fn svc_uuid() -> Uuid {
    uuid_from_u16(0xA002)
}
fn tx_uuid() -> Uuid {
    uuid_from_u16(0x0001)
}
fn rx_uuid() -> Uuid {
    uuid_from_u16(0x0002)
}

pub struct BtleConnector {
    adapter: Option<Adapter>,
    connecting: Option<Peripheral>,

    known: Option<Peripheral>,
}

impl BtleConnector {
    pub fn new() -> Self {
        Self {
            adapter: None,
            connecting: None,
            known: None,
        }
    }

    async fn adapter(&mut self) -> Result<Adapter, BleError> {
        if let Some(a) = &self.adapter {
            return Ok(a.clone());
        }

        let init = async {
            let manager = Manager::new().await?;
            manager.adapters().await
        };
        let adapter = tokio::time::timeout(ADAPTER_TIMEOUT, init)
            .await
            .map_err(|_| BleError::NoPermission)?
            .map_err(|_| BleError::NoAdapter)?
            .into_iter()
            .next()
            .ok_or(BleError::NoAdapter)?;
        tracing::debug!("btleplug: adaptador pronto");
        self.adapter = Some(adapter.clone());
        Ok(adapter)
    }

    async fn find(
        &mut self,
        timeout: Duration,
        progress: &mut (dyn FnMut(Progress) + Send),
        stop_on_found: bool,
    ) -> Result<Option<(Peripheral, Option<Advert>)>, BleError> {
        let adapter = self.adapter().await?;

        let mut events = adapter.events().await?;
        progress(Progress::Scanning);
        adapter.start_scan(ScanFilter::default()).await?;

        let mut found: Option<(PeripheralId, Option<Advert>)> = None;
        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            let ev = match tokio::time::timeout_at(deadline, events.next()).await {
                Ok(Some(ev)) => ev,
                Ok(None) | Err(_) => break,
            };
            let candidate: Option<(PeripheralId, Option<Advert>)> = match ev {
                CentralEvent::ManufacturerDataAdvertisement {
                    id,
                    manufacturer_data,
                } => manufacturer_data
                    .get(&COMPANY_ID)
                    .and_then(|d| advert::parse(d))
                    .map(|a| (id, Some(a))),
                CentralEvent::DeviceDiscovered(id) | CentralEvent::DeviceUpdated(id) => {
                    match adapter.peripheral(&id).await {
                        Ok(p) => match p.properties().await {
                            Ok(Some(props)) => {
                                let adv = props
                                    .manufacturer_data
                                    .get(&COMPANY_ID)
                                    .and_then(|d| advert::parse(d));
                                if adv.is_some() {
                                    Some((id, adv))
                                } else if props
                                    .local_name
                                    .as_deref()
                                    .or(props.advertisement_name.as_deref())
                                    .is_some_and(|n| n.ends_with("-APP"))
                                {
                                    Some((id, None))
                                } else {
                                    None
                                }
                            }
                            _ => None,
                        },
                        Err(_) => None,
                    }
                }
                _ => None,
            };
            if let Some((id, adv)) = candidate {
                if let Some(a) = &adv {
                    progress(Progress::Advert(a.clone()));
                }
                let better = adv.is_some() || found.is_none();
                if better {
                    found = Some((id, adv));
                }
                if stop_on_found {
                    break;
                }
            }
        }
        let _ = adapter.stop_scan().await;
        match found {
            Some((id, adv)) => Ok(Some((adapter.peripheral(&id).await?, adv))),
            None => Ok(None),
        }
    }
}

impl Connector for BtleConnector {
    type T = BtleTransport;

    async fn release(&mut self) {
        if let Some(adapter) = &self.adapter {
            let _ = adapter.stop_scan().await;
        }
        if let Some(p) = self.connecting.take() {
            let _ = p.disconnect().await;
        }
    }

    async fn connect(
        &mut self,
        scan_timeout: Duration,
        progress: &mut (dyn FnMut(Progress) + Send),
    ) -> Result<BtleTransport, BleError> {
        let adapter = self.adapter().await?;

        let mut peripheral = None;
        if let Some(p) = self.known.clone() {
            progress(Progress::Connecting);
            self.connecting = Some(p.clone());
            let ok = matches!(
                tokio::time::timeout(QUICK_CONNECT_TIMEOUT, p.connect()).await,
                Ok(Ok(()))
            );
            if ok {
                peripheral = Some(p);
            } else {
                tracing::debug!("direct reconnection failed; falling back to scanning");
                let _ = p.disconnect().await;
                self.connecting = None;
                self.known = None;
            }
        }
        let peripheral = match peripheral {
            Some(p) => p,
            None => {
                let (p, _adv) = self
                    .find(scan_timeout, progress, true)
                    .await?
                    .ok_or(BleError::NotFound)?;
                self.connecting = Some(p.clone());
                progress(Progress::Connecting);
                tokio::time::timeout(CONNECT_TIMEOUT, p.connect())
                    .await
                    .map_err(|_| BleError::Timeout)??;
                p
            }
        };
        let events = adapter.events().await?;
        peripheral.discover_services().await?;

        let chars = peripheral.characteristics();
        let find = |u: Uuid| -> Result<Characteristic, BleError> {
            chars
                .iter()
                .find(|c| c.uuid == u && c.service_uuid == svc_uuid())
                .cloned()
                .ok_or(BleError::NoService)
        };
        let (tx, rx) = (find(tx_uuid())?, find(rx_uuid())?);

        let notifications = peripheral.notifications().await?;
        peripheral.subscribe(&rx).await?;

        let connected = Arc::new(AtomicBool::new(true));
        let id = peripheral.id();
        let c1 = connected.clone();
        let data = notifications
            .filter(|n| futures::future::ready(n.uuid == rx_uuid()))
            .map(|n| TransportEvent::Data(n.value))
            .chain(stream::once(async { TransportEvent::Disconnected }));
        let disc = events.filter_map(move |ev| {
            let hit = matches!(&ev, CentralEvent::DeviceDisconnected(i) if *i == id);
            futures::future::ready(hit.then_some(TransportEvent::Disconnected))
        });
        let merged = stream::select(data, disc).inspect(move |e| {
            if matches!(e, TransportEvent::Disconnected) {
                c1.store(false, Ordering::SeqCst);
            }
        });

        self.known = Some(peripheral.clone());
        Ok(BtleTransport {
            peripheral,
            tx,
            events: Some(Box::pin(merged)),
            force_min_mtu: std::env::var("QCY_CHUNK").is_ok(),
            connected,
        })
    }

    async fn scan(
        &mut self,
        timeout: Duration,
        progress: &mut (dyn FnMut(Progress) + Send),
    ) -> Result<Option<Advert>, BleError> {
        Ok(self
            .find(timeout, progress, false)
            .await?
            .and_then(|(_, a)| a))
    }
}

pub struct BtleTransport {
    peripheral: Peripheral,
    tx: Characteristic,
    events: Option<Pin<Box<dyn Stream<Item = TransportEvent> + Send>>>,
    force_min_mtu: bool,
    connected: Arc<AtomicBool>,
}

impl Transport for BtleTransport {
    async fn write(&mut self, bytes: &[u8]) -> Result<(), BleError> {
        let mtu = if self.force_min_mtu {
            btleplug::api::DEFAULT_MTU_SIZE
        } else {
            self.peripheral.mtu().max(btleplug::api::DEFAULT_MTU_SIZE)
        };
        let payload = usize::from(mtu - ATT_WRITE_HEADER);
        for (i, piece) in bytes.chunks(payload).enumerate() {
            if i > 0 {
                tokio::time::sleep(CHUNK_PAUSE).await;
            }
            self.peripheral
                .write(&self.tx, piece, WriteType::WithoutResponse)
                .await
                .map_err(|e| {
                    if self.connected.load(Ordering::SeqCst) {
                        BleError::Other(e.to_string())
                    } else {
                        BleError::Disconnected
                    }
                })?;
        }
        Ok(())
    }

    fn events(&mut self) -> Pin<Box<dyn Stream<Item = TransportEvent> + Send>> {
        self.events
            .take()
            .expect("events() can only be called once")
    }

    async fn disconnect(&mut self) -> Result<(), BleError> {
        self.connected.store(false, Ordering::SeqCst);
        self.peripheral.disconnect().await?;
        Ok(())
    }

    fn is_connected(&self) -> bool {
        self.connected.load(Ordering::SeqCst)
    }
}
