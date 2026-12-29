//! On-demand firmware check and over-the-air download over HTTPS (TLS 1.3), running on core 1.
//!
//! The station never contacts the update host on its own; work only starts when the user clicks
//! "Check for update" (`POST /api/update/check`) or "Install" (`POST /api/update/install`) on the
//! settings page. Both fetch static files from the GitHub Pages installer site (no redirects, no
//! API rate limits) and stream the image straight through `espota` into the inactive OTA slot.
//!
//! The connection does not check the server's certificate: the station has no clock and no
//! root store. What counts is the signature in front of the image, made with a key only the
//! release build has (`install/sign.sh`). Without a valid one the new slot is never started,
//! nor is an older version, whose signature stays valid forever.

use alloc::boxed::Box;
use alloc::vec;
use core::fmt::Write as _;

use embassy_net::dns::DnsQueryType;
use embassy_net::tcp::TcpSocket;
use embassy_net::{IpEndpoint, Stack};
use embassy_time::{Duration, Timer, with_timeout};
use embedded_tls::{Aes128GcmSha256, InsecureNoVerify, TlsConfig, TlsConnection, TlsContext};
use esp_println::print;

use crate::{json, ota, settings};

const UPDATE_HOST: &str = "schnuecks.github.io";
const UPDATE_PORT: u16 = 443;
const MANIFEST_PATH: &str = "/filagram/manifest.json";
/// The signature followed by the app image; the plain `app.bin` next to it is for the browser
/// installer and for stations up to 1.1.0.
const UPDATE_PATH: &str = "/filagram/update.bin";
/// Ed25519 public key as `openssl pkey -pubout -outform DER` writes it: 12 bytes that name the
/// algorithm, then the key.
const UPDATE_KEY: &[u8; 44] = include_bytes!("../update-key.der");

const POLL_MS: u64 = 250;
const DNS_TIMEOUT_S: u64 = 5;
const CONNECT_TIMEOUT_S: u64 = 12;
const READ_TIMEOUT_S: u64 = 15;
const TLS_READ_BUF: usize = 16_640;
const TLS_WRITE_BUF: usize = 4_096;
const MANIFEST_MAX: usize = 4096;
const HEAD_MAX: usize = 2048;

macro_rules! line {
    ($($arg:tt)*) => {{
        print!("{}\r\n", format_args!($($arg)*));
    }};
}

#[embassy_executor::task]
pub async fn task(stack: Stack<'static>) {
    loop {
        match ota::take_remote_work() {
            Some(ota::RemoteWork::Check) => run_check(stack).await,
            Some(ota::RemoteWork::Install) => run_install(stack).await,
            None => Timer::after(Duration::from_millis(POLL_MS)).await,
        }
    }
}

async fn resolve(stack: Stack<'static>) -> Result<IpEndpoint, &'static str> {
    if !stack.is_config_up() {
        return Err("offline");
    }
    let addrs = with_timeout(Duration::from_secs(DNS_TIMEOUT_S), stack.dns_query(UPDATE_HOST, DnsQueryType::A))
        .await
        .map_err(|_| "dns_failed")?
        .map_err(|_| "dns_failed")?;
    let first = addrs.first().copied().ok_or("dns_failed")?;
    Ok(IpEndpoint::new(first, UPDATE_PORT))
}

async fn write_all_tls(
    tls: &mut TlsConnection<'_, TcpSocket<'_>, Aes128GcmSha256>,
    mut data: &[u8],
) -> Result<(), &'static str> {
    while !data.is_empty() {
        let n = with_timeout(Duration::from_secs(CONNECT_TIMEOUT_S), tls.write(data))
            .await
            .map_err(|_| "connection_lost")?
            .map_err(|_| "connection_lost")?;
        if n == 0 {
            return Err("connection_lost");
        }
        data = &data[n..];
    }
    with_timeout(Duration::from_secs(CONNECT_TIMEOUT_S), tls.flush())
        .await
        .map_err(|_| "connection_lost")?
        .map_err(|_| "connection_lost")
}

/// Reads at least one byte.
async fn read_some(
    tls: &mut TlsConnection<'_, TcpSocket<'_>, Aes128GcmSha256>,
    buf: &mut [u8],
) -> Result<usize, &'static str> {
    match with_timeout(Duration::from_secs(READ_TIMEOUT_S), tls.read(buf)).await {
        Ok(Ok(n)) if n > 0 => Ok(n),
        _ => Err("connection_lost"),
    }
}

