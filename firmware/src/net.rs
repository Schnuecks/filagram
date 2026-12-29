//! Wi-Fi station, mDNS responder and web server on the second core.
//!
//! The station joins the network from the settings, takes an address over DHCP, announces
//! `filagram.local` via mDNS and serves a gzip-compressed live page on port 80: `/` is
//! the page with its WebAssembly (built from the `web` crate by `cargo xtask web`),
//! `/api/status` the data as JSON, `/api/tare` sets the zero, `/api/calibrate` runs a 2-point
//! calibration, `/api/write` writes the filament weight, `/api/tag` writes a whole tag,
//! `/api/settings` stores the Spoolman address, `/api/update` takes a new firmware and
//! `/api/update/open` opens or closes updates without the button (see `ota.rs`).

use alloc::string::String;
use alloc::vec;
use core::fmt::Write as _;
use core::sync::atomic::{AtomicU32, Ordering};

use embassy_executor::Spawner;
use embassy_futures::select::{Either, select};
use embassy_net::tcp::TcpSocket;
use embassy_net::{Runner, Stack, StackResources};
use embassy_time::{Duration, Timer};
use embedded_io_async::Write as _;
use esp_hal::Blocking;
use esp_hal::peripherals::WIFI;
use esp_hal::usb::usb_serial_jtag::UsbSerialJtag;
use esp_println::print;
use esp_radio::wifi::sta::StationConfig;
use esp_radio::wifi::{AuthenticationMethodConfig, Config, ControllerConfig, Interface, WifiController};
use static_cell::StaticCell;

use crate::settings;
use crate::state::{self, Status};
use crate::tagdata::TagData;

const HOSTNAME: &str = "filagram";
const HTTP_PORT: u16 = 80;
const RECONNECT_MS: u64 = 5000;
/// Sockets listening at once; with a single one, a request arriving while it closes the last
/// connection waits a full second for the client to retry. A browser loads the page, its
/// script and the WebAssembly at once and polls the status meanwhile.
const HTTP_SOCKETS: usize = 4;
/// Send buffer per socket. TCP keeps only this much in flight before the client acknowledges
/// it; 2 KiB (about one segment) held the WebAssembly to some 8 KB/s over Wi-Fi.
const HTTP_TX: usize = 8 * 1024;
/// Request head and body; browser headers plus the tag form fit comfortably.
const REQUEST_MAX: usize = 4096;
/// ETag for the embedded web assets; changes on every commit/build.
const ASSET_ETAG: &str = concat!("\"", env!("SPOOL_VERSION"), "\"");

macro_rules! line {
    ($($arg:tt)*) => {{
        print!("{}\r\n", format_args!($($arg)*));
    }};
}

/// Started on the second core's executor: joins the network, serves the page and listens
/// for Improv on USB.
#[embassy_executor::task]
pub async fn start(spawner: Spawner, wifi: WIFI<'static>, usb: UsbSerialJtag<'static, Blocking>, seed: u64) {
    run(spawner, wifi, usb, seed).await;
}

async fn run(spawner: Spawner, wifi: WIFI<'static>, usb: UsbSerialJtag<'static, Blocking>, seed: u64) {
    // Cooperative flash-park helper first so core 0 can safely write flash at any time
    spawner.spawn(flash_park_task().unwrap());
    // Improv first: a browser asks for it within 1.5 s of opening the port, which restarts
    // the station, and starting the radio takes a while
    spawner.spawn(crate::improv::task(usb).unwrap());
    let controller = match WifiController::new(wifi, ControllerConfig::default()) {
        Ok(c) => c,
        Err(e) => {
            line!("WIFI: start failed: {:?}", e);
            return;
        }
    };

    let mut dhcp = embassy_net::DhcpConfig::default();
    dhcp.hostname = HOSTNAME.try_into().ok();
    // DHCP, HTTP sockets, Spoolman TCP, online OTA TCP, DNS and mDNS UDP
    static RESOURCES: StaticCell<StackResources<{ HTTP_SOCKETS + 5 }>> = StaticCell::new();
    let (stack, runner) = embassy_net::new(
        Interface::station(),
        embassy_net::Config::dhcpv4(dhcp),
        RESOURCES.init(StackResources::new()),
        seed,
    );

    spawner.spawn(connection(controller).unwrap());
    spawner.spawn(net_task(runner).unwrap());
    spawner.spawn(address_task(stack).unwrap());
    spawner.spawn(crate::mdns::task(stack).unwrap());
    for _ in 0..HTTP_SOCKETS {
        spawner.spawn(http_task(stack).unwrap());
    }
    spawner.spawn(crate::spoolman::task(stack).unwrap());
    spawner.spawn(crate::ota_fetch::task(stack).unwrap());
}

