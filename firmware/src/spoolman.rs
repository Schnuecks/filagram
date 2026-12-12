//! Reports to Spoolman (<https://github.com/Donkie/Spoolman>) over HTTP or HTTPS (TLS 1.3),
//! on the second core.
//!
//! A tag laid on the scale goes to `POST /api/v1/tag/scan` with its whole memory; Spoolman
//! decodes the OpenPrintTag data itself, answers with the spool the tag is linked to and
//! shows the scan in a browser paired with the reader `filagram`, where the tag can be
//! linked. A write from the web page sends the gross weight to
//! `PUT /api/v1/spool/{id}/measure`; Spoolman takes its own empty spool weight off.
//!
//! The form on the web page fetches the spool the tag is linked to (`GET /api/v1/spool?tag=`)
//! or, given a spool number, links the tag to that spool first
//! (`POST /api/v1/spool/{id}/tag`) and fetches it (`GET /api/v1/spool/{id}`). The spool turns
//! into OpenPrintTag fields, which the scale loop writes to the tag as a whole.
//!
//! The address comes from the settings (`settings.rs`), either an IPv4 address or a hostname
//! (resolved via DNS), with optional `http://` or `https://`, port, and reverse-proxy base
//! path. HTTPS uses TLS 1.3 (`embedded-tls`) with SNI and skips CA verification so LAN /
//! homelab certificates work without a root store or RTC clock.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt::Write as _;

use embassy_net::dns::DnsQueryType;
use embassy_net::tcp::TcpSocket;
use embassy_net::{IpAddress, IpEndpoint, Ipv4Address, Stack};
use embassy_time::{Duration, Instant, Timer, with_timeout};
use embedded_io_async::Write as _;
use embedded_tls::{Aes128GcmSha256, TlsConfig, TlsConnection, TlsContext, UnsecureProvider};
use esp_hal::rng::Rng;
use esp_println::print;
use rand_core::{CryptoRng, RngCore};

use crate::json;
use crate::state::{self, FillResult, Lookup, MeasureRequest, ScanRequest, SpoolEntry, WriteResult};
use crate::tagdata::{self, TagData};

/// How often the task looks for work from the scale loop.
const POLL_MS: u64 = 250;
const TIMEOUT_S: u64 = 10;
const DNS_TIMEOUT_S: u64 = 4;
/// TLS 1.3 record buffers (allocated on the heap only for the duration of an HTTPS request).
const TLS_READ_BUF: usize = 16_640;
const TLS_WRITE_BUF: usize = 4_096;
/// While the tag on the scale is not linked, Spoolman is asked this often whether it is now.
const RECHECK_S: u64 = 5;
/// A tag read right after start waits this long for the network.
const NETWORK_WAIT_S: u64 = 30;
/// Id the reader reports under; a Spoolman browser pairs with it.
const READER_ID: &str = "filagram";
const READER_NAME: &str = "Filagram";
/// Room for short answers (`scan` and `measure`).
const ANSWER_MAX: usize = 4096;
/// A whole spool with its filament, vendor, comments and extra fields.
const SPOOL_ANSWER_MAX: usize = 12 * 1024;
/// Spools fetched per request for the list; a spool takes about 1 KiB.
const LIST_PAGE: usize = 10;
const LIST_ANSWER_MAX: usize = 16 * 1024;
/// The list keeps at most this many spools.
const LIST_MAX: usize = 300;

macro_rules! line {
    ($($arg:tt)*) => {{
        print!("{}\r\n", format_args!($($arg)*));
    }};
}

/// Parsed HTTP/HTTPS target for Spoolman: scheme, host (for `Host`/SNI/DNS), port and base path.
#[derive(Clone, PartialEq, Eq)]
pub struct Target {
    pub https: bool,
    pub host: String,
    pub port: u16,
    pub base_path: String,
    pub ip: Option<Ipv4Address>,
}

