//! UTC time to the second: the value a command records and the cutoff a caller
//! gives.
//!
//! The module is handed its instants and reads no clock. Both directions use one
//! formatter, so both share one calendar, and both produce the same fixed-width
//! `YYYY-MM-DDTHH:MM:SSZ`, whose byte order is time order.

use std::time::{SystemTime, UNIX_EPOCH};

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// A full cutoff's bytes, `0` standing for any ASCII digit.
const SHAPE: &[u8] = b"0000-00-00T00:00:00Z";

/// One instant as `YYYY-MM-DDTHH:MM:SSZ`, in years 0000 to 9999.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandTime(String);

impl CommandTime {
    /// The stored text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The instant falls outside years 0000 to 9999.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutOfRange;

impl TryFrom<SystemTime> for CommandTime {
    type Error = OutOfRange;

    fn try_from(instant: SystemTime) -> Result<Self, OutOfRange> {
        unix_seconds(instant)
            .and_then(|seconds| OffsetDateTime::from_unix_timestamp(seconds).ok())
            .and_then(rfc3339)
            .map(CommandTime)
            .ok_or(OutOfRange)
    }
}

/// Whole seconds from the epoch, a fraction going to the earlier second.
fn unix_seconds(instant: SystemTime) -> Option<i64> {
    match instant.duration_since(UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_secs()).ok(),
        Err(error) => {
            let before = error.duration();
            i64::try_from(before.as_secs())
                .ok()?
                .checked_neg()?
                .checked_sub(i64::from(before.subsec_nanos() > 0))
        }
    }
}

/// RFC 3339 text, which the crate refuses outside years 0000 to 9999.
fn rfc3339(at: OffsetDateTime) -> Option<String> {
    at.format(&Rfc3339).ok()
}

/// A `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM:SSZ` cutoff in full, a date meaning
/// midnight UTC. `None` for anything else.
pub fn parse_cutoff(text: &str) -> Option<String> {
    let full = if text.len() == "YYYY-MM-DD".len() {
        format!("{text}T00:00:00Z")
    } else {
        text.to_owned()
    };
    let shaped = full.len() == SHAPE.len()
        && full.bytes().zip(SHAPE).all(|(byte, &shape)| match shape {
            b'0' => byte.is_ascii_digit(),
            _ => byte == shape,
        });
    if !shaped {
        return None;
    }
    // The crate reads second 60 as the instant just before the minute ends, so
    // only text that formats back to itself is accepted.
    let parsed = OffsetDateTime::parse(&full, &Rfc3339).ok()?;
    (rfc3339(parsed)? == full).then_some(full)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;

    /// The instant `millis` milliseconds from the epoch, negative meaning before.
    fn instant(millis: i64) -> SystemTime {
        let distance = Duration::from_millis(millis.unsigned_abs());
        let instant = if millis < 0 {
            UNIX_EPOCH.checked_sub(distance)
        } else {
            UNIX_EPOCH.checked_add(distance)
        };
        instant.expect("the platform represents the instant")
    }

    /// Each instant, in milliseconds from the epoch, and its literal text.
    const INSTANTS: &[(i64, &str)] = &[
        (-62_167_219_200_000, "0000-01-01T00:00:00Z"),
        // A fraction goes to the earlier second on both sides of the epoch.
        (-1_001, "1969-12-31T23:59:58Z"),
        (-1_000, "1969-12-31T23:59:59Z"),
        (-1, "1969-12-31T23:59:59Z"),
        (0, "1970-01-01T00:00:00Z"),
        (999, "1970-01-01T00:00:00Z"),
        (1_709_208_000_000, "2024-02-29T12:00:00Z"),
        (1_767_225_599_999, "2025-12-31T23:59:59Z"),
        (1_767_225_600_000, "2026-01-01T00:00:00Z"),
        (1_798_502_399_999, "2026-12-28T23:59:59Z"),
        (1_798_502_400_000, "2026-12-29T00:00:00Z"),
        (253_402_300_799_999, "9999-12-31T23:59:59Z"),
    ];

    #[test]
    fn a_command_time_is_the_utc_second_that_holds_the_instant() {
        for &(millis, expected) in INSTANTS {
            let time = CommandTime::try_from(instant(millis));
            assert_eq!(
                time.as_ref().map(CommandTime::as_str),
                Ok(expected),
                "{millis}"
            );
        }
    }

    #[test]
    fn an_instant_outside_four_digit_years_is_an_error() {
        for millis in [
            // The year before 0000.
            -62_167_219_200_001,
            // The year 10000.
            253_402_300_800_000,
            // Past what the calendar crate holds, either way.
            -1_000_000_000_000_000,
            1_000_000_000_000_000,
        ] {
            assert_eq!(
                CommandTime::try_from(instant(millis)),
                Err(OutOfRange),
                "{millis}"
            );
        }
    }

    #[test]
    fn every_command_time_is_its_own_cutoff() {
        for &(_, text) in INSTANTS {
            assert_eq!(parse_cutoff(text).as_deref(), Some(text));
        }
    }

    #[test]
    fn a_date_is_midnight_utc() {
        for (date, expected) in [
            ("2024-02-29", "2024-02-29T00:00:00Z"),
            ("2026-12-29", "2026-12-29T00:00:00Z"),
            ("0000-01-01", "0000-01-01T00:00:00Z"),
            ("9999-12-31", "9999-12-31T00:00:00Z"),
        ] {
            assert_eq!(parse_cutoff(date).as_deref(), Some(expected), "{date}");
        }
    }

    #[test]
    fn a_malformed_cutoff_is_refused() {
        for text in [
            "",
            // Impossible dates and times.
            "2026-02-29",
            "2026-02-29T00:00:00Z",
            "2026-13-01",
            "2026-00-01",
            "2026-12-00",
            "2026-12-32",
            "2026-12-29T24:00:00Z",
            "2026-12-29T00:60:00Z",
            "2026-12-29T00:00:60Z",
            // A real leap second.
            "2016-12-31T23:59:60Z",
            // Offsets and fractions, some as wide as an accepted form.
            "2026-12-29T00:00:00+10:00",
            "2026-12-29T00:00:00+00:00",
            "2026-12-29T00:00:00.5Z",
            "2026-12-29T00:00:00.000Z",
            // Case, separators and missing parts.
            "2026-12-29t00:00:00Z",
            "2026-12-29T00:00:00z",
            "2026-12-29 00:00:00Z",
            "2026-12-29T00:00:00",
            "2026-12-29T00:00Z",
            "2026/12/29",
            "2026-1-29",
            "20261229",
            // Whitespace and trailing text.
            " 2026-12-29",
            "2026-12-29 ",
            "2026-12-29\n",
            " 2026-12-29T00:00:00Z",
            "2026-12-29T00:00:00Z ",
            "2026-12-29T",
            "2026-12-29Z",
            "2026-12-29T00:00:00ZZ",
            // Signed years.
            "+2024-02-29",
            "-2024-02-29",
            "+2024-02-29T00:00:00Z",
            "-2024-02-29T00:00:00Z",
            "+202-02-28",
            // Non-ASCII digits, the last two as many bytes as an accepted form.
            "２０２６-12-29",
            "2026-12-２",
            "2026-12-29T00:00:0\u{662}",
            "é026-12-2",
        ] {
            assert_eq!(parse_cutoff(text), None, "{text:?}");
        }
    }
}