/// Generation of the credentials the last connect attempt used, and how it went; Improv
/// waits on these.
static TRIED_GEN: AtomicU32 = AtomicU32::new(0);
static CONNECTED_GEN: AtomicU32 = AtomicU32::new(0);

/// The outcome of the connect attempt with credentials of generation `generation`:
/// `Some(true)` once connected, `Some(false)` if that failed, `None` while it runs.
pub fn connect_result(generation: u32) -> Option<bool> {
    if CONNECTED_GEN.load(Ordering::Relaxed) == generation {
        Some(true)
    } else if TRIED_GEN.load(Ordering::Relaxed) == generation {
        Some(false)
    } else {
        None
    }
}

/// Resolves once the credentials change from generation `generation`.
async fn changed(generation: u32) {
    while settings::wifi_gen() == generation {
        Timer::after(Duration::from_millis(200)).await;
    }
}

#[embassy_executor::task]
async fn flash_park_task() {
    state::mark_second_core_park_ready();
    loop {
        if state::flash_park_requested() {
            state::park_this_core_in_ram();
        }
        Timer::after(Duration::from_millis(5)).await;
    }
}

#[embassy_executor::task]
async fn connection(mut controller: WifiController<'static>) {
    loop {
        let generation = settings::wifi_gen();
        let Some((ssid, password)) = settings::wifi() else {
            line!("WIFI: no network set; set one over USB with Improv");
            changed(generation).await;
            continue;
        };
        let auth = if password.is_empty() {
            Some(AuthenticationMethodConfig::Open)
        } else {
            password.as_str().try_into().ok().map(AuthenticationMethodConfig::WpaWpa2Personal)
        };
        let config =
            ssid.as_str().try_into().ok().zip(auth).map(|(ssid, auth)| {
                Config::Station(StationConfig::default().with_ssid(ssid).with_authentication(auth))
            });
        let applied = match config {
            Some(config) => {
                controller.set_config(&config).map_err(|e| line!("WIFI: settings refused: {:?}", e)).is_ok()
            }
            None => {
                line!("WIFI: name or password too long");
                false
            }
        };
        if !applied {
            TRIED_GEN.store(generation, Ordering::Relaxed);
            changed(generation).await;
            continue;
        }
        line!("WIFI: connecting to {:?}", ssid.as_str());
        match select(controller.connect_async(), changed(generation)).await {
            Either::First(Ok(_)) => {
                line!("WIFI: connected");
                CONNECTED_GEN.store(generation, Ordering::Relaxed);
                TRIED_GEN.store(generation, Ordering::Relaxed);
                if let Either::Second(()) = select(controller.wait_for_disconnect_async(), changed(generation)).await {
                    line!("WIFI: new network, disconnecting");
                    let _ = controller.disconnect_async().await;
                } else {
                    line!("WIFI: disconnected");
                }
                CONNECTED_GEN.store(0, Ordering::Relaxed);
                state::update(|s| s.ip = None);
            }
            Either::First(Err(e)) => {
                line!("WIFI: connect failed: {:?}", e);
                TRIED_GEN.store(generation, Ordering::Relaxed);
                select(Timer::after(Duration::from_millis(RECONNECT_MS)), changed(generation)).await;
            }
            // New credentials while connecting: start over with them
            Either::Second(()) => {}
        }
    }
}

#[embassy_executor::task]
async fn net_task(mut runner: Runner<'static, Interface>) {
    runner.run().await
}

