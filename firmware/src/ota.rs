//! Firmware updates over the network.
//!
//! The web server on core 1 receives the app image (`POST /api/update`), checks its header and
//! its SHA-256 while it streams in and hands it over one 4096-byte sector at a time. The scale
//! loop on core 0 owns the flash: it writes each sector into the OTA slot that is not running,
//! and at the end it writes the OTA data entry that makes the bootloader start the new slot,
//! then restarts. Until then the running firmware stays selected, so a broken or aborted
//! upload changes nothing.
//!
//! Unless the update is open (a setting, off by default), the station waits up to a minute
//! for a press of its button before it switches to the new firmware. Opening it needs the
//! button too, so nobody on the network can turn the check off on their own.

use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use critical_section::Mutex;
use embassy_time::{Duration, Timer};

/// One flash sector, the unit the image is handed over and written in.
pub const SECTOR: usize = 4096;
/// How long the station waits for the button.
pub const CONFIRM_MS: u64 = 60_000;
/// How long core 1 waits for core 0 to write one sector.
const SECTOR_TIMEOUT_MS: u64 = 10_000;

/// Where the image goes, found in the partition table at start.
#[derive(Clone, Copy)]
pub struct Layout {
    /// The OTA slot (0 or 1) that is running, and the other one, which takes the update.
    pub running: u8,
    pub target: u8,
    pub target_addr: u32,
    pub target_size: u32,
    pub otadata_addr: u32,
    /// Sequence numbers in the two copies of the OTA data at start.
    pub seqs: [Option<u32>; 2],
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    /// Core 1 streams the image in, core 0 writes it.
    Receiving,
    /// Complete and checked; waiting for the button.
    Confirm,
    /// Core 0 selects the new slot and restarts.
    Activate,
    Failed,
}

