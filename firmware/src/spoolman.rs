//! Reports to Spoolman (<https://github.com/Donkie/Spoolman>) over plain HTTP, on the second core.
//!
//! A tag laid on the scale goes to `POST /api/v1/tag/scan` with its whole memory; Spoolman
//! decodes the OpenPrintTag data itself, answers with the spool the tag is linked to and
//! shows the scan in a browser paired with the reader `spoolstation`, where the tag can be
//! linked. A write from the web page sends the gross weight to
//! `PUT /api/v1/spool/{id}/measure`; Spoolman takes its own empty spool weight off.
//!
//! "Aus Spoolman übernehmen" on the web page fetches the spool the tag is linked to
//! from `GET /api/v1/spool/{id}` (via `?tag=`) and turns it into OpenPrintTag fields, which
//! the scale loop writes to the tag as a whole.
//!
//! The address comes from the settings (`settings.rs`), either an IPv4 address or a hostname
//! (resolved via DNS), with an optional port. The requests are HTTP/1.0, so no answer comes
//! chunked.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use core::fmt::Write as _;

use embassy_net::dns::DnsQueryType;
use embassy_net::tcp::TcpSocket;
use embassy_net::{IpAddress, IpEndpoint, Ipv4Address, Stack};
use embassy_time::{Duration, Instant, Timer, with_timeout};
use embedded_io_async::Write as _;
use esp_println::print;

use crate::json;
use crate::state::{self, FillResult, Lookup, MeasureRequest, ScanRequest, WriteResult};
use crate::tagdata::{self, TagData};

/// How often the task looks for work from the scale loop.
const POLL_MS: u64 = 250;
const TIMEOUT_S: u64 = 5;
const DNS_TIMEOUT_S: u64 = 4;
/// While the tag on the scale is not linked, Spoolman is asked this often whether it is now.
const RECHECK_S: u64 = 5;
/// A tag read right after start waits this long for the network.
const NETWORK_WAIT_S: u64 = 30;
/// Id the reader reports under; a Spoolman browser pairs with it.
const READER_ID: &str = "spoolstation";
const READER_NAME: &str = "Spoolstation";
/// Room for short answers (`scan` and `measure`).
const ANSWER_MAX: usize = 4096;
/// A whole spool with its filament, vendor, comments and extra fields.
const SPOOL_ANSWER_MAX: usize = 12 * 1024;

macro_rules! line {
    ($($arg:tt)*) => {{
        print!("{}\r\n", format_args!($($arg)*));
    }};
}

/// Parsed HTTP target for Spoolman: host (for the `Host` header and DNS) and port.
#[derive(Clone, PartialEq, Eq)]
pub struct Target {
    pub host: String,
    pub port: u16,
    pub ip: Option<Ipv4Address>,
}

impl Target {
    fn host_header(&self) -> String {
        if self.port == 80 { self.host.clone() } else { format!("{}:{}", self.host, self.port) }
    }
}

/// Where Spoolman listens, if an address is set and valid.
pub fn target() -> Option<Target> {
    crate::settings::spoolman_url().as_deref().and_then(parse_address)
}