/// Reports each new address on the serial console and in the status.
#[embassy_executor::task]
async fn address_task(stack: Stack<'static>) {
    loop {
        stack.wait_config_up().await;
        if let Some(config) = stack.config_v4() {
            let ip = config.address.address().octets();
            line!(
                "WIFI: address {}.{}.{}.{}, page at http://{}.{}.{}.{}/ and http://{}.local/",
                ip[0],
                ip[1],
                ip[2],
                ip[3],
                ip[0],
                ip[1],
                ip[2],
                ip[3],
                HOSTNAME
            );
            state::update(|s| s.ip = Some(ip));
        }
        stack.wait_config_down().await;
        state::update(|s| s.ip = None);
    }
}

#[embassy_executor::task(pool_size = HTTP_SOCKETS)]
async fn http_task(stack: Stack<'static>) {
    // In the task's static future, not on the heap, which TLS and the spool list need
    let mut rx = [0u8; 1024];
    let mut tx = [0u8; HTTP_TX];
    loop {
        let mut socket = TcpSocket::new(stack, &mut rx, &mut tx);
        socket.set_timeout(Some(Duration::from_secs(5)));
        if socket.accept(HTTP_PORT).await.is_err() {
            continue;
        }
        // On the heap, like the Spoolman buffers, to keep the task's future small
        let mut request = vec![0u8; REQUEST_MAX];
        let mut len = 0;
        let mut upload = false;
        while len < request.len() {
            match socket.read(&mut request[len..]).await {
                Ok(0) | Err(_) => break,
                Ok(n) => len += n,
            }
            if let Some(end) = request[..len].windows(4).position(|w| w == b"\r\n\r\n") {
                // A firmware image is far larger than the buffer: it streams on from here
                if request_line(&request[..len]) == Some(("POST", "/api/update")) {
                    upload = true;
                    break;
                }
                if len >= end + 4 + content_length(&request[..end]) {
                    break;
                }
            }
        }
        let head_end = request[..len].windows(4).position(|w| w == b"\r\n\r\n").unwrap_or(len);
        let head_bytes = &request[..head_end];
        let body_start = if head_end + 4 <= len { head_end + 4 } else { len };
        let body_text = crate::json::text(&request[body_start..len]);

        let response = if upload {
            receive_update(&mut socket, head_bytes, &request[body_start..len]).await
        } else {
            handle_request(request_line(&request[..len]), head_bytes, body_text)
        };
        let body = response.body.as_bytes();
        let mut head = String::new();
        let _ = write!(head, "HTTP/1.1 {}\r\n", response.status);
        if let Some(ct) = response.content_type {
            let _ = write!(head, "Content-Type: {}\r\n", ct);
        }
        if response.gzip {
            head.push_str("Content-Encoding: gzip\r\nVary: Accept-Encoding\r\n");
        }
        if let Some(etag) = response.etag {
            let _ = write!(head, "ETag: {}\r\nCache-Control: no-cache\r\n", etag);
        } else {
            head.push_str("Cache-Control: no-store\r\n");
        }
        let _ = write!(head, "Content-Length: {}\r\nConnection: close\r\n\r\n", body.len());

        if socket.write_all(head.as_bytes()).await.is_ok() && socket.write_all(body).await.is_ok() {
            let _ = socket.flush().await;
        }
        socket.close();
        Timer::after(Duration::from_millis(20)).await;
        socket.abort();
    }
}

struct Response {
    status: &'static str,
    content_type: Option<&'static str>,
    gzip: bool,
    etag: Option<&'static str>,
    body: Body,
}

impl Response {
    fn asset(head: &[u8], content_type: &'static str, data: &'static [u8]) -> Self {
        if header_value(head, "if-none-match").is_some_and(|v| v.contains(ASSET_ETAG)) {
            return Self {
                status: "304 Not Modified",
                content_type: None,
                gzip: false,
                etag: Some(ASSET_ETAG),
                body: Body::Static(&[]),
            };
        }
        Self {
            status: "200 OK",
            content_type: Some(content_type),
            gzip: true,
            etag: Some(ASSET_ETAG),
            body: Body::Static(data),
        }
    }

    fn json(status: &'static str, body: Body) -> Self {
        Self { status, content_type: Some("application/json"), gzip: false, etag: None, body }
    }

    fn text(status: &'static str, body: &'static [u8]) -> Self {
        Self { status, content_type: Some("text/plain"), gzip: false, etag: None, body: Body::Static(body) }
    }
}