impl Phase {
    pub fn as_str(self) -> &'static str {
        match self {
            Phase::Idle => "idle",
            Phase::Receiving => "receiving",
            Phase::Confirm => "confirm",
            Phase::Activate => "restarting",
            Phase::Failed => "failed",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RemoteState {
    Idle,
    Checking,
    Ready,
    Downloading,
    Failed,
}

impl RemoteState {
    pub fn as_str(self) -> &'static str {
        match self {
            RemoteState::Idle => "idle",
            RemoteState::Checking => "checking",
            RemoteState::Ready => "ready",
            RemoteState::Downloading => "downloading",
            RemoteState::Failed => "failed",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RemoteWork {
    Check,
    Install,
}

/// A sector for core 0 to write.
pub struct Job {
    pub addr: u32,
    pub words: Vec<u32>,
}

struct Shared {
    layout: Option<Layout>,
    phase: Phase,
    received: u32,
    total: u32,
    error: Option<&'static str>,
    /// Uptime in ms until which the button confirms the update or opens updates.
    confirm_until: u64,
    open_until: Option<u64>,
    job: Option<Job>,
    job_result: Option<bool>,
    remote_state: RemoteState,
    remote_version: Option<String>,
    remote_error: Option<&'static str>,
    want_check: bool,
    want_install: bool,
}

static SHARED: Mutex<RefCell<Shared>> = Mutex::new(RefCell::new(Shared {
    layout: None,
    phase: Phase::Idle,
    received: 0,
    total: 0,
    error: None,
    confirm_until: 0,
    open_until: None,
    job: None,
    job_result: None,
    remote_state: RemoteState::Idle,
    remote_version: None,
    remote_error: None,
    want_check: false,
    want_install: false,
}));

fn with<R>(f: impl FnOnce(&mut Shared) -> R) -> R {
    critical_section::with(|cs| f(&mut SHARED.borrow_ref_mut(cs)))
}

pub fn now_ms() -> u64 {
    esp_hal::time::Instant::now().duration_since_epoch().as_millis()
}

/// At start, before core 1 runs: where updates go; `None` without OTA partitions.
pub fn init(layout: Option<Layout>) {
    with(|s| s.layout = layout);
}

pub fn layout() -> Option<Layout> {
    with(|s| s.layout)
}

/// What the status shows.
pub struct Snapshot {
    pub available: bool,
    pub running: Option<u8>,
    pub phase: Phase,
    pub received: u32,
    pub total: u32,
    pub error: Option<&'static str>,
    pub confirm_left_s: u32,
    pub open_pending: bool,
    pub remote_state: RemoteState,
    pub remote_version: Option<String>,
    pub remote_error: Option<&'static str>,
}

pub fn snapshot() -> Snapshot {
    let now = now_ms();
    with(|s| Snapshot {
        available: s.layout.is_some(),
        running: s.layout.map(|l| l.running),
        phase: s.phase,
        received: s.received,
        total: s.total,
        error: s.error,
        confirm_left_s: if s.phase == Phase::Confirm { (s.confirm_until.saturating_sub(now) / 1000) as u32 } else { 0 },
        open_pending: s.open_until.is_some_and(|t| t > now),
        remote_state: s.remote_state,
        remote_version: s.remote_version.clone(),
        remote_error: s.remote_error,
    })
}

// ---- core 1: the web server

/// Starts an update of `total` bytes.
pub fn begin(total: usize) -> Result<(), &'static str> {
    with(|s| {
        let Some(layout) = s.layout else {
            return Err("unavailable");
        };
        if matches!(s.phase, Phase::Receiving | Phase::Confirm | Phase::Activate) {
            return Err("busy");
        }
        if total < espota::HEADER_LEN + 32 {
            return Err("too_short");
        }
        if total > layout.target_size as usize {
            return Err("too_large");
        }
        s.phase = Phase::Receiving;
        s.received = 0;
        s.total = total as u32;
        s.error = None;
        s.job = None;
        s.job_result = None;
        Ok(())
    })
}

pub fn progress(received: usize) {
    with(|s| s.received = received as u32);
}

/// Hands sector `index` of the image to core 0 (padded with 0xFF) and waits until it is
/// written and read back.
pub async fn write_sector(index: usize, data: &[u8]) -> bool {
    let Some(layout) = layout() else {
        return false;
    };
    let mut bytes = [0xFFu8; SECTOR];
    bytes[..data.len()].copy_from_slice(data);
    let words = bytes.chunks_exact(4).map(|w| u32::from_le_bytes(w.try_into().unwrap())).collect();
    let addr = layout.target_addr + (index * SECTOR) as u32;
    with(|s| {
        s.job_result = None;
        s.job = Some(Job { addr, words });
    });
    let until = now_ms() + SECTOR_TIMEOUT_MS;
    loop {
        if let Some(ok) = with(|s| s.job_result.take()) {
            return ok;
        }
        if now_ms() > until {
            with(|s| s.job = None);
            return false;
        }
        Timer::after(Duration::from_millis(2)).await;
    }
}

pub fn fail(reason: &'static str) {
    with(|s| {
        s.phase = Phase::Failed;
        s.error = Some(reason);
        s.job = None;
    });
}

/// The image is complete and its hash matches: switch at once if updates are open, else wait
/// for the button. Returns whether the button is needed.
pub fn complete(open: bool) -> bool {
    with(|s| {
        if open {
            s.phase = Phase::Activate;
        } else {
            s.phase = Phase::Confirm;
            s.confirm_until = now_ms() + CONFIRM_MS;
        }
    });
    !open
}

/// Opening updates waits for the button.
pub fn request_open() {
    with(|s| s.open_until = Some(now_ms() + CONFIRM_MS));
}

/// Requests an on-demand check of the published manifest.
pub fn request_check() -> Result<(), &'static str> {
    with(|s| {
        if matches!(s.remote_state, RemoteState::Checking | RemoteState::Downloading)
            || matches!(s.phase, Phase::Receiving | Phase::Confirm | Phase::Activate)
        {
            return Err("busy");
        }
        s.want_check = true;
        s.remote_state = RemoteState::Checking;
        s.remote_error = None;
        Ok(())
    })
}

/// Requests an on-demand download and install of the published app image.
pub fn request_install() -> Result<(), &'static str> {
    with(|s| {
        if s.layout.is_none() {
            return Err("unavailable");
        }
        if matches!(s.remote_state, RemoteState::Checking | RemoteState::Downloading)
            || matches!(s.phase, Phase::Receiving | Phase::Confirm | Phase::Activate)
        {
            return Err("busy");
        }
        s.want_install = true;
        s.remote_state = RemoteState::Downloading;
        s.remote_error = None;
        s.error = None;
        Ok(())
    })
}

pub fn take_remote_work() -> Option<RemoteWork> {
    with(|s| {
        if s.want_install {
            s.want_install = false;
            s.want_check = false;
            Some(RemoteWork::Install)
        } else if s.want_check {
            s.want_check = false;
            Some(RemoteWork::Check)
        } else {
            None
        }
    })
}

pub fn check_ok(version: String) {
    with(|s| {
        s.remote_version = Some(version);
        s.remote_state = RemoteState::Ready;
        s.remote_error = None;
    });
}

pub fn check_fail(reason: &'static str) {
    with(|s| {
        s.remote_state = RemoteState::Failed;
        s.remote_error = Some(reason);
    });
}

pub fn download_fail(reason: &'static str) {
    with(|s| {
        s.remote_state = RemoteState::Failed;
        s.remote_error = Some(reason);
        if s.phase == Phase::Receiving {
            s.phase = Phase::Failed;
            s.error = Some(reason);
            s.job = None;
        }
    });
}

pub fn download_done() {
    with(|s| {
        s.remote_state = RemoteState::Ready;
        s.remote_error = None;
    });
}

// ---- core 0: the scale loop

pub fn phase() -> Phase {
    with(|s| s.phase)
}

pub fn take_job() -> Option<Job> {
    with(|s| s.job.take())
}

pub fn job_done(ok: bool) {
    with(|s| s.job_result = Some(ok));
}

/// The button was pressed while the update waited for it.
pub fn confirm() {
    with(|s| {
        if s.phase == Phase::Confirm {
            s.phase = Phase::Activate;
        }
    });
}

/// The minute for the button is over.
pub fn confirm_expired() -> bool {
    with(|s| s.phase == Phase::Confirm && now_ms() > s.confirm_until)
}

/// A request to open updates waits for the button; clears it once the minute is over.
pub fn open_pending() -> bool {
    let now = now_ms();
    with(|s| match s.open_until {
        Some(t) if t > now => true,
        Some(_) => {
            s.open_until = None;
            false
        }
        None => false,
    })
}

pub fn open_done() {
    with(|s| s.open_until = None);
}
