//! Wi-Fi station and web server on the second core.
//!
//! The station joins the network from the settings, takes an address over DHCP and serves
//! a live page on port 80: `/` is the page with its WebAssembly (built from the `web` crate by
//! `cargo xtask web`), `/api/status` the data as JSON, a POST to `/api/tare` sets and
//! stores the zero, and a POST to `/api/write` writes the filament on the scale to the tag.
//! With a Spoolman address, the task in `spoolman.rs` reports to Spoolman as well.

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

const HOSTNAME: &str = "spoolstation";
const HTTP_PORT: u16 = 80;
const RECONNECT_MS: u64 = 5000;
/// Sockets listening at once; with a single one, a request arriving while it closes the last
/// connection waits a full second for the client to retry.
const HTTP_SOCKETS: usize = 3;
/// Request head and body; the tag form posts a few hundred bytes.
const REQUEST_MAX: usize = 2048;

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
    // DHCP, one socket per HTTP task and one for Spoolman
    static RESOURCES: StaticCell<StackResources<{ HTTP_SOCKETS + 2 }>> = StaticCell::new();
    let (stack, runner) = embassy_net::new(
        Interface::station(),
        embassy_net::Config::dhcpv4(dhcp),
        RESOURCES.init(StackResources::new()),
        seed,
    );

    spawner.spawn(connection(controller).unwrap());
    spawner.spawn(net_task(runner).unwrap());
    spawner.spawn(address_task(stack).unwrap());
    for _ in 0..HTTP_SOCKETS {
        spawner.spawn(http_task(stack).unwrap());
    }
    spawner.spawn(crate::spoolman::task(stack).unwrap());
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
                "WIFI: address {}.{}.{}.{}, page at http://{}.{}.{}.{}/",
                ip[0],
                ip[1],
                ip[2],
                ip[3],
                ip[0],
                ip[1],
                ip[2],
                ip[3]
            );
            state::update(|s| s.ip = Some(ip));
        }
        stack.wait_config_down().await;
        state::update(|s| s.ip = None);
    }
}

#[embassy_executor::task(pool_size = HTTP_SOCKETS)]
async fn http_task(stack: Stack<'static>) {
    let mut rx = [0u8; 1024];
    let mut tx = [0u8; 2048];
    loop {
        let mut socket = TcpSocket::new(stack, &mut rx, &mut tx);
        socket.set_timeout(Some(Duration::from_secs(5)));
        if socket.accept(HTTP_PORT).await.is_err() {
            continue;
        }
        // On the heap, like the Spoolman buffers, to keep the task's future small
        let mut request = vec![0u8; REQUEST_MAX];
        let mut len = 0;
        while len < request.len() {
            match socket.read(&mut request[len..]).await {
                Ok(0) | Err(_) => break,
                Ok(n) => len += n,
            }
            if let Some(end) = request[..len].windows(4).position(|w| w == b"\r\n\r\n")
                && len >= end + 4 + content_length(&request[..end])
            {
                break;
            }
        }
        let body_start = request[..len].windows(4).position(|w| w == b"\r\n\r\n").map_or(len, |p| p + 4);
        let body_text = crate::json::text(&request[body_start..len]);
        let (status, content_type, body) = match request_line(&request[..len]) {
            Some(("GET", "/")) => ("200 OK", "text/html; charset=utf-8", Body::Static(PAGE)),
            Some(("GET", "/app.js")) => ("200 OK", "text/javascript; charset=utf-8", Body::Static(PAGE_JS)),
            Some(("GET", "/app_bg.wasm")) => ("200 OK", "application/wasm", Body::Static(PAGE_WASM)),
            Some(("GET", "/api/status")) => {
                ("200 OK", "application/json", Body::Owned(status_json(&state::snapshot())))
            }
            Some(("POST", "/api/tare")) => {
                state::request_tare();
                ("202 Accepted", "application/json", Body::Static(b"{\"ok\":true}"))
            }
            Some(("POST", "/api/write")) => {
                state::request_write();
                ("202 Accepted", "application/json", Body::Static(b"{\"ok\":true}"))
            }
            Some(("POST", "/api/tag")) => {
                state::request_tag_write(&TagData::from_json(body_text));
                ("202 Accepted", "application/json", Body::Static(b"{\"ok\":true}"))
            }
            Some(("POST", "/api/settings")) => match save_settings(body_text) {
                Ok(()) => ("200 OK", "application/json", Body::Static(b"{\"ok\":true}")),
                Err(reason) => {
                    let mut j = String::new();
                    let _ = write!(j, "{{\"ok\":false,\"error\":\"{}\"}}", reason);
                    ("400 Bad Request", "application/json", Body::Owned(j))
                }
            },
            Some(("POST", "/api/spoolman/fill")) => {
                state::request_fill();
                ("202 Accepted", "application/json", Body::Static(b"{\"ok\":true}"))
            }
            Some(_) => ("404 Not Found", "text/plain", Body::Static(b"not found\n")),
            None => ("400 Bad Request", "text/plain", Body::Static(b"bad request\n")),
        };
        let body = body.as_bytes();
        let mut head = String::new();
        let _ = write!(
            head,
            "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
            status,
            content_type,
            body.len()
        );
        if socket.write_all(head.as_bytes()).await.is_ok() && socket.write_all(body).await.is_ok() {
            let _ = socket.flush().await;
        }
        socket.close();
        Timer::after(Duration::from_millis(20)).await;
        socket.abort();
    }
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

fn status_json(s: &Status) -> String {
    let mut j = String::new();
    j.push('{');
    let _ = write!(j, "\"uptime_s\":{},", s.uptime_s);
    field_f32(&mut j, "weight_g", s.weight);
    let _ = write!(j, ",\"spread_g\":{:.1}", s.spread);
    let _ = write!(j, ",\"nfc_ready\":{}", s.nfc_ready);
    match s.last_tare {
        Some((at, stored)) => {
            let _ = write!(j, ",\"last_tare\":{{\"uptime_s\":{},\"stored\":{}}}", at, stored);
        }
        None => j.push_str(",\"last_tare\":null"),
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
    let current = settings::get();
    j.push_str(",\"settings\":{");
    field_str(&mut j, "ssid", current.ssid.as_deref());
    j.push(',');
    field_str(&mut j, "spoolman", current.spoolman.as_deref());
    j.push('}');
    let sm = &s.spoolman;
    let _ = write!(j, ",\"spoolman\":{{\"configured\":{},\"lookup\":\"{}\",", sm.configured, sm.lookup.as_str());
    match sm.lookup {
        crate::state::Lookup::Linked(id) => {
            let _ = write!(j, "\"spool_id\":{},", id);
        }
        _ => j.push_str("\"spool_id\":null,"),
    }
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
    crate::json::text(head)
        .split("\r\n")
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.trim().eq_ignore_ascii_case("content-length").then(|| value.trim().parse().ok())?
        })
        .unwrap_or(0)
}

fn field_f32(j: &mut String, name: &str, v: Option<f32>) {
    match v {
        Some(v) if v.is_finite() => {
            let _ = write!(j, "\"{}\":{:.1}", name, v);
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

const PAGE: &[u8] = include_bytes!("../web/index.html");
const PAGE_JS: &[u8] = include_bytes!("../web/app.js");
const PAGE_WASM: &[u8] = include_bytes!("../web/app_bg.wasm");