impl Target {
    fn scheme(&self) -> &'static str {
        if self.https { "https" } else { "http" }
    }

    fn host_header(&self) -> String {
        let default_port = if self.https { 443 } else { 80 };
        if self.port == default_port { self.host.clone() } else { format!("{}:{}", self.host, self.port) }
    }
}

/// Where Spoolman listens, if an address is set and valid.
pub fn target() -> Option<Target> {
    crate::settings::spoolman_url().as_deref().and_then(parse_address)
}

/// Parses `https://spoolman.example.com`, `https://spoolman.local:8443/spoolman`,
/// `http://192.168.1.2:7912` or `192.168.1.2`, with or without a trailing slash.
pub fn parse_address(url: &str) -> Option<Target> {
    let trimmed = url.trim();
    let (https, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        (false, r)
    } else if trimmed.contains("://") {
        return None;
    } else {
        (false, trimmed)
    };
    let (authority, raw_path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, ""),
    };
    let base_path = raw_path.trim_end_matches('/');
    if base_path.bytes().any(|b| b <= 0x20 || b == b'?' || b == b'#') {
        return None;
    }
    if authority.is_empty() {
        return None;
    }
    let default_port = if https { 443 } else { 80 };
    let (host, port) = match authority.split_once(':') {
        Some((host, port)) => (host, port.parse::<u16>().ok().filter(|&p| p > 0)?),
        None => (authority, default_port),
    };
    if host.is_empty()
        || host.len() > 128
        || host.starts_with(['.', '-'])
        || host.ends_with(['.', '-'])
        || !host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        return None;
    }
    let ip = parse_ipv4(host);
    Some(Target { https, host: String::from(host), port, base_path: String::from(base_path), ip })
}

fn parse_ipv4(host: &str) -> Option<Ipv4Address> {
    let mut octets = [0u8; 4];
    let mut parts = host.split('.');
    for o in &mut octets {
        *o = parts.next()?.parse().ok()?;
    }
    if parts.next().is_some() {
        return None;
    }
    Some(Ipv4Address::new(octets[0], octets[1], octets[2], octets[3]))
}

