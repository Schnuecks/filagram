//! Just enough JSON to read Spoolman's answers and web requests: members of an object by
//! name, strings, numbers and booleans. Values stay slices of the text, so nothing is copied but
//! decoded strings.

use alloc::string::String;

/// The text of a JSON answer, up to the last whole character if it was cut short.
pub fn text(json: &[u8]) -> &str {
    match core::str::from_utf8(json) {
        Ok(s) => s,
        Err(e) => core::str::from_utf8(&json[..e.valid_up_to()]).unwrap_or(""),
    }
}

/// The raw value of the member `key` at the top level of the object `obj`; nested objects
/// with the same member name do not count. If the target value itself is a nested object
/// truncated at the buffer end, returns the available prefix so early fields remain readable.
pub fn member<'a>(obj: &'a str, key: &str) -> Option<&'a str> {
    let mut rest = obj.trim_start().strip_prefix('{')?;
    loop {
        rest = rest.trim_start();
        let name_and_more = rest.strip_prefix('"')?;
        let name_len = string_len(name_and_more)?;
        let name = &name_and_more[..name_len];
        let value = name_and_more[name_len + 1..].trim_start().strip_prefix(':')?.trim_start();
        let len = match value_len(value) {
            Some(len) => len,
            // Target object truncated at end of buffer: still return its prefix for nested reads
            None if name == key && value.starts_with('{') => return Some(value),
            None => return None,
        };
        if name == key {
            return Some(&value[..len]);
        }
        rest = value[len..].trim_start();
        rest = rest.strip_prefix(',')?;
    }
}

/// A member that is a string, decoded; `None` for `null` or any other value.
pub fn string(obj: &str, key: &str) -> Option<String> {
    let raw = member(obj, key)?.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = raw[..string_len(raw)?].chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'r' => out.push('\r'),
            'b' | 'f' => {}
            'u' => {
                let hex: String = chars.by_ref().take(4).collect();
                // Surrogate pairs are not decoded; such a character is dropped
                if let Some(c) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    out.push(c);
                }
            }
            c => out.push(c),
        }
    }
    Some(out)
}

/// A member that is a number.
pub fn number(obj: &str, key: &str) -> Option<f64> {
    member(obj, key)?.parse().ok()
}

/// A member that is `true` or `false`.
pub fn boolean(obj: &str, key: &str) -> Option<bool> {
    match member(obj, key)? {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// The values of a JSON array as far as they are complete, and whether the array ended
/// (a long answer may be cut off at the end of the buffer).
pub fn array_items(json: &str) -> Option<(alloc::vec::Vec<&str>, bool)> {
    let mut rest = json.trim_start().strip_prefix('[')?;
    let mut items = alloc::vec::Vec::new();
    loop {
        rest = rest.trim_start();
        if rest.starts_with(']') {
            return Some((items, true));
        }
        let Some(len) = value_len(rest) else {
            return Some((items, false));
        };
        items.push(&rest[..len]);
        rest = rest[len..].trim_start();
        match rest.strip_prefix(',') {
            Some(r) => rest = r,
            None => return Some((items, rest.starts_with(']'))),
        }
    }
}

/// Length of a string body up to (not including) its closing quote; the opening one is gone.
fn string_len(s: &str) -> Option<usize> {
    let mut escaped = false;
    for (i, c) in s.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => return Some(i),
            _ => {}
        }
    }
    None
}

/// Length of the value at the start of `s`.
fn value_len(s: &str) -> Option<usize> {
    match s.chars().next()? {
        '"' => Some(string_len(&s[1..])? + 2),
        '{' | '[' => {
            let mut depth = 0usize;
            let mut i = 0;
            while i < s.len() {
                match s.as_bytes()[i] {
                    b'"' => i += string_len(&s[i + 1..])? + 1,
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(i + 1);
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            None
        }
        // A number at the very end may have been cut short, so it needs what follows it
        _ => s.find([',', '}', ']', ' ', '\r', '\n', '\t']),
    }
}