fn handle_request(line: Option<(&str, &str)>, head: &[u8], body: &str) -> Response {
    let Some((method, path)) = line else {
        return Response::text("400 Bad Request", b"bad request\n");
    };
    // Require application/json on mutating API calls so browsers block cross-origin LAN CSRF
    if method == "POST" && path.starts_with("/api/") && !is_json_content_type(head) {
        return Response::json(
            "415 Unsupported Media Type",
            Body::Static(b"{\"ok\":false,\"error\":\"json_required\"}"),
        );
    }
    match (method, path) {
        ("GET", "/") => Response::asset(head, "text/html; charset=utf-8", PAGE_GZ),
        ("GET", "/app.js") => Response::asset(head, "text/javascript; charset=utf-8", PAGE_JS_GZ),
        ("GET", "/app_bg.wasm") => Response::asset(head, "application/wasm", PAGE_WASM_GZ),
        ("GET", "/api/status") => Response::json("200 OK", Body::Owned(status_json(&state::snapshot()))),
        ("GET", "/api/spoolman/list") => Response::json("200 OK", Body::Owned(spool_list_json())),
        ("POST", "/api/spoolman/list") => {
            state::request_list();
            Response::json("202 Accepted", Body::Static(b"{\"ok\":true}"))
        }
        ("POST", "/api/tare") => {
            state::request_tare();
            Response::json("202 Accepted", Body::Static(b"{\"ok\":true}"))
        }
        ("POST", "/api/calibrate") => match crate::json::number(body, "grams") {
            Some(g) if g.is_finite() && (50.0..=5000.0).contains(&g) => {
                state::request_calibrate(g as f32);
                Response::json("202 Accepted", Body::Static(b"{\"ok\":true}"))
            }
            _ => Response::json("400 Bad Request", Body::Static(b"{\"ok\":false,\"error\":\"bad_grams\"}")),
        },
        ("POST", "/api/calibrate/reset") => {
            settings::set_counts_per_gram(None);
            settings::request_save();
            Response::json("200 OK", Body::Static(b"{\"ok\":true}"))
        }
        ("POST", "/api/write") => {
            // `{"tag":false}` sends the weight to Spoolman only
            state::request_write(crate::json::boolean(body, "tag") != Some(false));
            Response::json("202 Accepted", Body::Static(b"{\"ok\":true}"))
        }
        ("POST", "/api/tag") => {
            // `"uid"` names the tag the user confirmed; `"keep":true` changes only what the
            // form says and leaves the other fields on the tag
            let uid = match crate::json::string(body, "uid").map(|s| parse_uid(&s)) {
                Some(None) => {
                    return Response::json("400 Bad Request", Body::Static(b"{\"ok\":false,\"error\":\"bad_uid\"}"));
                }
                uid => uid.flatten(),
            };
            let keep = crate::json::boolean(body, "keep") == Some(true);
            state::request_tag_write(TagData::from_json(body), uid, keep);
            Response::json("202 Accepted", Body::Static(b"{\"ok\":true}"))
        }
        ("POST", "/api/settings") => match save_settings(body) {
            Ok(()) => Response::json("200 OK", Body::Static(b"{\"ok\":true}")),
            Err(reason) => {
                let mut j = String::new();
                let _ = write!(j, "{{\"ok\":false,\"error\":\"{}\"}}", reason);
                Response::json("400 Bad Request", Body::Owned(j))
            }
        },
        ("POST", "/api/update/check") => match crate::ota::request_check() {
            Ok(()) => Response::json("202 Accepted", Body::Static(b"{\"ok\":true}")),
            Err(reason) => update_error("409 Conflict", reason),
        },
        ("POST", "/api/update/install") => match crate::ota::request_install() {
            Ok(()) => Response::json("202 Accepted", Body::Static(b"{\"ok\":true}")),
            Err(reason) => {
                let status = if reason == "busy" { "409 Conflict" } else { "400 Bad Request" };
                update_error(status, reason)
            }
        },
        ("POST", "/api/update/open") => match crate::json::boolean(body, "open") {
            Some(true) if settings::update_open() => Response::json("200 OK", Body::Static(b"{\"ok\":true}")),
            Some(true) => {
                // Needs the button, or anyone on the network could turn the check off
                crate::ota::request_open();
                Response::json("202 Accepted", Body::Static(b"{\"ok\":true,\"button\":true}"))
            }
            Some(false) => {
                settings::set_update_open(false);
                settings::request_save();
                Response::json("200 OK", Body::Static(b"{\"ok\":true}"))
            }
            None => Response::json("400 Bad Request", Body::Static(b"{\"ok\":false,\"error\":\"no_open\"}")),
        },
        ("POST", "/api/spoolman/fill") => {
            // `{"spool":44}` links the tag on the scale to spool 44 first; `"move":true`
            // takes it off the spool or filament that holds it
            let spool = match crate::json::number(body, "spool") {
                None => None,
                Some(id) if (1.0..=f64::from(u32::MAX)).contains(&id) && id == f64::from(id as u32) => Some(id as u32),
                Some(_) => {
                    return Response::json("400 Bad Request", Body::Static(b"{\"ok\":false,\"error\":\"bad_spool\"}"));
                }
            };
            state::request_fill(spool, crate::json::boolean(body, "move") == Some(true));
            Response::json("202 Accepted", Body::Static(b"{\"ok\":true}"))
        }
        _ => Response::text("404 Not Found", b"not found\n"),
    }
}

