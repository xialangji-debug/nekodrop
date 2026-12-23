// SPDX-License-Identifier: GPL-2.0-only
//! The Bluetooth advertisement that makes Apple devices nearby turn AWDL on
//! and announce AirDrop. Sent in-process through WinRT (the old engine started
//! Windows PowerShell and compiled C# for it on every start).
//!
//! One publisher serves the whole process. Users take a handle with a role:
//! "looking" (the send window is open) or "standby" (receiving). `repulse`
//! makes a clean 2.5 s silent gap and a fresh rising edge, which wakes iOS
//! sharingd; `hold` pauses advertising while a file comes in, since on combo
//! cards Bluetooth takes airtime from Wi-Fi.
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const APPLE_COMPANY_ID: u16 = 0x004C;
const START_WAIT: Duration = Duration::from_secs(5);
const START_TRIES: u32 = 3;
const GAP: Duration = Duration::from_millis(2500);
const TICK: Duration = Duration::from_millis(500);

enum Cmd {
    Pulse,
    Hold(bool),
    Mode(bool),
    Stop,
}

struct Shared {
    tx: Option<Sender<Cmd>>,
    refs: u32,
    looking_refs: u32,
    on: bool,
    said: String,
    thread: Option<std::thread::JoinHandle<()>>,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared { tx: None, refs: 0, looking_refs: 0, on: false, said: String::new(), thread: None });

/// A handle on the process-wide beacon.
pub struct Beacon {
    looking: bool,
    pub on: bool,
    pub said: String,
    released: bool,
}

impl Beacon {
    pub fn acquire(looking: bool) -> Beacon {
        let mut need_edge = false;
        let (on, said) = {
            let mut s = SHARED.lock().unwrap_or_else(|e| e.into_inner());
            if s.on && s.tx.is_some() {
                s.refs += 1;
                if looking {
                    s.looking_refs += 1;
                    if let Some(tx) = &s.tx {
                        let _ = tx.send(Cmd::Mode(true));
                    }
                    // One rising edge per standby -> foreground transition.
                    need_edge = s.looking_refs == 1;
                }
            } else {
                let (ready_tx, ready_rx) = channel::<String>();
                let (tx, rx) = channel::<Cmd>();
                let standby = std::env::var("NEKODROP_BEACON_STANDBY_S").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
                let hashes = crate::identity::apple().map(|a| a.ble_hashes());
                let thread = std::thread::Builder::new()
                    .name("beacon".into())
                    .spawn(move || run(rx, ready_tx, looking, standby, hashes))
                    .ok();
                let said = ready_rx.recv_timeout(START_WAIT * (START_TRIES + 1)).unwrap_or_else(|_| "no answer".into());
                s.on = said == "advertising";
                s.said = if s.on { String::new() } else { said };
                if s.on {
                    s.tx = Some(tx);
                    s.refs = 1;
                    s.looking_refs = looking as u32;
                    s.thread = thread;
                    log::info!("Bluetooth beacon on");
                } else {
                    log::warn!("no Bluetooth beacon ({}): a receiver shows up only while its own share sheet is open", s.said);
                }
            }
            (s.on, s.said.clone())
        };
        let b = Beacon { looking, on, said, released: !on };
        if need_edge && b.repulse() {
            log::info!("Bluetooth beacon re-pulsed (looking_start)");
        }
        b
    }

    pub fn repulse(&self) -> bool {
        send(Cmd::Pulse)
    }

    pub fn hold(&self, on: bool) -> bool {
        send(Cmd::Hold(on))
    }
}

fn send(c: Cmd) -> bool {
    let s = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    match &s.tx {
        Some(tx) if s.on => tx.send(c).is_ok(),
        _ => false,
    }
}

impl Drop for Beacon {
    fn drop(&mut self) {
        if self.released {
            return;
        }
        let mut join = None;
        {
            let mut s = SHARED.lock().unwrap_or_else(|e| e.into_inner());
            if self.looking && s.looking_refs > 0 {
                s.looking_refs -= 1;
            }
            s.refs = s.refs.saturating_sub(1);
            if s.refs == 0 {
                if let Some(tx) = s.tx.take() {
                    let _ = tx.send(Cmd::Stop);
                }
                s.on = false;
                join = s.thread.take();
            } else if s.looking_refs == 0 {
                if let Some(tx) = &s.tx {
                    let _ = tx.send(Cmd::Mode(false));
                }
            }
        }
        if let Some(j) = join {
            let _ = j.join();
        }
    }
}