async fn resolve(stack: Stack<'static>, server: &Target) -> Result<IpEndpoint, &'static str> {
    if let Some(ip) = server.ip {
        return Ok(IpEndpoint::new(IpAddress::Ipv4(ip), server.port));
    }
    let addrs = with_timeout(Duration::from_secs(DNS_TIMEOUT_S), stack.dns_query(&server.host, DnsQueryType::A))
        .await
        .map_err(|_| "dns timeout")?
        .map_err(|_| "dns failed")?;
    let first = addrs.first().copied().ok_or("dns empty")?;
    Ok(IpEndpoint::new(first, server.port))
}

#[embassy_executor::task]
pub async fn task(stack: Stack<'static>) {
    let mut last_check = Instant::now();
    let mut reported: Option<Target> = None;
    loop {
        Timer::after(Duration::from_millis(POLL_MS)).await;
        // The address may change on the web page; without one, requests are dropped
        let server = target();
        if server != reported {
            match &server {
                Some(s) => line!("SPOOLMAN: reporting to {}://{}{}", s.scheme(), s.host_header(), s.base_path),
                None => line!("SPOOLMAN: no address set, the station leaves Spoolman alone"),
            }
            reported = server.clone();
        }
        let Some(server) = server else {
            let _ = (state::take_scan_request(), state::take_measure_request());
            if state::take_list_request() {
                state::set_list("not_configured", Some(Vec::new()));
            }
            if let Some(ask) = state::take_fill_ask() {
                state::update(|s| {
                    s.spoolman_fill =
                        Some(FillResult { seq: ask.seq, result: "not_configured", spool_id: None, data: None })
                });
            }
            continue;
        };
        // A tag linked in Spoolman after it was laid on, without a scan that would pop up
        // in a browser each time
        if last_check.elapsed() >= Duration::from_secs(RECHECK_S) {
            last_check = Instant::now();
            let sm = state::snapshot().spoolman;
            if let (Some(uid), Lookup::Unlinked) = (sm.tag, sm.lookup)
                && stack.is_config_up()
            {
                let mut answer = vec![0u8; SPOOL_ANSWER_MAX];
                if let Ok(Some((id, len))) = spool_by_tag(stack, &server, &uid, &mut answer).await {
                    line!("SPOOLMAN: tag {} now linked to spool #{}", Hex(&uid), id);
                    let list = json::text(&answer[..len]).trim_start().strip_prefix('[').unwrap_or("");
                    set_linked(uid, id, list);
                }
            }
        }
        if let Some(scan) = state::take_scan_request() {
            let lookup = if online(stack).await { scan_tag(stack, &server, &scan).await } else { Lookup::Failed };
            line!("SPOOLMAN: tag {}: {}", Hex(&scan.uid), lookup.as_str());
            state::update(|s| {
                if s.spoolman.tag == Some(scan.uid) {
                    s.spoolman.lookup = lookup;
                }
            });
            // The empty spool and what is left, for the weight on the page
            if let Lookup::Linked(_) = lookup {
                let _ = fetch_spool(stack, &server, scan.uid).await;
            }
        }
        if let Some(measure) = state::take_measure_request() {
            let (result, remaining) =
                if online(stack).await { send_measure(stack, &server, &measure).await } else { ("offline", None) };
            line!("SPOOLMAN: weight {:.0} g: {}", measure.gross, result);
            state::update(|s| {
                s.spoolman.last_measure = Some(WriteResult { seq: measure.seq, result, remaining });
            });
        }
        if state::take_list_request() {
            let list = if online(stack).await { load_spools(stack, &server).await } else { Err("offline") };
            match list {
                Ok(spools) => {
                    line!("SPOOLMAN: {} spools in the list", spools.len());
                    state::set_list("ready", Some(spools));
                }
                Err(e) => {
                    line!("SPOOLMAN: spool list failed: {}", e);
                    state::set_list(e, None);
                }
            }
        }
        if let Some(ask) = state::take_fill_ask() {
            let tag = state::snapshot().spoolman.tag;
            let fill = match tag {
                None => Err(("no_tag", None)),
                Some(_) if !online(stack).await => Err(("offline", None)),
                Some(uid) => match ask.spool {
                    None => fetch_spool(stack, &server, uid)
                        .await
                        .map(|(id, data)| ("filled", id, data))
                        .map_err(|e| (e, None)),
                    Some(id) => link_and_fetch(stack, &server, uid, id, ask.take_over).await,
                },
            };
            let fill = match fill {
                Ok((result, id, data)) => {
                    line!("SPOOLMAN: spool #{} fetched for the form ({})", id, result);
                    FillResult { seq: ask.seq, result, spool_id: Some(id), data: Some(data) }
                }
                Err((result, holder)) => {
                    line!("SPOOLMAN: no spool for the form: {}", result);
                    FillResult { seq: ask.seq, result, spool_id: holder, data: None }
                }
            };
            state::update(|s| s.spoolman_fill = Some(fill));
        }
    }
}

/// Waits a while for an address, so a tag read during start is not lost.
async fn online(stack: Stack<'static>) -> bool {
    with_timeout(Duration::from_secs(NETWORK_WAIT_S), stack.wait_config_up()).await.is_ok()
}

/// Reports the tag and returns the spool it is linked to.
async fn scan_tag(stack: Stack<'static>, server: &Target, scan: &ScanRequest) -> Lookup {
    let mut body = String::new();
    let _ = write!(
        body,
        r#"{{"uid":"{}","reader_id":"{}","name":"{}","format":"openprinttag","payload_b64":""#,
        Hex(&scan.uid),
        READER_ID,
        READER_NAME
    );
    base64(&scan.memory, &mut body);
    body.push_str("\"}");
    lookup(stack, server, &scan.uid, &body).await
}

/// Sends the gross weight to the spool of the tag.
async fn send_measure(stack: Stack<'static>, server: &Target, measure: &MeasureRequest) -> (&'static str, Option<f32>) {
    // Ask for the spool each time, without the memory: the tag may have been linked, moved
    // to another spool or its spool deleted since it was laid on
    let mut body = String::new();
    let _ = write!(body, r#"{{"uid":"{}","reader_id":"{}","name":"{}"}}"#, Hex(&measure.uid), READER_ID, READER_NAME);
    let lookup = lookup(stack, server, &measure.uid, &body).await;
    state::update(|s| {
        if s.spoolman.tag == Some(measure.uid) {
            s.spoolman.lookup = lookup;
        }
    });
    let id = match lookup {
        Lookup::Linked(id) => id,
        Lookup::Unlinked => return ("not_linked", None),
        _ => return ("unreachable", None),
    };
    let mut path = String::new();
    let _ = write!(path, "/api/v1/spool/{}/measure", id);
    let mut body = String::new();
    let _ = write!(body, r#"{{"weight":{:.1}}}"#, measure.gross);
    let mut answer = vec![0u8; ANSWER_MAX];
    match request(stack, server, "PUT", &path, &body, &mut answer).await {
        Ok((200..=299, len)) => {
            let remaining = json::number(json::text(&answer[..len]), "remaining_weight").map(|v| v as f32);
            state::update(|s| {
                if s.spoolman.tag == Some(measure.uid) && s.spoolman.lookup == Lookup::Linked(id) {
                    s.spoolman.remaining = remaining;
                }
            });
            ("measured", remaining)
        }
        Ok((status, _)) => {
            line!("SPOOLMAN: measure answered {}", status);
            ("http_error", None)
        }
        Err(e) => {
            line!("SPOOLMAN: measure failed: {}", e);
            ("unreachable", None)
        }
    }
}

/// The spool the tag is linked to, as data for the form.
async fn fetch_spool(stack: Stack<'static>, server: &Target, uid: [u8; 8]) -> Result<(u32, TagData), &'static str> {
    let mut answer = vec![0u8; SPOOL_ANSWER_MAX];
    let (spool_id, len) = spool_by_tag(stack, server, &uid, &mut answer).await?.ok_or("not_linked")?;
    let spool = json::text(&answer[..len]).trim_start().strip_prefix('[').ok_or("no_spool_data")?;
    set_linked(uid, spool_id, spool);
    Ok((spool_id, spool_data(spool).ok_or("no_spool_data")?))
}

/// Links the tag to spool `spool_id` and fetches that spool for the form. A tag that another
/// spool or a filament holds is moved only with `take_over`; otherwise the error is
/// `conflict` with the spool that holds it (`None` for a filament).
async fn link_and_fetch(
    stack: Stack<'static>,
    server: &Target,
    uid: [u8; 8],
    spool_id: u32,
    take_over: bool,
) -> Result<(&'static str, u32, TagData), (&'static str, Option<u32>)> {
    let mut path = String::new();
    let _ = write!(path, "/api/v1/spool/{}/tag", spool_id);
    let mut body = String::new();
    let _ = write!(body, r#"{{"uid":"{}","format":"openprinttag"}}"#, Hex(&uid));
    let mut answer = vec![0u8; ANSWER_MAX];
    let mut moved = false;
    loop {
        match request(stack, server, "POST", &path, &body, &mut answer).await {
            Ok((200..=299, _)) => break,
            Ok((404, _)) => return Err(("no_spool", None)),
            Ok((409, len)) if !moved => {
                // `TagConflictMessage`; a proxy or an older version may wrap it in `detail`
                let answer_text = json::text(&answer[..len]);
                let holder = json::member(answer_text, "detail").filter(|d| d.starts_with('{')).unwrap_or(answer_text);
                let held_by_spool = json::number(holder, "spool_id").map(|id| id as u32);
                let held_by_filament = json::number(holder, "filament_id").map(|id| id as u32);
                if !take_over {
                    return Err(("conflict", held_by_spool));
                }
                let mut unlink = String::new();
                let _ = match (held_by_spool, held_by_filament) {
                    (Some(id), _) => write!(unlink, "/api/v1/spool/{}/tag/{}", id, Hex(&uid)),
                    (None, Some(id)) => write!(unlink, "/api/v1/filament/{}/tag/{}", id, Hex(&uid)),
                    (None, None) => return Err(("http_error", None)),
                };
                match request(stack, server, "DELETE", &unlink, "", &mut answer).await {
                    Ok((200..=299 | 404, _)) => {
                        line!("SPOOLMAN: tag {} taken off {}", Hex(&uid), unlink);
                        moved = true;
                    }
                    Ok((status, _)) => {
                        line!("SPOOLMAN: unlinking tag {} answered {}", Hex(&uid), status);
                        return Err(("http_error", None));
                    }
                    Err(e) => {
                        line!("SPOOLMAN: unlinking tag {} failed: {}", Hex(&uid), e);
                        return Err(("unreachable", None));
                    }
                }
            }
            Ok((status, _)) => {
                line!("SPOOLMAN: linking tag {} to spool #{} answered {}", Hex(&uid), spool_id, status);
                return Err(("http_error", None));
            }
            Err(e) => {
                line!("SPOOLMAN: linking tag {} failed: {}", Hex(&uid), e);
                return Err(("unreachable", None));
            }
        }
    }
    drop(answer);
    line!("SPOOLMAN: tag {} linked to spool #{}", Hex(&uid), spool_id);

    let mut path = String::new();
    let _ = write!(path, "/api/v1/spool/{}", spool_id);
    let mut answer = vec![0u8; SPOOL_ANSWER_MAX];
    let len = match request(stack, server, "GET", &path, "", &mut answer).await {
        Ok((200..=299, len)) => len,
        Ok((status, _)) => {
            line!("SPOOLMAN: spool #{} answered {}", spool_id, status);
            return Err(("http_error", None));
        }
        Err(e) => {
            line!("SPOOLMAN: spool #{} failed: {}", spool_id, e);
            return Err(("unreachable", None));
        }
    };
    let spool = json::text(&answer[..len]);
    set_linked(uid, spool_id, spool);
    let data = spool_data(spool).ok_or(("no_spool_data", None))?;
    Ok(("linked", spool_id, data))
}

/// The spool a tag is linked to, from `GET /api/v1/spool?tag=`: its id and the length of
/// the answer, a list with the spool first, in `answer`. `None` if the tag is not linked.
async fn spool_by_tag(
    stack: Stack<'static>,
    server: &Target,
    uid: &[u8; 8],
    answer: &mut [u8],
) -> Result<Option<(u32, usize)>, &'static str> {
    let mut path = String::new();
    let _ = write!(path, "/api/v1/spool?tag={}", Hex(uid));
    let len = match request(stack, server, "GET", &path, "", answer).await {
        Ok((200..=299, len)) => len,
        Ok((status, _)) => {
            line!("SPOOLMAN: spool for tag {} answered {}", Hex(uid), status);
            return Err("http_error");
        }
        Err(e) => {
            line!("SPOOLMAN: spool for tag {} failed: {}", Hex(uid), e);
            return Err("unreachable");
        }
    };
    let list = json::text(&answer[..len]).trim_start().strip_prefix('[').ok_or("no_spool_data")?;
    if list.trim_start().starts_with(']') {
        return Ok(None);
    }
    let id = json::number(list, "id").ok_or("no_spool_data")?;
    Ok(Some((id as u32, len)))
}

/// All spools that are not archived, a page at a time, with just what the choice shows.
async fn load_spools(stack: Stack<'static>, server: &Target) -> Result<Vec<SpoolEntry>, &'static str> {
    let mut spools = Vec::new();
    let mut answer = vec![0u8; LIST_ANSWER_MAX];
    let mut path = String::new();
    while spools.len() < LIST_MAX {
        path.clear();
        let _ = write!(path, "/api/v1/spool?sort=id:asc&limit={}&offset={}", LIST_PAGE, spools.len());
        let len = match request(stack, server, "GET", &path, "", &mut answer).await {
            Ok((200..=299, len)) => len,
            Ok((status, _)) => {
                line!("SPOOLMAN: spool list answered {}", status);
                return Err("http_error");
            }
            Err(e) => {
                line!("SPOOLMAN: spool list failed: {}", e);
                return Err("unreachable");
            }
        };
        // A page cut off at the end of the buffer still gives its complete spools; the next
        // page starts after them
        let (items, ended) = json::array_items(json::text(&answer[..len])).ok_or("no_spool_data")?;
        if items.is_empty() {
            if ended {
                break;
            }
            return Err("no_spool_data");
        }
        let count = items.len();
        spools.extend(items.into_iter().filter_map(spool_entry));
        if ended && count < LIST_PAGE {
            break;
        }
    }
    Ok(spools)
}

fn spool_entry(spool: &str) -> Option<SpoolEntry> {
    let id = json::number(spool, "id")? as u32;
    let filament = json::member(spool, "filament").unwrap_or("{}");
    let vendor = json::member(filament, "vendor").filter(|v| v.starts_with('{'));
    Some(SpoolEntry {
        id,
        vendor: vendor.and_then(|v| json::string(v, "name")),
        name: json::string(filament, "name"),
        material: json::string(filament, "material"),
        color: json::string(filament, "color_hex"),
        remaining: json::number(spool, "remaining_weight").filter(|g| g.is_finite()).map(|g| g as f32),
    })
}

/// Notes that the tag on the scale is linked to spool `id`, with that spool's empty weight
/// and what is left from its JSON (empty if unknown).
fn set_linked(uid: [u8; 8], id: u32, spool: &str) {
    let data = spool_data(spool);
    let empty = data.as_ref().and_then(|d| d.empty_g).map(|g| g as f32);
    let remaining = json::number(spool, "remaining_weight").filter(|g| g.is_finite()).map(|g| g as f32);
    state::update(|s| {
        if s.spoolman.tag == Some(uid) {
            s.spoolman.lookup = Lookup::Linked(id);
            s.spoolman.empty = empty;
            s.spoolman.remaining = remaining;
        }
    });
}

/// What a Spoolman spool says for the tag: filament and vendor, the spool's own weights
/// over the filament's, and the used weight as consumed weight.
pub fn spool_data(spool: &str) -> Option<TagData> {
    let filament = json::member(spool, "filament")?;
    let vendor = json::member(filament, "vendor").filter(|v| v.starts_with('{'));
    let positive = |v: Option<f64>| v.filter(|v| v.is_finite() && *v > 0.0);
    let material = json::string(filament, "material");
    Some(TagData {
        brand: vendor.and_then(|v| json::string(v, "name")),
        material_name: json::string(filament, "name"),
        // As the type the tag knows, so the form can show it
        material_type: material
            .as_deref()
            .and_then(tagdata::material_type)
            .and_then(|t| t.name)
            .map(String::from)
            .or(material),
        color: json::string(filament, "color_hex").map(|c| {
            let c = c.trim_start_matches('#');
            let mut out = String::from("#");
            out.push_str(&c.to_ascii_lowercase());
            out
        }),
        full_g: positive(json::number(spool, "initial_weight")).or(positive(json::number(filament, "weight"))),
        empty_g: json::number(spool, "spool_weight")
            .or_else(|| json::number(filament, "spool_weight"))
            .filter(|w| w.is_finite() && *w >= 0.0),
        consumed_g: json::number(spool, "used_weight").filter(|w| w.is_finite() && *w >= 0.0),
        density: positive(json::number(filament, "density")),
        diameter_mm: positive(json::number(filament, "diameter")),
        print_temp: positive(json::number(filament, "settings_extruder_temp")),
        bed_temp: positive(json::number(filament, "settings_bed_temp")),
    })
}

async fn lookup(stack: Stack<'static>, server: &Target, uid: &[u8; 8], body: &str) -> Lookup {
    let mut answer = vec![0u8; ANSWER_MAX];
    match request(stack, server, "POST", "/api/v1/tag/scan", body, &mut answer).await {
        Ok((200..=299, len)) => match json::member(json::text(&answer[..len]), "matched_spool_id") {
            Some("null") => Lookup::Unlinked,
            Some(id) => id.parse().map(Lookup::Linked).unwrap_or(Lookup::Failed),
            None => {
                line!("SPOOLMAN: scan of {} without matched_spool_id", Hex(uid));
                Lookup::Failed
            }
        },
        Ok((status, _)) => {
            line!("SPOOLMAN: scan answered {}", status);
            Lookup::Failed
        }
        Err(e) => {
            line!("SPOOLMAN: scan failed: {}", e);
            Lookup::Failed
        }
    }
}

/// Hardware TRNG adapter for `embedded-tls` (`rand_core 0.6`).
struct EspRng(Rng);

impl RngCore for EspRng {
    fn next_u32(&mut self) -> u32 {
        self.0.random()
    }

    fn next_u64(&mut self) -> u64 {
        (u64::from(self.0.random()) << 32) | u64::from(self.0.random())
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        for chunk in dest.chunks_mut(4) {
            let bytes = self.0.random().to_le_bytes();
            chunk.copy_from_slice(&bytes[..chunk.len()]);
        }
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), rand_core::Error> {
        self.fill_bytes(dest);
        Ok(())
    }
}

impl CryptoRng for EspRng {}

/// One HTTP or HTTPS (TLS 1.3) request with a JSON body; returns the status and the length
/// of the response body copied to the start of `answer`.
async fn request(
    stack: Stack<'static>,
    server: &Target,
    method: &str,
    path: &str,
    body: &str,
    answer: &mut [u8],
) -> Result<(u16, usize), &'static str> {
    let endpoint = resolve(stack, server).await?;
    // On the heap: buffers inside the future overflowed the stack of the second core
    let mut rx = vec![0u8; 2048];
    let mut tx = vec![0u8; 2048];
    let mut socket = TcpSocket::new(stack, &mut rx, &mut tx);
    socket.set_timeout(Some(Duration::from_secs(TIMEOUT_S)));
    socket.connect(endpoint).await.map_err(|_| "no connection")?;
    let mut head = String::new();
    let _ = write!(
        head,
        "{} {}{} HTTP/1.0\r\nHost: {}\r\nContent-Type: application/json\r\nAccept: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
        method,
        server.base_path,
        path,
        server.host_header(),
        body.len()
    );

    let len = if server.https {
        request_tls(socket, server, head.as_bytes(), body.as_bytes(), answer).await?
    } else {
        request_plain(socket, head.as_bytes(), body.as_bytes(), answer).await?
    };

    let answer = &mut answer[..len];
    let status = answer
        .get(9..12)
        .filter(|_| answer.starts_with(b"HTTP/1."))
        .and_then(|s| core::str::from_utf8(s).ok())
        .and_then(|s| s.parse().ok())
        .ok_or("no HTTP answer")?;
    let start = answer.windows(4).position(|w| w == b"\r\n\r\n").map_or(len, |p| p + 4);
    let chunked = is_chunked(&answer[..start]);
    answer.copy_within(start.., 0);
    let body_len = len - start;
    let body_len = if chunked { dechunk_in_place(&mut answer[..body_len]) } else { body_len };
    Ok((status, body_len))
}

async fn request_plain(
    mut socket: TcpSocket<'_>,
    head: &[u8],
    body: &[u8],
    answer: &mut [u8],
) -> Result<usize, &'static str> {
    let sent = async {
        socket.write_all(head).await?;
        socket.write_all(body).await?;
        socket.flush().await
    };
    sent.await.map_err(|_| "send failed")?;

    let mut len = 0;
    while len < answer.len() {
        match socket.read(&mut answer[len..]).await {
            Ok(0) => break,
            Ok(n) => len += n,
            Err(_) => break,
        }
    }
    socket.abort();
    let _ = socket.flush().await;
    Ok(len)
}

async fn request_tls(
    socket: TcpSocket<'_>,
    server: &Target,
    head: &[u8],
    body: &[u8],
    answer: &mut [u8],
) -> Result<usize, &'static str> {
    let mut read_buf = vec![0u8; TLS_READ_BUF];
    let mut write_buf = vec![0u8; TLS_WRITE_BUF];
    let mut config = TlsConfig::new().enable_rsa_signatures().with_alpn(&[b"http/1.1"]);
    // RFC 6066 forbids literal IP addresses in SNI; send SNI for hostnames so reverse proxies route cleanly
    if server.ip.is_none() {
        config = config.with_server_name(&server.host);
    }
    let mut tls = TlsConnection::new(socket, &mut read_buf, &mut write_buf);
    with_timeout(
        Duration::from_secs(TIMEOUT_S),
        tls.open(TlsContext::new(&config, UnsecureProvider::new::<Aes128GcmSha256>(EspRng(Rng::new())))),
    )
    .await
    .map_err(|_| "tls timeout")?
    .map_err(|_| "tls handshake failed")?;

    for slice in [head, body] {
        let mut rem = slice;
        while !rem.is_empty() {
            let n = tls.write(rem).await.map_err(|_| "tls send failed")?;
            if n == 0 {
                return Err("tls send failed");
            }
            rem = &rem[n..];
        }
    }
    tls.flush().await.map_err(|_| "tls send failed")?;

    let mut len = 0;
    while len < answer.len() {
        match tls.read(&mut answer[len..]).await {
            Ok(0) => break,
            Ok(n) => len += n,
            Err(_) => break,
        }
    }
    if let Ok(mut socket) = tls.close().await {
        socket.abort();
        let _ = socket.flush().await;
    }
    Ok(len)
}

fn is_chunked(head: &[u8]) -> bool {
    json::text(head).split("\r\n").skip(1).any(|line| {
        let Some((name, val)) = line.split_once(':') else { return false };
        name.trim().eq_ignore_ascii_case("transfer-encoding")
            && val.split(',').any(|part| part.trim().eq_ignore_ascii_case("chunked"))
    })
}

/// Decodes HTTP/1.1 chunked transfer encoding in place (for reverse proxies that chunk even on HTTP/1.0).
fn dechunk_in_place(buf: &mut [u8]) -> usize {
    let mut read = 0;
    let mut write = 0;
    while read < buf.len() {
        let Some(crlf) = buf[read..].windows(2).position(|w| w == b"\r\n") else { break };
        let size_str = json::text(&buf[read..read + crlf]);
        let hex = size_str.split(';').next().unwrap_or("").trim();
        let Ok(chunk_len) = usize::from_str_radix(hex, 16) else { break };
        read += crlf + 2;
        if chunk_len == 0 {
            break;
        }
        let avail = chunk_len.min(buf.len().saturating_sub(read));
        buf.copy_within(read..read + avail, write);
        write += avail;
        read += avail;
        if buf.get(read..read + 2) == Some(b"\r\n") {
            read += 2;
        }
    }
    write
}

/// Standard base64 with padding.
pub fn base64(data: &[u8], out: &mut String) {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[(n >> (18 - 6 * i)) as usize & 63] as char);
            } else {
                out.push('=');
            }
        }
    }
}

/// Bytes as upper case hex, as Spoolman stores tag UIDs.
struct Hex<'a>(&'a [u8]);

impl core::fmt::Display for Hex<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        for b in self.0 {
            write!(f, "{:02X}", b)?;
        }
        Ok(())
    }
}
