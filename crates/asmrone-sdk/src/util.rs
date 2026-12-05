//! Small helpers shared across the SDK and CLI: work-id parsing and formatting.

use std::fmt;

/// DLsite-style source prefix (`RJ` for audio works, `VJ`/`BJ` for others).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SourcePrefix {
    #[default]
    Rj,
    Vj,
    Bj,
}

impl SourcePrefix {
    pub const fn as_str(self) -> &'static str {
        match self {
            SourcePrefix::Rj => "RJ",
            SourcePrefix::Vj => "VJ",
            SourcePrefix::Bj => "BJ",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "RJ" => Some(SourcePrefix::Rj),
            "VJ" => Some(SourcePrefix::Vj),
            "BJ" => Some(SourcePrefix::Bj),
            _ => None,
        }
    }
}

impl fmt::Display for SourcePrefix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A parsed product identifier such as `RJ01234567`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SourceId {
    pub prefix: SourcePrefix,
    pub number: u32,
}

impl SourceId {
    pub const fn new(prefix: SourcePrefix, number: u32) -> Self {
        Self { prefix, number }
    }

    /// Parse a product id from `RJ123456`, `RJ01234567`, `rj-123456` or a
    /// URL/text containing one. A bare number is interpreted with the supplied
    /// prefix (defaulting to `RJ`).
    pub fn parse(raw: &str) -> Option<Self> {
        Self::parse_with_default(raw, SourcePrefix::Rj)
    }

    pub fn parse_with_default(raw: &str, default_prefix: SourcePrefix) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        if let Some(prefix) = Self::leading_prefix(trimmed) {
            if let Some(number) = Self::digits_after(trimmed, prefix.as_str().len()) {
                return Some(Self { prefix, number });
            }
        }
        if let Some(number) = parse_number(trimmed) {
            return Some(Self {
                prefix: default_prefix,
                number,
            });
        }
        find_embedded_id(trimmed).or_else(|| find_embedded_number(trimmed))
    }

    fn leading_prefix(raw: &str) -> Option<SourcePrefix> {
        let head: String = raw.chars().take(2).collect();
        SourcePrefix::parse(&head)
    }

    fn digits_after(raw: &str, offset: usize) -> Option<u32> {
        let rest = raw.get(offset..)?.trim_start_matches(['-', '_', ' ']);
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        parse_digit_run(&digits)
    }

    /// Numeric work id used by the `/api/workInfo/{id}` endpoints.
    pub const fn numeric_id(self) -> u32 {
        self.number
    }
}

impl fmt::Display for SourceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Matches the web client's `formatProductID`: ids above 1e8 are printed
        // as-is, otherwise they are zero-padded to 8 or 6 digits.
        if self.number > 100_000_000 {
            return write!(f, "{}", self.number);
        }
        let number = if self.number >= 1_000_000 {
            format!("{:08}", self.number)
        } else {
            format!("{:06}", self.number)
        };
        write!(f, "{}{number}", self.prefix)
    }
}

fn parse_digit_run(digits: &str) -> Option<u32> {
    if !(6..=8).contains(&digits.len()) {
        return None;
    }
    digits.parse().ok()
}

fn parse_number(raw: &str) -> Option<u32> {
    if !raw.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let number: u32 = raw.parse().ok()?;
    (number > 0).then_some(number)
}

fn find_embedded_id(raw: &str) -> Option<SourceId> {
    let upper = raw.to_ascii_uppercase();
    let bytes = upper.as_bytes();
    let mut index = 0;
    while index + 2 <= bytes.len() {
        let head = upper.get(index..index + 2)?;
        if let Some(prefix) = SourcePrefix::parse(head) {
            let digits: String = upper[index + 2..]
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            if let Some(number) = parse_digit_run(&digits) {
                return Some(SourceId { prefix, number });
            }
        }
        index += 1;
    }
    None
}

fn find_embedded_number(raw: &str) -> Option<SourceId> {
    let mut run = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_digit() {
            run.push(ch);
        } else if !run.is_empty() {
            if let Some(number) = parse_digit_run(&run) {
                return Some(SourceId {
                    prefix: SourcePrefix::Rj,
                    number,
                });
            }
            run.clear();
        }
    }
    parse_digit_run(&run).map(|number| SourceId {
        prefix: SourcePrefix::Rj,
        number,
    })
}

/// Parse any user-provided work reference into the numeric id the API expects.
pub fn parse_work_id(raw: &str) -> Option<u32> {
    SourceId::parse(raw).map(SourceId::numeric_id)
}

/// Format a numeric id as `RJ01234567`.
pub fn format_work_id(number: u32) -> String {
    SourceId::new(SourcePrefix::Rj, number).to_string()
}

/// Human-readable byte size, e.g. `1.5 GiB`.
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

/// Format a duration in seconds as `1:02:03` (or `2:03` under an hour).
pub fn format_duration(total_seconds: u64) -> String {
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// Decode the `exp` claim of a JWT without verifying the signature.
pub fn jwt_expiry(token: &str) -> Option<i64> {
    use base64::Engine as _;

    let payload = token.split('.').nth(1)?;
    let decoded = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload)
        .ok()?;
    let json: serde_json::Value = serde_json::from_slice(&decoded).ok()?;
    json.get("exp")?.as_i64()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_prefixed_ids() {
        let id = SourceId::parse("RJ01234567").expect("valid id");
        assert_eq!(id.prefix, SourcePrefix::Rj);
        assert_eq!(id.number, 1234567);
        assert_eq!(id.to_string(), "RJ01234567");
    }

    #[test]
    fn parses_bare_numbers() {
        assert_eq!(parse_work_id("123456"), Some(123456));
        assert_eq!(parse_work_id("VJ123456"), Some(123456));
        assert_eq!(format_work_id(123456), "RJ123456");
        assert_eq!(format_work_id(1234567), "RJ01234567");
    }

    #[test]
    fn parses_ids_inside_text() {
        let id = SourceId::parse("https://www.asmr.one/work/RJ01234567").expect("embedded id");
        assert_eq!(id.number, 1234567);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_work_id("hello").is_none());
        assert!(parse_work_id("RJ12").is_none());
    }

    #[test]
    fn formats_bytes_and_duration() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(1536), "1.5 KiB");
        assert_eq!(format_duration(63), "1:03");
        assert_eq!(format_duration(3723), "1:02:03");
    }
}
