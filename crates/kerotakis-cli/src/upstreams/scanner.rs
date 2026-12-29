//! Source-text matcher and Rust literal scanner for `upstreams.toml` auditing.

use super::VALUE_BOUND_FIELDS;

// ---------------------------------------------------------------- matching --

/// Case-insensitive, whole-word-anchored containment.
///
/// The anchoring is not decoration. An unanchored `"ECHA"` matches
/// `"mechanism"`, and it did: the first draft of this lint reported
/// `legacy/CO` and `legacy/Fe+2` as ECHA offenders on the strength of the
/// phrases "the gas mechanism packs" and "its mechanism". Both are clean.
///
/// A boundary is any position where the neighbouring character is not
/// alphanumeric. `.`, `-`, `/` and `(` are therefore boundaries, which is what
/// lets `webbook.nist.gov` match inside a URL and `CRC Handbook` match before
/// a comma.
pub(super) fn names_source(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let hay: Vec<char> = haystack.chars().collect();
    let pin: Vec<char> = needle.chars().collect();
    if pin.len() > hay.len() {
        return false;
    }
    let lower = |c: char| c.to_lowercase().next().unwrap_or(c);
    for start in 0..=(hay.len() - pin.len()) {
        if !(0..pin.len()).all(|i| lower(hay[start + i]) == lower(pin[i])) {
            continue;
        }
        let before_ok = start == 0 || !hay[start - 1].is_alphanumeric();
        let end = start + pin.len();
        let after_ok = end == hay.len() || !hay[end].is_alphanumeric();
        if before_ok && after_ok {
            return true;
        }
    }
    false
}

/// Collapse whitespace so a citation wrapped across source lines still reads
/// as one sentence. Rust's `\`-at-end-of-line continuation leaves the newline
/// and the following indentation inside the literal.
pub(super) fn flatten(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            space = true;
        } else {
            if space && !out.is_empty() {
                out.push(' ');
            }
            space = false;
            out.push(ch);
        }
    }
    out
}

pub(super) fn excerpt(text: &str) -> String {
    let flat = flatten(text);
    let chars: Vec<char> = flat.chars().collect();
    if chars.len() <= 96 {
        flat
    } else {
        format!("{}…", chars[..96].iter().collect::<String>())
    }
}

// ---------------------------------------------------------------- scanning --

/// A value-bound provenance string found in Rust source.
#[derive(Debug)]
pub(super) struct Bound {
    pub(super) line: usize,
    pub(super) text: String,
}

/// Find every `<field>: "<literal>"` in Rust source, skipping comments.
///
/// Deliberately a scanner and not a parser. It tracks line comments, block
/// comments and string literals well enough to know which is which, which is
/// the only structural fact the rule needs. It does not resolve `concat!`,
/// `format!` or constants — see the module docs.
pub(super) fn scan_rust(text: &str) -> Vec<Bound> {
    let chars: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    let mut line = 1usize;
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        // Comments: skipped entirely. This is the claim/commentary split.
        if ch == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if ch == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
            i += 2;
            let mut depth = 1usize;
            while i < chars.len() && depth > 0 {
                if chars[i] == '\n' {
                    line += 1;
                }
                if chars[i] == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
                    depth += 1;
                    i += 2;
                    continue;
                }
                if chars[i] == '*' && i + 1 < chars.len() && chars[i + 1] == '/' {
                    depth -= 1;
                    i += 2;
                    continue;
                }
                i += 1;
            }
            continue;
        }
        if ch == '"' {
            // A string literal not preceded by a field name: skip it whole, so
            // that a citation quoted INSIDE another string cannot be read as a
            // field of its own.
            let (end, lines, _) = read_string(&chars, i);
            line += lines;
            i = end;
            continue;
        }
        if !ch.is_alphabetic() && ch != '_' {
            i += 1;
            continue;
        }
        // An identifier. Is it one of our field names, followed by `:` then a
        // string literal?
        let start = i;
        while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
            i += 1;
        }
        let ident: String = chars[start..i].iter().collect();
        if !VALUE_BOUND_FIELDS.contains(&ident.as_str()) {
            continue;
        }
        let mut j = i;
        while j < chars.len() && (chars[j] == ' ' || chars[j] == '\t') {
            j += 1;
        }
        // `source_id:` is a different field and was already excluded by the
        // identifier scan; `source :` with a space is accepted.
        if j >= chars.len() || chars[j] != ':' {
            continue;
        }
        j += 1;
        let mut newlines = 0usize;
        while j < chars.len() && chars[j].is_whitespace() {
            if chars[j] == '\n' {
                newlines += 1;
            }
            j += 1;
        }
        if j >= chars.len() || chars[j] != '"' {
            continue;
        }
        let (end, lines, body) = read_string(&chars, j);
        found.push(Bound {
            line: line + newlines,
            text: body,
        });
        line += newlines + lines;
        i = end;
    }
    found
}

/// Read a `"`-delimited literal starting at `chars[at]`.
///
/// Returns the index just past the closing quote, the number of newlines
/// consumed, and the body with `\`-escapes resolved well enough to match on.
fn read_string(chars: &[char], at: usize) -> (usize, usize, String) {
    let mut i = at + 1;
    let mut lines = 0usize;
    let mut body = String::new();
    while i < chars.len() {
        let ch = chars[i];
        if ch == '\\' && i + 1 < chars.len() {
            let next = chars[i + 1];
            match next {
                'n' | 't' | 'r' => body.push(' '),
                '\n' => {
                    lines += 1;
                    body.push(' ');
                }
                other => body.push(other),
            }
            i += 2;
            continue;
        }
        if ch == '"' {
            return (i + 1, lines, body);
        }
        if ch == '\n' {
            lines += 1;
        }
        body.push(ch);
        i += 1;
    }
    (i, lines, body)
}

// ------------------------------------------------------------------- audit --