/// A tag UID as the status shows it, 16 hex digits.
fn parse_uid(hex: &str) -> Option<[u8; 8]> {
    let value = u64::from_str_radix(hex, 16).ok().filter(|_| hex.len() == 16)?;
    Some(value.to_be_bytes())
}

/// Streams a firmware image to core 0 sector by sector, checking its header first and its
/// SHA-256 at the end. `first` holds the body bytes read with the head.
async fn receive_update(socket: &mut TcpSocket<'_>, head: &[u8], first: &[u8]) -> Response {
    // Not a type a form or a plain fetch from another site may send: the browser asks first,
    // and the station does not answer that
    if !header_value(head, "content-type")
        .and_then(|v| v.split(';').next())
        .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("application/octet-stream"))
    {
        return update_error("415 Unsupported Media Type", "octet_stream_required");
    }
    let total = content_length(head);
    if let Err(reason) = crate::ota::begin(total) {
        let status = if reason == "busy" { "409 Conflict" } else { "400 Bad Request" };
        return update_error(status, reason);
    }
    line!("update: receiving {} bytes", total);
    let mut sector = vec![0u8; crate::ota::SECTOR];
    let mut fill = 0;
    let mut index = 0;
    let mut received = 0;
    let mut hash = espota::ImageHash::new();
    let mut buf = vec![0u8; 1024];
    let mut pending = first.len().min(total);
    buf.resize(pending.max(1024), 0);
    buf[..pending].copy_from_slice(&first[..pending]);
    loop {
        let mut at = 0;
        while at < pending {
            let take = (crate::ota::SECTOR - fill).min(pending - at);
            sector[fill..fill + take].copy_from_slice(&buf[at..at + take]);
            fill += take;
            at += take;
            received += take;
            if fill == crate::ota::SECTOR || received == total {
                if index == 0
                    && let Err(reason) = espota::check_header(&sector[..fill], espota::CHIP_ESP32S3)
                {
                    crate::ota::fail(reason);
                    return update_error("400 Bad Request", reason);
                }
                hash.update(&sector[..fill]);
                if !crate::ota::write_sector(index, &sector[..fill]).await {
                    crate::ota::fail("flash_failed");
                    return update_error("500 Internal Server Error", "flash_failed");
                }
                index += 1;
                fill = 0;
                crate::ota::progress(received);
            }
        }
        if received >= total {
            break;
        }
        let want = (total - received).min(1024);
        pending = match socket.read(&mut buf[..want]).await {
            Ok(0) | Err(_) => {
                crate::ota::fail("connection_lost");
                return update_error("400 Bad Request", "connection_lost");
            }
            Ok(n) => n,
        };
    }
    if hash.finish().is_none() {
        crate::ota::fail("bad_hash");
        return update_error("400 Bad Request", "bad_hash");
    }
    let button = crate::ota::complete(settings::update_open());
    line!("update: image complete, {}", if button { "waiting for the button" } else { "switching" });
    if button {
        Response::json("202 Accepted", Body::Static(b"{\"ok\":true,\"button\":true}"))
    } else {
        Response::json("200 OK", Body::Static(b"{\"ok\":true,\"button\":false}"))
    }
}