/// Type 5 (AirDrop), 18 bytes: eight zeros, version 1, four two-byte hashes
/// of the sender's contact details, a zero.
fn payload(hashes: &Option<String>) -> Vec<u8> {
    let mut h = [0u8; 8];
    match hashes.as_deref().and_then(|x| hex::decode(x).ok()).filter(|v| v.len() == 8) {
        Some(v) => h.copy_from_slice(&v),
        None => rand::Rng::fill(&mut rand::thread_rng(), &mut h),
    }
    let mut p = vec![0x05, 0x12];
    p.extend_from_slice(&[0; 8]);
    p.push(0x01);
    p.extend_from_slice(&h);
    p.push(0x00);
    p
}

trait Publisher {
    fn started(&self) -> bool;
    fn stop(&self);
}

#[cfg(windows)]
mod win {
    use super::*;
    use windows::Devices::Bluetooth::Advertisement::{
        BluetoothLEAdvertisementPublisher, BluetoothLEAdvertisementPublisherStatus, BluetoothLEAdvertisementPublisherStatusChangedEventArgs,
        BluetoothLEManufacturerData,
    };
    use windows::Foundation::TypedEventHandler;
    use windows::Storage::Streams::DataWriter;

    pub struct Win {
        pub p: BluetoothLEAdvertisementPublisher,
    }

    impl Publisher for Win {
        fn started(&self) -> bool {
            self.p.Status().map(|s| s == BluetoothLEAdvertisementPublisherStatus::Started).unwrap_or(false)
        }
        fn stop(&self) {
            let _ = self.p.Stop();
        }
    }

