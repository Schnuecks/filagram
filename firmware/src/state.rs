//! What the scale loop measures and the web server shows; shared between the two cores.

use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};

use critical_section::Mutex;

use crate::tagdata::TagData;

/// Weights in grams.
#[derive(Clone, Default)]
pub struct Status {
    /// Weight on the scale, `None` until the first reading.
    pub weight: Option<f32>,
    /// Spread of the last reading, lowest to highest sample.
    pub spread: f32,
    /// The weight stayed within 1 g for 3 s: no hand on the spool any more.
    pub settled: bool,
    /// The scale unit was found and its last reading worked.
    pub scale_ready: bool,
    pub nfc_ready: bool,
    /// UID of the tag on the scale, `E0` first.
    pub tag_uid: Option<[u8; 8]>,
    /// Data of the spool on the scale, if its tag carries OpenPrintTag data.
    pub spool: Option<Spool>,
    /// Address the station got over DHCP.
    pub ip: Option<[u8; 4]>,
    /// Seconds since start.
    pub uptime_s: u32,
    /// Last attempt since start to set the zero: uptime then, and `stored`, `flash_failed`
    /// (set, but gone after a restart) or why the zero stayed.
    pub last_tare: Option<(u32, &'static str)>,
    /// Last scale calibration from the web page (`remaining` holds the resulting counts/g).
    pub last_calibrate: Option<WriteResult>,
    /// Last attempt to write the weight to the tag.
    pub last_write: Option<WriteResult>,
    /// Last attempt to write the whole tag from the form.
    pub last_program: Option<WriteResult>,
    /// Last request for the form data from Spoolman.
    pub spoolman_fill: Option<FillResult>,
    pub spoolman: SpoolmanStatus,
}

/// The spool on the scale as Spoolman knows it.
#[derive(Clone, Copy, Default)]
pub struct SpoolmanStatus {
    /// A Spoolman address is configured.
    pub configured: bool,
    /// The tag the lookup belongs to.
    pub tag: Option<[u8; 8]>,
    pub lookup: Lookup,
    /// Empty spool weight and filament left of the linked spool, as Spoolman has them.
    pub empty: Option<f32>,
    pub remaining: Option<f32>,
    /// Last weight sent with a write; `seq` is the one of the write it belongs to.
    pub last_measure: Option<WriteResult>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Lookup {
    /// No tag, or Spoolman not asked yet.
    #[default]
    None,
    Pending,
    /// The tag is linked to this spool.
    Linked(u32),
    /// Spoolman knows no spool for the tag.
    Unlinked,
    /// Spoolman did not answer as expected.
    Failed,
}

impl Lookup {
    pub fn as_str(self) -> &'static str {
        match self {
            Lookup::None => "none",
            Lookup::Pending => "pending",
            Lookup::Linked(_) => "linked",
            Lookup::Unlinked => "unlinked",
            Lookup::Failed => "failed",
        }
    }
}

/// A tag for Spoolman to look up, with its memory for the server-side decoder.
pub struct ScanRequest {
    pub uid: [u8; 8],
    pub memory: Vec<u8>,
}

/// A gross weight for Spoolman, for the spool of a tag.
pub struct MeasureRequest {
    pub seq: u32,
    pub uid: [u8; 8],
    pub gross: f32,
}

/// The form on the web page for the tag on the scale; the scale loop writes it.
pub struct ProgramRequest {
    pub seq: u32,
    pub uid: [u8; 8],
    pub data: TagData,
    /// The tag still belongs to the same filament: change what the form says and keep the
    /// rest. Otherwise the tag is written anew.
    pub keep: bool,
}

/// The Spoolman spool of the tag on the scale, as data for the form.
#[derive(Clone)]
pub struct FillResult {
    pub seq: u32,
    /// `filled`, `linked` (the tag was linked to the spool just now), `pending`, or why there
    /// is nothing; `conflict` when another spool (`spool_id`) or a filament holds the tag.
    pub result: &'static str,
    pub spool_id: Option<u32>,
    pub data: Option<TagData>,
}

/// Outcome of writing the remaining filament to the tag, programming a tag or calibrating.
#[derive(Clone, Copy)]
pub struct WriteResult {
    /// Counts the attempts since start, so the page can tell a new result from the last one.
    pub seq: u32,
    /// `written` / `calibrated`, or why nothing was done; the page words it.
    pub result: &'static str,
    /// Filament the tag holds now (or calibrated counts/g).
    pub remaining: Option<f32>,
}

/// What the station knows about the spool on the scale.
#[derive(Clone, Default)]
pub struct Spool {
    pub brand: Option<String>,
    pub material_name: Option<String>,
    pub material_type: Option<String>,
    /// `#rrggbb` or `#rrggbbaa`.
    pub color: Option<String>,
    /// Empty spool; the filament is what the scale shows beyond it.
    pub container: Option<f32>,
    /// Where the empty spool weight comes from.
    pub container_source: ContainerSource,
    /// Lowest and highest empty spool weight in the table for this brand and size.
    pub container_range: Option<(f32, f32)>,
    /// Filament on a full spool.
    pub full: Option<f32>,
    /// Filament left according to the tag (full weight minus consumed weight).
    pub tag_remaining: Option<f32>,
    pub print_temp: Option<f32>,
    pub bed_temp: Option<f32>,
    pub density: Option<f32>,
    pub diameter_mm: Option<f32>,
    /// Tag declares `write_protection` other than `no` (main section cannot be overwritten).
    pub write_protected: bool,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum ContainerSource {
    #[default]
    Unknown,
    /// `empty_container_weight` on the tag.
    Tag,
    /// Looked up in the empty spool table by brand and nominal weight.
    Table,
}

impl ContainerSource {
    pub fn as_str(self) -> &'static str {
        match self {
            ContainerSource::Unknown => "unknown",
            ContainerSource::Tag => "tag",
            ContainerSource::Table => "table",
        }
    }
}

impl Spool {
    /// Filament on the scale for a gross weight, or `None` without an empty spool weight.
    pub fn filament(&self, weight: f32) -> Option<f32> {
        self.container.map(|c| weight - c)
    }
}

pub static STATUS: Mutex<RefCell<Status>> = Mutex::new(RefCell::new(Status {
    weight: None,
    spread: 0.0,
    settled: false,
    scale_ready: false,
    nfc_ready: false,
    tag_uid: None,
    spool: None,
    ip: None,
    uptime_s: 0,
    last_tare: None,
    last_calibrate: None,
    last_write: None,
    last_program: None,
    spoolman_fill: None,
    spoolman: SpoolmanStatus {
        configured: false,
        tag: None,
        lookup: Lookup::None,
        empty: None,
        remaining: None,
        last_measure: None,
    },
}));

/// Set by the scale loop, taken by the Spoolman task on the other core.
static SCAN_REQUEST: Mutex<RefCell<Option<ScanRequest>>> = Mutex::new(RefCell::new(None));
static MEASURE_REQUEST: Mutex<RefCell<Option<MeasureRequest>>> = Mutex::new(RefCell::new(None));

/// Replaces a scan not sent yet; `None` drops it, for a tag taken away.
pub fn request_scan(scan: Option<ScanRequest>) {
    critical_section::with(|cs| *SCAN_REQUEST.borrow_ref_mut(cs) = scan);
}

pub fn take_scan_request() -> Option<ScanRequest> {
    critical_section::with(|cs| SCAN_REQUEST.borrow_ref_mut(cs).take())
}

pub fn request_measure(measure: MeasureRequest) {
    critical_section::with(|cs| *MEASURE_REQUEST.borrow_ref_mut(cs) = Some(measure));
}

pub fn take_measure_request() -> Option<MeasureRequest> {
    critical_section::with(|cs| MEASURE_REQUEST.borrow_ref_mut(cs).take())
}

/// Number of the last request from the web page to write the tag.
static PROGRAM_SEQ: AtomicU32 = AtomicU32::new(0);
/// Set by the web server, taken by the scale loop.
static PROGRAM_REQUEST: Mutex<RefCell<Option<ProgramRequest>>> = Mutex::new(RefCell::new(None));

/// Asks for the tag on the scale to be written with `data`; the result shows as pending
/// until the scale loop is done. `confirmed` is the tag the user agreed to write, so another
/// one laid down since then stays as it is.
pub fn request_tag_write(data: TagData, confirmed: Option<[u8; 8]>, keep: bool) {
    let seq = PROGRAM_SEQ.fetch_add(1, Ordering::Relaxed) + 1;
    critical_section::with(|cs| {
        let mut status = STATUS.borrow_ref_mut(cs);
        let result = match status.tag_uid {
            Some(uid) if confirmed.is_some_and(|c| c != uid) => "other_tag",
            Some(uid) => {
                *PROGRAM_REQUEST.borrow_ref_mut(cs) = Some(ProgramRequest { seq, uid, data, keep });
                "pending"
            }
            None => "no_tag",
        };
        status.last_program = Some(WriteResult { seq, result, remaining: None });
    });
}

pub fn take_program_request() -> Option<ProgramRequest> {
    critical_section::with(|cs| PROGRAM_REQUEST.borrow_ref_mut(cs).take())
}

static CALIBRATE_SEQ: AtomicU32 = AtomicU32::new(0);
static CALIBRATE_REQUEST: Mutex<RefCell<Option<(u32, f32)>>> = Mutex::new(RefCell::new(None));

/// Asks the scale loop to calibrate with a known reference weight in grams.
pub fn request_calibrate(grams: f32) {
    let seq = CALIBRATE_SEQ.fetch_add(1, Ordering::Relaxed) + 1;
    critical_section::with(|cs| {
        *CALIBRATE_REQUEST.borrow_ref_mut(cs) = Some((seq, grams));
        STATUS.borrow_ref_mut(cs).last_calibrate = Some(WriteResult { seq, result: "pending", remaining: None });
    });
}

pub fn take_calibrate_request() -> Option<(u32, f32)> {
    critical_section::with(|cs| CALIBRATE_REQUEST.borrow_ref_mut(cs).take())
}

static FILL_SEQ: AtomicU32 = AtomicU32::new(0);
/// Set by the web server, taken by the Spoolman task.
static FILL_ASKED: Mutex<RefCell<Option<FillAsk>>> = Mutex::new(RefCell::new(None));

/// What the web page asks Spoolman for.
#[derive(Clone, Copy)]
pub struct FillAsk {
    pub seq: u32,
    /// Link the tag on the scale to this spool first; `None` takes the spool it is linked to.
    pub spool: Option<u32>,
    /// Take the tag off the spool or filament that holds it, if that is not `spool`.
    pub take_over: bool,
}

/// One spool of the Spoolman list for the form, with just what the choice shows.
#[derive(Clone)]
pub struct SpoolEntry {
    pub id: u32,
    pub vendor: Option<String>,
    pub name: Option<String>,
    pub material: Option<String>,
    /// `rrggbb` as Spoolman has it.
    pub color: Option<String>,
    pub remaining: Option<f32>,
}

/// The spools in Spoolman (without archived ones) for the choice on the form.
pub struct SpoolList {
    /// `none`, `loading`, `ready`, or why loading failed.
    pub state: &'static str,
    pub spools: Vec<SpoolEntry>,
}

pub static SPOOL_LIST: Mutex<RefCell<SpoolList>> =
    Mutex::new(RefCell::new(SpoolList { state: "none", spools: Vec::new() }));
static LIST_ASKED: AtomicBool = AtomicBool::new(false);

/// Asks the Spoolman task to load the spool list.
pub fn request_list() {
    critical_section::with(|cs| SPOOL_LIST.borrow_ref_mut(cs).state = "loading");
    LIST_ASKED.store(true, Ordering::Relaxed);
}

pub fn take_list_request() -> bool {
    LIST_ASKED.swap(false, Ordering::Relaxed)
}

pub fn set_list(state: &'static str, spools: Option<Vec<SpoolEntry>>) {
    critical_section::with(|cs| {
        let mut list = SPOOL_LIST.borrow_ref_mut(cs);
        list.state = state;
        if let Some(spools) = spools {
            list.spools = spools;
        }
    });
}

/// Asks the Spoolman task for the spool of the tag on the scale, linking it first to `spool`.
pub fn request_fill(spool: Option<u32>, take_over: bool) {
    let seq = FILL_SEQ.fetch_add(1, Ordering::Relaxed) + 1;
    critical_section::with(|cs| {
        *FILL_ASKED.borrow_ref_mut(cs) = Some(FillAsk { seq, spool, take_over });
        STATUS.borrow_ref_mut(cs).spoolman_fill =
            Some(FillResult { seq, result: "pending", spool_id: None, data: None });
    });
}

pub fn take_fill_ask() -> Option<FillAsk> {
    critical_section::with(|cs| FILL_ASKED.borrow_ref_mut(cs).take())
}

/// Set by the web page, taken by the scale loop.
static TARE_REQUEST: AtomicBool = AtomicBool::new(false);

pub fn request_tare() {
    TARE_REQUEST.store(true, Ordering::Relaxed);
}

/// True once per request.
pub fn take_tare_request() -> bool {
    TARE_REQUEST.swap(false, Ordering::Relaxed)
}

/// Set by the web page, taken by the scale loop: 0 none, 1 tag and Spoolman, 2 Spoolman only.
static WRITE_REQUEST: AtomicU8 = AtomicU8::new(0);

/// Asks for the weight to be saved; `tag` false leaves the tag alone and sends it to
/// Spoolman only.
pub fn request_write(tag: bool) {
    WRITE_REQUEST.store(if tag { 1 } else { 2 }, Ordering::Relaxed);
}

/// Once per request: whether the tag is to be written too.
pub fn take_write_request() -> Option<bool> {
    match WRITE_REQUEST.swap(0, Ordering::Relaxed) {
        0 => None,
        n => Some(n == 1),
    }
}

pub fn update(f: impl FnOnce(&mut Status)) {
    critical_section::with(|cs| f(&mut STATUS.borrow_ref_mut(cs)));
}

/// The station's address, without copying the whole status.
pub fn ip() -> Option<[u8; 4]> {
    critical_section::with(|cs| STATUS.borrow_ref(cs).ip)
}

pub fn snapshot() -> Status {
    critical_section::with(|cs| STATUS.borrow_ref(cs).clone())
}

/// Cooperative core-1 parking handshake for SPI flash writes on core 0.
///
/// `FlashStorage::multicore_auto_park()` stalls core 1 via hardware registers, which can
/// deadlock under `esp-rtos` if core 1 is stalled while holding a scheduler/critical-section
/// lock (`esp-rs/esp-hal#6438`). Instead, core 1 parks itself cleanly in IRAM with only its
/// local interrupts masked (no global spinlock held) while core 0 writes flash.
static SECOND_CORE_PARK_READY: AtomicBool = AtomicBool::new(false);
static FLASH_PARK_REQ: AtomicBool = AtomicBool::new(false);
static FLASH_PARK_ACK: AtomicBool = AtomicBool::new(false);

#[inline(always)]
pub fn mark_second_core_park_ready() {
    SECOND_CORE_PARK_READY.store(true, Ordering::Release);
}

#[inline(always)]
pub fn second_core_park_ready() -> bool {
    SECOND_CORE_PARK_READY.load(Ordering::Acquire)
}

#[inline(always)]
pub fn flash_park_requested() -> bool {
    FLASH_PARK_REQ.load(Ordering::Acquire)
}

#[inline(always)]
pub fn request_flash_park() {
    FLASH_PARK_REQ.store(true, Ordering::Release);
    while !FLASH_PARK_ACK.load(Ordering::Acquire) {
        core::hint::spin_loop();
    }
}

#[inline(always)]
pub fn release_flash_park() {
    FLASH_PARK_REQ.store(false, Ordering::Release);
    while FLASH_PARK_ACK.load(Ordering::Acquire) {
        core::hint::spin_loop();
    }
}

/// Spins in IRAM with all maskable interrupts disabled on the calling core until core 0
/// releases the flash park request. Touches only DRAM atomics and holds no shared lock.
#[esp_hal::ram]
pub fn park_this_core_in_ram() {
    let prev_ps: u32;
    // SAFETY: `rsil` saves PS and sets INTLEVEL=5 (all maskable interrupts on ESP32-S3,
    // matching `esp-sync`) on this core only; `wsr.ps` + `rsync` restores the exact
    // previous PS before returning. Omitting `nomem` keeps both `asm!` blocks as compiler
    // memory fences around the atomic handshake.
    unsafe {
        core::arch::asm!(
            "rsil {0}, 5",
            out(reg) prev_ps,
            options(nostack),
        );
    }
    FLASH_PARK_ACK.store(true, Ordering::Release);
    while FLASH_PARK_REQ.load(Ordering::Acquire) {
        core::hint::spin_loop();
    }
    FLASH_PARK_ACK.store(false, Ordering::Release);
    unsafe {
        core::arch::asm!(
            "wsr.ps {0}",
            "rsync",
            in(reg) prev_ps,
            options(nostack),
        );
    }
}