fn update_error(status: &'static str, reason: &'static str) -> Response {
    line!("update: {}", reason);
    let mut j = String::new();
    let _ = write!(j, "{{\"ok\":false,\"error\":\"{}\"}}", reason);
    Response::json(status, Body::Owned(j))
}

enum Body {
    Static(&'static [u8]),
    Owned(String),
}

impl Body {
    fn as_bytes(&self) -> &[u8] {
        match self {
            Body::Static(s) => s,
            Body::Owned(s) => s.as_bytes(),
        }
    }
}

/// Method and path of a request, the path without the query.
fn request_line(request: &[u8]) -> Option<(&str, &str)> {
    let line = request.split(|&b| b == b'\r').next()?;
    let line = core::str::from_utf8(line).ok()?;
    let mut parts = line.split(' ');
    let method = parts.next()?;
    let target = parts.next()?;
    Some((method, target.split('?').next().unwrap_or(target)))
}

fn header_value<'a>(head: &'a [u8], wanted: &str) -> Option<&'a str> {
    crate::json::text(head).split("\r\n").skip(1).find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim().eq_ignore_ascii_case(wanted).then_some(value.trim())
    })
}

fn is_json_content_type(head: &[u8]) -> bool {
    header_value(head, "content-type")
        .and_then(|v| v.split(';').next())
        .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("application/json"))
}

