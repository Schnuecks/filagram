use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rustc-link-arg=-Tlinkall.x");
    wifi_credentials();
}

/// Reads the Wi-Fi credentials from `wifi.conf` next to this file, which stays out of git.
/// Any of these work, keys in any case, values with or without quotes:
///
/// ```text
/// ssid=MyNetwork          SSID: "MyNetwork"        MyNetwork
/// password=secret         Passwort: „secret“       secret
/// ```
///
/// Keys for the name: ssid, name, wlan, wifi, netz, netzwerk. For the password: password,
/// passwort, pass, pw, kennwort, key, schlüssel. Without keys, the first line is the name
/// and the second the password. Without the file the firmware runs without Wi-Fi, as in CI.
///
/// `spoolman=http://192.168.195.250:7912` names the Spoolman the station reports to; an IP
/// address, not a host name. Without it the station leaves Spoolman alone.
fn wifi_credentials() {
    let path = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("wifi.conf");
    println!("cargo:rerun-if-changed={}", path.display());
    let Ok(text) = fs::read_to_string(&path) else {
        println!("cargo:warning=no wifi.conf, building without Wi-Fi");
        return;
    };
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    let mut ssid = None;
    let mut password = None;
    let mut spoolman = None;
    let mut bare = Vec::new();
    for line in &lines {
        match split_key(line) {
            // A heading such as `WLAN:` carries no value
            Some((_, value)) if value.is_empty() => {}
            Some((key, value)) if is_ssid_key(&key) => ssid = Some(value),
            Some((key, value)) if is_password_key(&key) => password = Some(value),
            Some((key, value)) if key == "spoolman" => spoolman = Some(value),
            _ => bare.push(unquote(line)),
        }
    }
    // Lines without a known key: name first, then password
    let mut bare = bare.into_iter();
    let ssid = ssid.or_else(|| bare.next());
    let password = password.or_else(|| bare.next());
    let (Some(ssid), Some(password)) = (ssid, password) else {
        panic!("wifi.conf: found no Wi-Fi name and password; write e.g. `ssid=…` and `password=…`");
    };
    println!("cargo:rustc-env=SPOOL_WIFI_SSID={ssid}");
    println!("cargo:rustc-env=SPOOL_WIFI_PASSWORD={password}");
    if let Some(url) = spoolman {
        println!("cargo:rustc-env=SPOOL_SPOOLMAN_URL={url}");
    }
}

/// `key=value` or `key: value`, the key lower case and stripped of quotes.
fn split_key(line: &str) -> Option<(String, String)> {
    let at = line.find(['=', ':'])?;
    let key = unquote(&line[..at]).to_lowercase();
    // A colon inside a value without a key in front, e.g. a password with ':', is no key
    if key.is_empty() || key.contains(' ') {
        return None;
    }
    Some((key, unquote(&line[at + 1..])))
}

fn is_ssid_key(key: &str) -> bool {
    matches!(key, "ssid" | "name" | "wlan" | "wifi" | "wlan-name" | "netz" | "netzwerk")
}

fn is_password_key(key: &str) -> bool {
    matches!(key, "password" | "passwort" | "pass" | "pw" | "kennwort" | "key" | "schlüssel" | "psk")
}

/// Trims spaces and one pair of quotes of any kind ("…", '…', „…“, “…”, »…«), and a trailing
/// comma as in JSON.
fn unquote(s: &str) -> String {
    let s = s.trim().trim_end_matches(',').trim();
    let open = ['"', '\'', '„', '“', '”', '»', '«', '‚', '‘', '’'];
    let s = s.strip_prefix(open).unwrap_or(s);
    let s = s.strip_suffix(open).unwrap_or(s);
    s.to_string()
}