/// `http://192.168.1.2:7912`, `http://spoolman.home.lan:7912` or `192.168.1.2`, with or
/// without a trailing slash. HTTPS is rejected cleanly.
pub fn parse_address(url: &str) -> Option<Target> {
    let trimmed = url.trim();
    if trimmed.starts_with("https://") {
        return None;
    }
    let rest = trimmed.strip_prefix("http://").unwrap_or(trimmed).trim_end_matches('/');
    if rest.is_empty() || rest.contains('/') {
        return None;
    }
    let (host, port) = match rest.split_once(':') {
        Some((host, port)) => (host, port.parse::<u16>().ok().filter(|&p| p > 0)?),
        None => (rest, 80),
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
    Some(Target { host: String::from(host), port, ip })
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
                Some(s) => line!("SPOOLMAN: reporting to http://{}", s.host_header()),
                None => line!("SPOOLMAN: no address set, the station leaves Spoolman alone"),
            }
            reported = server.clone();
        }
        let Some(server) = server else {
            let _ = (state::take_scan_request(), state::take_measure_request());
            if let Some(seq) = state::take_fill_ask() {
                state::update(|s| {
                    s.spoolman_fill = Some(FillResult { seq, result: "not_configured", spool_id: None, data: None })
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
                if let Ok(Some((id, _))) = spool_by_tag(stack, &server, &uid, &mut answer).await {
                    line!("SPOOLMAN: tag {} now linked to spool #{}", Hex(&uid), id);
                    state::update(|s| {
                        if s.spoolman.tag == Some(uid) && s.spoolman.lookup == Lookup::Unlinked {
                            s.spoolman.lookup = Lookup::Linked(id);
                        }
                    });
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
        }
        if let Some(measure) = state::take_measure_request() {
            let (result, remaining) =
                if online(stack).await { send_measure(stack, &server, &measure).await } else { ("offline", None) };
            line!("SPOOLMAN: weight {:.0} g: {}", measure.gross, result);
            state::update(|s| {
                s.spoolman.last_measure = Some(WriteResult { seq: measure.seq, result, remaining });
            });
        }
        if let Some(seq) = state::take_fill_ask() {
            let tag = state::snapshot().spoolman.tag;
            let fill = match tag {
                None => Err("no_tag"),
                Some(_) if !online(stack).await => Err("offline"),
                Some(uid) => fetch_spool(stack, &server, uid).await,
            };
            let fill = match fill {
                Ok((id, data)) => {
                    line!("SPOOLMAN: spool #{} fetched for the form", id);
                    FillResult { seq, result: "filled", spool_id: Some(id), data: Some(data) }
                }
                Err(result) => {
                    line!("SPOOLMAN: no spool for the form: {}", result);
                    FillResult { seq, result, spool_id: None, data: None }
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
            ("measured", json::number(json::text(&answer[..len]), "remaining_weight").map(|v| v as f32))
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
    state::update(|s| {
        if s.spoolman.tag == Some(uid) {
            s.spoolman.lookup = Lookup::Linked(spool_id);
        }
    });
    let spool = json::text(&answer[..len]).trim_start().strip_prefix('[').ok_or("no_spool_data")?;
    Ok((spool_id, spool_data(spool).ok_or("no_spool_data")?))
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

/// One request with a JSON body; returns the status and the length of the body start
/// copied to `answer`.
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
    let mut rx = vec![0u8; 1024];
    let mut tx = vec![0u8; 1024];
    let mut socket = TcpSocket::new(stack, &mut rx, &mut tx);
    socket.set_timeout(Some(Duration::from_secs(TIMEOUT_S)));
    socket.connect(endpoint).await.map_err(|_| "no connection")?;
    let mut head = String::new();
    let _ = write!(
        head,
        "{} {} HTTP/1.0\r\nHost: {}\r\nContent-Type: application/json\r\nAccept: application/json\r\nContent-Length: {}\r\n\r\n",
        method,
        path,
        server.host_header(),
        body.len()
    );
    let sent = async {
        socket.write_all(head.as_bytes()).await?;
        socket.write_all(body.as_bytes()).await?;
        socket.flush().await
    };
    sent.await.map_err(|_| "send failed")?;

    // Status line and headers, then as much of the body as fits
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
    let answer = &mut answer[..len];
    let status = answer
        .get(9..12)
        .filter(|_| answer.starts_with(b"HTTP/1."))
        .and_then(|s| core::str::from_utf8(s).ok())
        .and_then(|s| s.parse().ok())
        .ok_or("no HTTP answer")?;
    let start = answer.windows(4).position(|w| w == b"\r\n\r\n").map_or(len, |p| p + 4);
    answer.copy_within(start.., 0);
    Ok((status, len - start))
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