fn status_json(s: &Status) -> String {
    let mut j = String::new();
    j.push('{');
    field_str(&mut j, "version", Some(env!("SPOOL_VERSION")));
    j.push_str(",\"ip\":");
    match s.ip {
        Some([a, b, c, d]) => {
            let _ = write!(j, "\"{a}.{b}.{c}.{d}\"");
        }
        None => j.push_str("null"),
    }
    let _ = write!(j, ",\"uptime_s\":{},", s.uptime_s);
    field_f32(&mut j, "weight_g", s.weight);
    let _ = write!(j, ",\"settled\":{}", s.settled);
    let _ = write!(j, ",\"spread_g\":{:.1}", s.spread);
    let _ = write!(j, ",\"scale_ready\":{},\"nfc_ready\":{}", s.scale_ready, s.nfc_ready);
    match s.last_tare {
        Some((at, result)) => {
            let _ = write!(
                j,
                ",\"last_tare\":{{\"uptime_s\":{},\"stored\":{},\"result\":\"{}\"}}",
                at,
                result == "stored",
                result
            );
        }
        None => j.push_str(",\"last_tare\":null"),
    }
    match s.last_calibrate {
        Some(c) => {
            let _ = write!(j, ",\"last_calibrate\":{{\"seq\":{},\"result\":\"{}\",", c.seq, c.result);
            field_f32(&mut j, "counts_per_gram", c.remaining);
            j.push('}');
        }
        None => j.push_str(",\"last_calibrate\":null"),
    }
    match s.last_write {
        Some(w) => {
            let _ = write!(j, ",\"last_write\":{{\"seq\":{},\"result\":\"{}\",", w.seq, w.result);
            field_f32(&mut j, "remaining_g", w.remaining);
            j.push('}');
        }
        None => j.push_str(",\"last_write\":null"),
    }
    match s.last_program {
        Some(w) => {
            let _ = write!(j, ",\"last_program\":{{\"seq\":{},\"result\":\"{}\",", w.seq, w.result);
            field_f32(&mut j, "remaining_g", w.remaining);
            j.push('}');
        }
        None => j.push_str(",\"last_program\":null"),
    }
    match &s.spoolman_fill {
        Some(f) => {
            let _ = write!(j, ",\"spoolman_fill\":{{\"seq\":{},\"result\":\"{}\",", f.seq, f.result);
            match f.spool_id {
                Some(id) => {
                    let _ = write!(j, "\"spool_id\":{},", id);
                }
                None => j.push_str("\"spool_id\":null,"),
            }
            j.push_str("\"data\":");
            match &f.data {
                Some(d) => tag_data_json(&mut j, d),
                None => j.push_str("null"),
            }
            j.push('}');
        }
        None => j.push_str(",\"spoolman_fill\":null"),
    }
    let update = crate::ota::snapshot();
    let _ = write!(
        j,
        ",\"update\":{{\"available\":{},\"open\":{},\"phase\":\"{}\",\"received\":{},\"total\":{},\"confirm_left_s\":{},\"open_pending\":{},",
        update.available,
        settings::update_open(),
        update.phase.as_str(),
        update.received,
        update.total,
        update.confirm_left_s,
        update.open_pending
    );
    match update.running {
        Some(slot) => {
            let _ = write!(j, "\"slot\":{},", slot);
        }
        None => j.push_str("\"slot\":null,"),
    }
    field_str(&mut j, "error", update.error);
    let _ = write!(j, ",\"remote_state\":\"{}\",", update.remote_state.as_str());
    field_str(&mut j, "remote_version", update.remote_version.as_deref());
    j.push(',');
    field_str(&mut j, "remote_error", update.remote_error);
    j.push('}');
    let current = settings::get();
    j.push_str(",\"settings\":{");
    field_str(&mut j, "ssid", current.ssid.as_deref());
    j.push(',');
    field_str(&mut j, "spoolman", current.spoolman.as_deref());
    let _ = write!(
        j,
        ",\"counts_per_gram\":{:.2},\"calibrated\":{}",
        settings::counts_per_gram(),
        current.counts_per_gram.is_some()
    );
    j.push('}');
    let sm = &s.spoolman;
    let _ = write!(j, ",\"spoolman\":{{\"configured\":{},\"lookup\":\"{}\",", sm.configured, sm.lookup.as_str());
    match sm.lookup {
        crate::state::Lookup::Linked(id) => {
            let _ = write!(j, "\"spool_id\":{},", id);
        }
        _ => j.push_str("\"spool_id\":null,"),
    }
    field_f32(&mut j, "empty_g", sm.empty);
    j.push(',');
    field_f32(&mut j, "remaining_g", sm.remaining);
    j.push(',');
    match sm.last_measure {
        Some(m) => {
            let _ = write!(j, "\"last_measure\":{{\"seq\":{},\"result\":\"{}\",", m.seq, m.result);
            field_f32(&mut j, "remaining_g", m.remaining);
            j.push_str("}}");
        }
        None => j.push_str("\"last_measure\":null}"),
    }
    j.push_str(",\"tag_uid\":");
    match s.tag_uid {
        Some(uid) => {
            j.push('"');
            for b in uid {
                let _ = write!(j, "{:02x}", b);
            }
            j.push('"');
        }
        None => j.push_str("null"),
    }
    j.push_str(",\"spool\":");
    match &s.spool {
        Some(spool) => {
            j.push('{');
            field_str(&mut j, "brand", spool.brand.as_deref());
            j.push(',');
            field_str(&mut j, "material_name", spool.material_name.as_deref());
            j.push(',');
            field_str(&mut j, "material_type", spool.material_type.as_deref());
            j.push(',');
            field_str(&mut j, "color", spool.color.as_deref());
            j.push(',');
            field_f32(&mut j, "container_g", spool.container);
            let _ = write!(j, ",\"container_source\":\"{}\",", spool.container_source.as_str());
            match spool.container_range {
                Some((low, high)) => {
                    let _ = write!(j, "\"container_range_g\":[{:.0},{:.0}],", low, high);
                }
                None => j.push_str("\"container_range_g\":null,"),
            }
            field_f32(&mut j, "full_g", spool.full);
            j.push(',');
            field_f32(&mut j, "tag_remaining_g", spool.tag_remaining);
            j.push(',');
            field_f32(&mut j, "filament_g", s.weight.and_then(|w| spool.filament(w)));
            j.push(',');
            field_f32(&mut j, "print_temp", spool.print_temp);
            j.push(',');
            field_f32(&mut j, "bed_temp", spool.bed_temp);
            j.push(',');
            field_f32_prec(&mut j, "density", spool.density, 2);
            j.push(',');
            field_f32_prec(&mut j, "diameter_mm", spool.diameter_mm, 2);
            let _ = write!(j, ",\"write_protected\":{}", spool.write_protected);
            j.push('}');
        }
        None => j.push_str("null"),
    }
    j.push('}');
    j
}