    pub fn start(hashes: &Option<String>) -> Result<Win, String> {
        let err = Arc::new(Mutex::new(String::new()));
        let mut last = String::from("Failed");
        for attempt in 1..=START_TRIES {
            let r = (|| -> windows::core::Result<Win> {
                let data = BluetoothLEManufacturerData::new()?;
                data.SetCompanyId(APPLE_COMPANY_ID)?;
                let w = DataWriter::new()?;
                w.WriteBytes(&payload(hashes))?;
                data.SetData(&w.DetachBuffer()?)?;
                let p = BluetoothLEAdvertisementPublisher::new()?;
                p.Advertisement()?.ManufacturerData()?.Append(&data)?;
                let e2 = err.clone();
                p.StatusChanged(&TypedEventHandler::<BluetoothLEAdvertisementPublisher, BluetoothLEAdvertisementPublisherStatusChangedEventArgs>::new(
                    move |_, args| {
                        if let Some(a) = args.as_ref() {
                            if a.Status()? == BluetoothLEAdvertisementPublisherStatus::Aborted {
                                *e2.lock().unwrap_or_else(|e| e.into_inner()) = format!("{:?}", a.Error()?);
                            }
                        }
                        Ok(())
                    },
                ))?;
                p.Start()?;
                Ok(Win { p })
            })();
            match r {
                Ok(w) => {
                    let deadline = Instant::now() + START_WAIT;
                    loop {
                        let st = w.p.Status().unwrap_or(BluetoothLEAdvertisementPublisherStatus::Aborted);
                        if st == BluetoothLEAdvertisementPublisherStatus::Started {
                            return Ok(w);
                        }
                        if st == BluetoothLEAdvertisementPublisherStatus::Aborted || Instant::now() >= deadline {
                            last = format!("{st:?}");
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    w.stop();
                }
                Err(e) => last = e.message().to_string(),
            }
            if attempt < START_TRIES {
                std::thread::sleep(Duration::from_secs(1));
            }
        }
        let why = err.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let why = if why.is_empty() { String::new() } else { format!(" (error {why})") };
        Err(format!("Bluetooth did not start advertising, status {last}{why} after {START_TRIES} tries"))
    }
}

/// Keeps COM up for the life of the process. Each search has its own beacon
/// thread; once the last one ended, Windows unloaded the Bluetooth components
/// while the `windows` crate still held pointers into them, and the next search
/// crashed the engine.
#[cfg(windows)]
fn keep_com() {
    static KEEP: std::sync::Once = std::sync::Once::new();
    KEEP.call_once(|| {
        if let Err(e) = unsafe { windows::Win32::System::Com::CoIncrementMTAUsage() } {
            log::warn!("COM could not be kept running: {e}");
        }
    });
}

#[cfg(windows)]
fn start(hashes: &Option<String>) -> Result<Box<dyn Publisher>, String> {
    keep_com();
    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
    win::start(hashes).map(|w| Box::new(w) as Box<dyn Publisher>)
}

#[cfg(not(windows))]
fn start(hashes: &Option<String>) -> Result<Box<dyn Publisher>, String> {
    let _ = payload(hashes);
    Err("Bluetooth advertising needs Windows".into())
}

fn run(rx: Receiver<Cmd>, ready: Sender<String>, looking: bool, standby_s: u64, hashes: Option<String>) {
    let mut publisher = match start(&hashes) {
        Ok(p) => {
            let _ = ready.send("advertising".into());
            Some(p)
        }
        Err(e) => {
            let _ = ready.send(e);
            return;
        }
    };
    let mut is_looking = looking;
    let mut held = false;
    let standby = (standby_s > 0).then(|| Duration::from_secs(standby_s.min(86400)));
    let mut next_standby = standby.map(|d| Instant::now() + d);
    let mut failures = 0u32;
    let mut retry = Instant::now();
    loop {
        let mut pulse = false;
        // Commands always interrupt the sleep. No health polling is needed
        // while the publisher is intentionally stopped.
        let tick = if held { Duration::from_secs(60) }
            else if is_looking { TICK } else { Duration::from_secs(2) };
        let wait = next_standby.filter(|_| !held && !is_looking)
            .map_or(tick, |t| t.saturating_duration_since(Instant::now()).min(tick));
        match rx.recv_timeout(wait) {
            Ok(Cmd::Stop) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(Cmd::Pulse) => pulse = true,
            Ok(Cmd::Hold(h)) => held = h,
            Ok(Cmd::Mode(l)) => is_looking = l,
            Err(RecvTimeoutError::Timeout) => {}
        }
        if held {
            if let Some(p) = publisher.take() {
                p.stop();
            }
            continue;
        }
        if !pulse && !is_looking && next_standby.is_some_and(|t| Instant::now() >= t) {
            pulse = true;
        }
        if !pulse && Instant::now() >= retry && !publisher.as_ref().is_some_and(|p| p.started()) {
            pulse = true;
        }
        if pulse {
            if let Some(p) = publisher.take() {
                p.stop();
            }
            // A genuine silent gap, so the next start is a rising edge.
            let until = Instant::now() + GAP;
            let mut stop = false;
            while Instant::now() < until {
                match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                    Ok(Cmd::Stop) | Err(RecvTimeoutError::Disconnected) => {
                        stop = true;
                        break;
                    }
                    Ok(Cmd::Hold(h)) => held = h,
                    Ok(Cmd::Mode(l)) => is_looking = l,
                    _ => {}
                }
            }
            if stop {
                break;
            }
            if !held {
                match start(&hashes) {
                    Ok(p) => {
                        publisher = Some(p);
                        failures = 0;
                        retry = Instant::now();
                    }
                    Err(e) => {
                        failures = (failures + 1).min(6);
                        retry = Instant::now() + Duration::from_secs(1 << failures);
                        log::warn!("Bluetooth restart deferred: {e}");
                    }
                }
            }
            next_standby = standby.map(|d| Instant::now() + d);
        }
    }
    if let Some(p) = publisher {
        p.stop();
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// Needs a Bluetooth adapter: `cargo test -p nekodrop-airdrop -- --ignored beacon`.
    /// Windows unloads the Bluetooth components a while after the last COM thread
    /// ends; the second search then crashed the whole engine.
    #[test]
    #[ignore]
    fn the_beacon_starts_again_after_a_search_ended() {
        for _ in 0..2 {
            let b = Beacon::acquire(true);
            assert!(b.on, "{}", b.said);
            drop(b);
            std::thread::sleep(Duration::from_secs(5));
        }
    }
}
