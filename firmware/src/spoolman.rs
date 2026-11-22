//! Reports to Spoolman (<https://github.com/Donkie/Spoolman>) over plain HTTP, on the second core.
//!
//! A tag laid on the scale goes to `POST /api/v1/tag/scan` with its whole memory; Spoolman
//! decodes the OpenPrintTag data itself, answers with the spool the tag is linked to and
//! shows the scan in a browser paired with the reader `spoolstation`, where the tag can be
//! linked. A write from the web page sends the gross weight to
//! `PUT /api/v1/spool/{id}/measure`; Spoolman takes its own empty spool weight off.
//!
//! "Tag aus Spoolman beschreiben" on the web page fetches the spool the tag is linked to
//! from `GET /api/v1/spool/{id}` and turns it into OpenPrintTag fields, which the scale loop
//! writes to the tag as a whole.
//!
//! The address comes from `spoolman=` in `wifi.conf`, an IP address with an optional port.
//! The requests are HTTP/1.0, so no answer comes chunked.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt::Write as _;

use embassy_net::tcp::TcpSocket;
use embassy_net::{IpAddress, IpEndpoint, Ipv4Address, Stack};
use embassy_time::{Duration, Instant, Timer, with_timeout};
use embedded_io_async::Write as _;
use esp_println::print;
use openprinttag::{AUX_FIELDS, Field, FieldValue, MAIN_FIELDS};

use crate::json;
use crate::state::{self, Lookup, MeasureRequest, ProgramRequest, ScanRequest, WriteResult};

/// How often the task looks for work from the scale loop.
const POLL_MS: u64 = 250;
const TIMEOUT_S: u64 = 5;
/// While the tag on the scale is not linked, Spoolman is asked this often whether it is now.
const RECHECK_S: u64 = 5;
/// A tag read right after start waits this long for the network.
const NETWORK_WAIT_S: u64 = 30;
/// Id the reader reports under; a Spoolman browser pairs with it.
const READER_ID: &str = "spoolstation";
const READER_NAME: &str = "Spoolstation";
/// Room for the start of an answer; the fields the station reads come early.
const ANSWER_MAX: usize = 2048;
/// A whole spool with its filament and vendor.
const SPOOL_ANSWER_MAX: usize = 4096;

macro_rules! line {
    ($($arg:tt)*) => {{
        print!("{}\r\n", format_args!($($arg)*));
    }};
}

/// From `spoolman=` in `wifi.conf` at build time.
const URL: Option<&str> = option_env!("SPOOL_SPOOLMAN_URL");

/// Where Spoolman listens, if an address was given at build time and makes sense.
pub fn address() -> Option<IpEndpoint> {
    URL.and_then(parse_address)
}

/// `http://192.168.1.2:7912` or `192.168.1.2`, with or without a trailing slash.
pub fn parse_address(url: &str) -> Option<IpEndpoint> {
    let rest = url.trim().strip_prefix("http://").unwrap_or(url.trim()).trim_end_matches('/');
    let (host, port) = match rest.split_once(':') {
        Some((host, port)) => (host, port.parse().ok()?),
        None => (rest, 80),
    };
    let mut octets = [0u8; 4];
    let mut parts = host.split('.');
    for o in &mut octets {
        *o = parts.next()?.parse().ok()?;
    }
    if parts.next().is_some() {
        return None;
    }
    Some(IpEndpoint::new(IpAddress::Ipv4(Ipv4Address::new(octets[0], octets[1], octets[2], octets[3])), port))
}