/// Changes from the settings card: the Spoolman address, empty for none. Stored in flash by
/// the scale loop.
fn save_settings(body: &str) -> Result<(), &'static str> {
    let Some(url) = crate::json::string(body, "spoolman") else {
        return Err("no_spoolman");
    };
    let url = url.trim();
    if !url.is_empty() && crate::spoolman::parse_address(url).is_none() {
        return Err("bad_address");
    }
    settings::set_spoolman(Some(url.into()));
    settings::request_save();
    Ok(())
}

/// The form data, with the member names `TagData::from_json` reads.
/// The spool list for the choice on the form.
fn spool_list_json() -> String {
    critical_section::with(|cs| {
        let list = state::SPOOL_LIST.borrow_ref(cs);
        let mut j = String::with_capacity(64 + list.spools.len() * 96);
        let _ = write!(j, "{{\"state\":\"{}\",\"spools\":[", list.state);
        for (i, s) in list.spools.iter().enumerate() {
            if i > 0 {
                j.push(',');
            }
            let _ = write!(j, "{{\"id\":{},", s.id);
            field_str(&mut j, "vendor", s.vendor.as_deref());
            j.push(',');
            field_str(&mut j, "name", s.name.as_deref());
            j.push(',');
            field_str(&mut j, "material", s.material.as_deref());
            j.push(',');
            field_str(&mut j, "color", s.color.as_deref());
            j.push(',');
            field_f32(&mut j, "remaining_g", s.remaining);
            j.push('}');
        }
        j.push_str("]}");
        j
    })
}

fn tag_data_json(j: &mut String, d: &TagData) {
    j.push('{');
    field_str(j, "brand", d.brand.as_deref());
    j.push(',');
    field_str(j, "material_name", d.material_name.as_deref());
    j.push(',');
    field_str(j, "material_type", d.material_type.as_deref());
    j.push(',');
    field_str(j, "color", d.color.as_deref());
    for (name, v) in [
        ("full_g", d.full_g),
        ("empty_g", d.empty_g),
        ("consumed_g", d.consumed_g),
        ("density", d.density),
        ("diameter_mm", d.diameter_mm),
        ("print_temp", d.print_temp),
        ("bed_temp", d.bed_temp),
    ] {
        match v {
            Some(v) if v.is_finite() => {
                let _ = write!(j, ",\"{}\":{}", name, v);
            }
            _ => {
                let _ = write!(j, ",\"{}\":null", name);
            }
        }
    }
    j.push('}');
}

/// `Content-Length` of a request head, 0 without one.
fn content_length(head: &[u8]) -> usize {
    header_value(head, "content-length").and_then(|v| v.parse().ok()).unwrap_or(0)
}

fn field_f32(j: &mut String, name: &str, v: Option<f32>) {
    field_f32_prec(j, name, v, 1);
}

fn field_f32_prec(j: &mut String, name: &str, v: Option<f32>, prec: usize) {
    match v {
        Some(v) if v.is_finite() => {
            let _ = write!(j, "\"{}\":{:.*}", name, prec, v);
        }
        _ => {
            let _ = write!(j, "\"{}\":null", name);
        }
    }
}

fn field_str(j: &mut String, name: &str, v: Option<&str>) {
    let _ = write!(j, "\"{}\":", name);
    let Some(v) = v else {
        j.push_str("null");
        return;
    };
    j.push('"');
    for c in v.chars() {
        match c {
            '"' => j.push_str("\\\""),
            '\\' => j.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                let _ = write!(j, "\\u{:04x}", c as u32);
            }
            c => j.push(c),
        }
    }
    j.push('"');
}

const PAGE_GZ: &[u8] = include_bytes!("../web/index.html.gz");
const PAGE_JS_GZ: &[u8] = include_bytes!("../web/app.js.gz");
const PAGE_WASM_GZ: &[u8] = include_bytes!("../web/app_bg.wasm.gz");