async fn run_check(stack: Stack<'static>) {
    line!("update: checking https://{}{}", UPDATE_HOST, MANIFEST_PATH);
    match fetch_manifest(stack).await {
        Ok(version) => {
            line!("update: latest published version is {}", version);
            ota::check_ok(version);
        }
        Err(reason) => {
            line!("update: check failed: {}", reason);
            ota::check_fail(reason);
        }
    }
}

async fn fetch_manifest(stack: Stack<'static>) -> Result<alloc::string::String, &'static str> {
    let endpoint = resolve(stack).await?;
    let mut rx = vec![0u8; 2048];
    let mut tx = vec![0u8; 2048];
    let mut socket = TcpSocket::new(stack, &mut rx, &mut tx);
    socket.set_timeout(Some(Duration::from_secs(READ_TIMEOUT_S)));
    with_timeout(Duration::from_secs(CONNECT_TIMEOUT_S), socket.connect(endpoint))
        .await
        .map_err(|_| "unreachable")?
        .map_err(|_| "unreachable")?;

    let mut read_buf = vec![0u8; TLS_READ_BUF];
    let mut write_buf = vec![0u8; TLS_WRITE_BUF];
    let config = TlsConfig::new().with_alpn(&[b"http/1.1"]).with_server_name(UPDATE_HOST);
    let mut tls: TlsConnection<_, Aes128GcmSha256> = TlsConnection::new(socket, &mut read_buf, &mut write_buf);
    with_timeout(
        Duration::from_secs(CONNECT_TIMEOUT_S),
        Box::pin(tls.open(TlsContext::new(&config, InsecureNoVerify))),
    )
    .await
    .map_err(|_| "tls_failed")?
    .map_err(|_| "tls_failed")?;

    let mut req = alloc::string::String::new();
    let _ = write!(
        req,
        "GET {} HTTP/1.1\r\nHost: {}\r\nAccept: application/json\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n",
        MANIFEST_PATH, UPDATE_HOST
    );
    write_all_tls(&mut tls, req.as_bytes()).await?;

    let mut answer = vec![0u8; MANIFEST_MAX];
    let mut len = 0;
    while len < answer.len() {
        match with_timeout(Duration::from_secs(READ_TIMEOUT_S), tls.read(&mut answer[len..])).await {
            Ok(Ok(0)) => break,
            Ok(Ok(n)) => len += n,
            _ => break,
        }
    }
    if let Ok(mut socket) = tls.close().await {
        socket.abort();
    }

    let answer = &mut answer[..len];
    let status = http_status(answer).ok_or("http_error")?;
    if status == 404 {
        return Err("not_published");
    }
    if status != 200 {
        return Err("http_error");
    }
    let start = answer.windows(4).position(|w| w == b"\r\n\r\n").ok_or("http_error")? + 4;
    let chunked = is_chunked(&answer[..start]);
    answer.copy_within(start.., 0);
    let body_len = len - start;
    let body_len = if chunked { dechunk_in_place(&mut answer[..body_len]) } else { body_len };
    let body = json::text(&answer[..body_len]);
    json::string(body, "version").filter(|v| !v.is_empty()).ok_or("bad_manifest")
}

async fn run_install(stack: Stack<'static>) {
    line!("update: downloading https://{}{}", UPDATE_HOST, UPDATE_PATH);
    if let Err(reason) = download_and_flash(stack).await {
        line!("update: download failed: {}", reason);
        ota::download_fail(reason);
    }
}

async fn download_and_flash(stack: Stack<'static>) -> Result<(), &'static str> {
    let endpoint = resolve(stack).await?;
    let mut rx = vec![0u8; 2048];
    let mut tx = vec![0u8; 2048];
    let mut socket = TcpSocket::new(stack, &mut rx, &mut tx);
    socket.set_timeout(Some(Duration::from_secs(READ_TIMEOUT_S)));
    with_timeout(Duration::from_secs(CONNECT_TIMEOUT_S), socket.connect(endpoint))
        .await
        .map_err(|_| "unreachable")?
        .map_err(|_| "unreachable")?;

    let mut read_buf = vec![0u8; TLS_READ_BUF];
    let mut write_buf = vec![0u8; TLS_WRITE_BUF];
    let config = TlsConfig::new().with_alpn(&[b"http/1.1"]).with_server_name(UPDATE_HOST);
    let mut tls: TlsConnection<_, Aes128GcmSha256> = TlsConnection::new(socket, &mut read_buf, &mut write_buf);
    with_timeout(
        Duration::from_secs(CONNECT_TIMEOUT_S),
        Box::pin(tls.open(TlsContext::new(&config, InsecureNoVerify))),
    )
    .await
    .map_err(|_| "tls_failed")?
    .map_err(|_| "tls_failed")?;

    let mut req = alloc::string::String::new();
    let _ = write!(
        req,
        "GET {} HTTP/1.1\r\nHost: {}\r\nAccept: application/octet-stream\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n",
        UPDATE_PATH, UPDATE_HOST
    );
    write_all_tls(&mut tls, req.as_bytes()).await?;

    let mut head_buf = vec![0u8; HEAD_MAX];
    let mut len = 0;
    let head_end = loop {
        if let Some(pos) = head_buf[..len].windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        if len >= head_buf.len() {
            return Err("http_error");
        }
        len += read_some(&mut tls, &mut head_buf[len..]).await?;
    };

    let head = &head_buf[..head_end];
    let status = http_status(head).ok_or("http_error")?;
    if status == 404 {
        return Err("not_published");
    }
    if status != 200 {
        return Err("http_error");
    }
    let total = content_length(head).ok_or("http_error")?;
    let total = total.checked_sub(espota::SIGNATURE_LEN).ok_or("bad_signature")?;

    let image_at = head_end + 4 + espota::SIGNATURE_LEN;
    while len < image_at {
        if len >= head_buf.len() {
            return Err("http_error");
        }
        len += read_some(&mut tls, &mut head_buf[len..]).await?;
    }
    let mut signature = [0u8; espota::SIGNATURE_LEN];
    signature.copy_from_slice(&head_buf[head_end + 4..image_at]);
    ota::begin(total)?;
    line!("update: streaming {} bytes from {}", total, UPDATE_HOST);

    let mut sector = vec![0u8; ota::SECTOR];
    let mut fill = 0usize;
    let mut index = 0usize;
    let mut received = 0usize;
    let mut hash = espota::ImageHash::new();

    let first = &head_buf[image_at..len];
    let mut buf = vec![0u8; first.len().max(1024)];
    let mut pending = first.len().min(total);
    buf[..pending].copy_from_slice(&first[..pending]);
    drop(head_buf);

    loop {
        let mut at = 0;
        while at < pending {
            let take = (ota::SECTOR - fill).min(pending - at);
            sector[fill..fill + take].copy_from_slice(&buf[at..at + take]);
            fill += take;
            at += take;
            received += take;
            if fill == ota::SECTOR || received == total {
                if index == 0 {
                    espota::check_header(&sector[..fill], espota::CHIP_ESP32S3)?;
                    if espota::app_version(&sector[..fill]) < espota::parse_version(env!("CARGO_PKG_VERSION")) {
                        return Err("older");
                    }
                }
                hash.update(&sector[..fill]);
                if !ota::write_sector(index, &sector[..fill]).await {
                    return Err("flash_failed");
                }
                index += 1;
                fill = 0;
                ota::progress(received);
            }
        }
        if received >= total {
            break;
        }
        let want = (total - received).min(1024);
        pending = read_some(&mut tls, &mut buf[..want]).await?;
    }

    if let Ok(mut socket) = tls.close().await {
        socket.abort();
    }
    let hash = hash.finish().ok_or("bad_hash")?;
    let (_, key) = UPDATE_KEY.split_last_chunk().unwrap();
    if !espota::is_signed(key, &hash, &signature) {
        return Err("bad_signature");
    }
    line!("update: signature is valid");
    ota::download_done();
    let button = ota::complete(settings::update_open());
    line!("update: online image complete, {}", if button { "waiting for the button" } else { "switching" });
    Ok(())
}

fn http_status(head: &[u8]) -> Option<u16> {
    head.get(9..12)
        .filter(|_| head.starts_with(b"HTTP/1."))
        .and_then(|s| core::str::from_utf8(s).ok())
        .and_then(|s| s.parse().ok())
}

fn content_length(head: &[u8]) -> Option<usize> {
    json::text(head).split("\r\n").skip(1).find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim().eq_ignore_ascii_case("content-length").then(|| value.trim().parse().ok()).flatten()
    })
}

fn is_chunked(head: &[u8]) -> bool {
    json::text(head).split("\r\n").skip(1).any(|line| {
        let Some((name, val)) = line.split_once(':') else { return false };
        name.trim().eq_ignore_ascii_case("transfer-encoding")
            && val.split(',').any(|part| part.trim().eq_ignore_ascii_case("chunked"))
    })
}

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