#[embassy_executor::task]
pub async fn task(stack: Stack<'static>, server: IpEndpoint) {
    line!("SPOOLMAN: reporting to {}", server);
    let mut last_check = Instant::now();
    loop {
        Timer::after(Duration::from_millis(POLL_MS)).await;
        // A tag linked in Spoolman after it was laid on, without a scan that would pop up
        // in a browser each time
        if last_check.elapsed() >= Duration::from_secs(RECHECK_S) {
            last_check = Instant::now();
            let sm = state::snapshot().spoolman;
            if let (Some(uid), Lookup::Unlinked) = (sm.tag, sm.lookup)
                && stack.is_config_up()
            {
                let mut answer = vec![0u8; SPOOL_ANSWER_MAX];
                if let Ok(Some((id, _))) = spool_by_tag(stack, server, &uid, &mut answer).await {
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
            let lookup = if online(stack).await { scan_tag(stack, server, &scan).await } else { Lookup::Failed };
            line!("SPOOLMAN: tag {}: {}", Hex(&scan.uid), lookup.as_str());
            state::update(|s| {
                if s.spoolman.tag == Some(scan.uid) {
                    s.spoolman.lookup = lookup;
                }
            });
        }
        if let Some(measure) = state::take_measure_request() {
            let (result, remaining) =
                if online(stack).await { send_measure(stack, server, &measure).await } else { ("offline", None) };
            line!("SPOOLMAN: weight {:.0} g: {}", measure.gross, result);
            state::update(|s| {
                s.spoolman.last_measure = Some(WriteResult { seq: measure.seq, result, remaining });
            });
        }
        if let Some(seq) = state::take_program_ask() {
            let tag = state::snapshot().spoolman.tag;
            let program = match tag {
                None => Err("no_tag"),
                Some(_) if !online(stack).await => Err("offline"),
                Some(uid) => fetch_program(stack, server, seq, uid).await,
            };
            match program {
                Ok(program) => {
                    line!("SPOOLMAN: spool #{} fetched, {} fields for the tag", program.spool_id, program.main.len());
                    state::hand_program(program);
                }
                Err(result) => {
                    line!("SPOOLMAN: tag not written from Spoolman: {}", result);
                    state::update(|s| s.last_program = Some(WriteResult { seq, result, remaining: None }));
                }
            }
        }
    }
}

/// Waits a while for an address, so a tag read during start is not lost.
async fn online(stack: Stack<'static>) -> bool {
    with_timeout(Duration::from_secs(NETWORK_WAIT_S), stack.wait_config_up()).await.is_ok()
}

/// Reports the tag and returns the spool it is linked to.
async fn scan_tag(stack: Stack<'static>, server: IpEndpoint, scan: &ScanRequest) -> Lookup {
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
async fn send_measure(
    stack: Stack<'static>,
    server: IpEndpoint,
    measure: &MeasureRequest,
) -> (&'static str, Option<f32>) {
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
            ("measured", json_field(&answer[..len], "remaining_weight").and_then(|v| v.parse().ok()))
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

/// Fetches the spool the tag is linked to and turns it into fields for the tag.
async fn fetch_program(
    stack: Stack<'static>,
    server: IpEndpoint,
    seq: u32,
    uid: [u8; 8],
) -> Result<ProgramRequest, &'static str> {
    let mut answer = vec![0u8; SPOOL_ANSWER_MAX];
    let (spool_id, len) = spool_by_tag(stack, server, &uid, &mut answer).await?.ok_or("not_linked")?;
    state::update(|s| {
        if s.spoolman.tag == Some(uid) {
            s.spoolman.lookup = Lookup::Linked(spool_id);
        }
    });
    let spool = json::text(&answer[..len]).trim_start().strip_prefix('[').ok_or("no_spool_data")?;
    let (main, aux) = tag_fields(spool).ok_or("no_spool_data")?;
    Ok(ProgramRequest { seq, uid, spool_id, main, aux })
}

/// The spool a tag is linked to, from `GET /api/v1/spool?tag=`: its id and the length of
/// the answer, a list with the spool first, in `answer`. `None` if the tag is not linked.
async fn spool_by_tag(
    stack: Stack<'static>,
    server: IpEndpoint,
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

/// OpenPrintTag fields for a Spoolman spool: what the filament and its vendor say, the
/// spool's own weights over the filament's, and the used weight as consumed weight.
pub fn tag_fields(spool: &str) -> Option<(Vec<Field>, Vec<Field>)> {
    let filament = json::member(spool, "filament")?;
    let vendor = json::member(filament, "vendor").filter(|v| v.starts_with('{'));
    let positive = |v: Option<f64>| v.filter(|v| v.is_finite() && *v > 0.0);

    let mut main = Vec::new();
    let mut add = |name: &str, value: FieldValue| {
        let value = match value {
            FieldValue::String(s) if s.trim().is_empty() => return,
            FieldValue::String(s) => {
                let max = MAIN_FIELDS.iter().find(|d| d.name == name).and_then(|d| d.max_length);
                FieldValue::String(cut(s.trim(), max.map_or(usize::MAX, |m| m as usize)).into())
            }
            v => v,
        };
        if let Some(field) = Field::new(MAIN_FIELDS, name, value) {
            main.push(field);
        }
    };
    let def = |name: &str| MAIN_FIELDS.iter().find(|d| d.name == name);

    if let Some(fff) = def("material_class").and_then(|d| d.item("FFF")) {
        add("material_class", FieldValue::Enum(fff));
    }
    if let Some(material) = json::string(filament, "material") {
        if let Some(t) = def("material_type").and_then(|d| material_type(d, &material)) {
            add("material_type", FieldValue::Enum(t));
        }
    }
    if let Some(brand) = vendor.and_then(|v| json::string(v, "name")) {
        add("brand_name", FieldValue::String(brand));
    }
    if let Some(name) = json::string(filament, "name") {
        add("material_name", FieldValue::String(name));
    }
    if let Some(color) = json::string(filament, "color_hex").and_then(|c| rgba(&c)) {
        add("primary_color", FieldValue::ColorRgba(color));
    }
    let nominal = positive(json::number(filament, "weight"));
    if let Some(w) = nominal {
        add("nominal_netto_full_weight", FieldValue::Number(w));
    }
    if let Some(w) = positive(json::number(spool, "initial_weight")).or(nominal) {
        add("actual_netto_full_weight", FieldValue::Number(w));
    }
    let empty = json::number(spool, "spool_weight").or_else(|| json::number(filament, "spool_weight"));
    if let Some(w) = empty.filter(|w| w.is_finite() && *w >= 0.0) {
        add("empty_container_weight", FieldValue::Number(w));
    }
    if let Some(d) = positive(json::number(filament, "density")) {
        add("density", FieldValue::Number(d));
    }
    if let Some(d) = positive(json::number(filament, "diameter")) {
        add("filament_diameter", FieldValue::Number(d));
    }
    // Spoolman keeps one temperature each; the tag gets it as the lower and upper end
    if let Some(t) = positive(json::number(filament, "settings_extruder_temp")) {
        add("min_print_temperature", FieldValue::Int(t as i64));
        add("max_print_temperature", FieldValue::Int(t as i64));
    }
    if let Some(t) = positive(json::number(filament, "settings_bed_temp")) {
        add("min_bed_temperature", FieldValue::Int(t as i64));
        add("max_bed_temperature", FieldValue::Int(t as i64));
    }

    let mut aux = Vec::new();
    if let Some(used) = positive(json::number(spool, "used_weight")) {
        // Whole grams, as the scale writes them
        let used = (used + 0.5) as u64 as f64;
        aux.extend(Field::new(AUX_FIELDS, "consumed_weight", FieldValue::Number(used)));
    }
    Some((main, aux))
}

/// The material type for Spoolman's free text: `PLA`, then `PLA+` or `PLA Matte` as `PLA`.
fn material_type(def: &openprinttag::FieldDef, material: &str) -> Option<openprinttag::EnumValue> {
    let material = material.trim();
    def.item(material)
        .or_else(|| def.item(material.trim_end_matches(|c: char| !c.is_ascii_alphanumeric())))
        .or_else(|| def.item(material.split([' ', '-', '+', '/', '(']).next()?))
}

/// `RRGGBB` or `RRGGBBAA`, with or without `#`; opaque without alpha.
fn rgba(hex: &str) -> Option<Vec<u8>> {
    let hex = hex.trim().trim_start_matches('#');
    if !matches!(hex.len(), 6 | 8) || !hex.is_ascii() {
        return None;
    }
    let mut out: Vec<u8> =
        (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok()).collect::<Option<_>>()?;
    if out.len() == 3 {
        out.push(0xff);
    }
    Some(out)
}

/// At most `max` bytes, cut at a character boundary.
fn cut(s: &str, max: usize) -> &str {
    let mut end = s.len().min(max);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

async fn lookup(stack: Stack<'static>, server: IpEndpoint, uid: &[u8; 8], body: &str) -> Lookup {
    let mut answer = vec![0u8; ANSWER_MAX];
    match request(stack, server, "POST", "/api/v1/tag/scan", body, &mut answer).await {
        Ok((200..=299, len)) => match json_field(&answer[..len], "matched_spool_id") {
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
    server: IpEndpoint,
    method: &str,
    path: &str,
    body: &str,
    answer: &mut [u8],
) -> Result<(u16, usize), &'static str> {
    // On the heap: buffers inside the future overflowed the stack of the second core
    let mut rx = vec![0u8; 1024];
    let mut tx = vec![0u8; 1024];
    let mut socket = TcpSocket::new(stack, &mut rx, &mut tx);
    socket.set_timeout(Some(Duration::from_secs(TIMEOUT_S)));
    socket.connect(server).await.map_err(|_| "no connection")?;
    let mut head = String::new();
    let _ = write!(
        head,
        "{} {} HTTP/1.0\r\nHost: {}\r\nContent-Type: application/json\r\nAccept: application/json\r\nContent-Length: {}\r\n\r\n",
        method,
        path,
        server,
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

/// The raw value of the first `"key":` in a JSON text: a number, `null`, `true` or `false`.
pub fn json_field<'a>(json: &'a [u8], key: &str) -> Option<&'a str> {
    let json = core::str::from_utf8(json).ok().or_else(|| {
        // Cut short in the middle of a character
        let valid = core::str::from_utf8(json).err()?.valid_up_to();
        core::str::from_utf8(&json[..valid]).ok()
    })?;
    let mut rest = json;
    loop {
        let at = rest.find('"')?;
        rest = &rest[at + 1..];
        let end = rest.find('"')?;
        let name = &rest[..end];
        rest = &rest[end + 1..];
        let after = rest.trim_start();
        if let Some(value) = after.strip_prefix(':') {
            if name == key {
                let value = value.trim_start();
                let end = value.find([',', '}', ']', ' ', '\r', '\n']).unwrap_or(value.len());
                return Some(&value[..end]);
            }
            // Skip a string value, so text inside it is not taken for a key
            let value = value.trim_start();
            if let Some(s) = value.strip_prefix('"') {
                rest = skip_string(s)?;
            }
        }
    }
}

/// The text after the closing quote of a JSON string whose opening quote is already gone.
fn skip_string(s: &str) -> Option<&str> {
    let mut escaped = false;
    for (i, c) in s.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => return Some(&s[i + 1..]),
            _ => {}
        }
    }
    None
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
