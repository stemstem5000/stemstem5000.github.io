//! Calendar dates as ISO strings (`YYYY-MM-DD`) without time or time zone.
//! Arithmetic works on whole days, so daylight saving time never shifts a day.

/// A date such as `2026-12-14`.
pub type IsoDate = String;

/// Days since 1970-01-01 (Howard Hinnant's `days_from_civil`).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn parts(date: &str) -> Option<(i64, i64, i64)> {
    let bytes = date.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let digits = |r: std::ops::Range<usize>| {
        bytes[r.clone()].iter().all(u8::is_ascii_digit).then(|| date[r].parse::<i64>().ok()).flatten()
    };
    Some((digits(0..4)?, digits(5..7)?, digits(8..10)?))
}

fn to_days(date: &str) -> i64 {
    let (y, m, d) = parts(date).unwrap_or((1970, 1, 1));
    days_from_civil(y, m, d)
}

fn from_days(days: i64) -> IsoDate {
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// True for an existing date written as `YYYY-MM-DD`.
pub fn is_iso_date(value: &str) -> bool {
    parts(value).is_some_and(|(y, m, d)| from_days(days_from_civil(y, m, d)) == value)
}

pub fn add_days(date: &str, days: i64) -> IsoDate {
    from_days(to_days(date) + days)
}

/// Whole days from `from` to `to` (negative if `to` is earlier).
pub fn days_between(from: &str, to: &str) -> i64 {
    to_days(to) - to_days(from)
}

/// 0 = Monday … 6 = Sunday.
pub fn weekday_index(date: &str) -> usize {
    // 1970-01-01 was a Thursday (index 3).
    (to_days(date) + 3).rem_euclid(7) as usize
}

/// The consecutive dates starting at `start`.
pub fn date_range(start: &str, count: i64) -> Vec<IsoDate> {
    (0..count.max(0)).map(|i| add_days(start, i)).collect()
}

/// ISO 8601 week number.
pub fn iso_week(date: &str) -> i64 {
    let thursday = add_days(date, 3 - weekday_index(date) as i64);
    let jan4 = format!("{}-01-04", &thursday[..4]);
    let first_thursday = add_days(&jan4, 3 - weekday_index(&jan4) as i64);
    1 + days_between(&first_thursday, &thursday) / 7
}

/// A date from its parts, e.g. the local date of the device.
pub fn iso_date(year: i64, month: i64, day: i64) -> IsoDate {
    format!("{year:04}-{month:02}-{day:02}")
}

/// Milliseconds since 1970 for `YYYY-MM-DDTHH:MM[:SS[.fff]]Z` (as written by `Date.toISOString()`); None otherwise.
pub fn iso_datetime_millis(text: &str) -> Option<i64> {
    if !is_iso_datetime(text) {
        return None;
    }
    let days = to_days(&text[..10]);
    let number = |r: std::ops::Range<usize>| text.get(r).and_then(|t| t.parse::<i64>().ok());
    let (hours, minutes) = (number(11..13)?, number(14..16)?);
    let rest = &text[16..text.len() - 1];
    let (seconds, millis) = match rest.strip_prefix(':') {
        None => (0, 0),
        Some(s) => {
            let (whole, fraction) = s.split_once('.').map_or((s, ""), |(w, f)| (w, f));
            let millis = format!("{fraction:0<3}")[..3].parse::<i64>().ok()?;
            (whole.parse::<i64>().ok()?, millis)
        }
    };
    Some(((days * 24 + hours) * 60 + minutes) * 60_000 + seconds * 1000 + millis)
}

/// `YYYY-MM-DDTHH:MM[:SS[.fff…]]Z`, as written by `Date.toISOString()`.
pub fn is_iso_datetime(text: &str) -> bool {
    let bytes = text.as_bytes();
    let digits = |range: std::ops::Range<usize>| bytes.get(range).is_some_and(|d| d.iter().all(u8::is_ascii_digit));
    let at = |i: usize, c: u8| bytes.get(i) == Some(&c);
    if !(digits(0..4) && at(4, b'-') && digits(5..7) && at(7, b'-') && digits(8..10) && at(10, b'T'))
        || !(digits(11..13) && at(13, b':') && digits(14..16))
        || !is_iso_date(&text[..10])
    {
        return false;
    }
    let number = |range: std::ops::Range<usize>| text[range].parse::<u32>().unwrap_or(99);
    if number(11..13) > 23 || number(14..16) > 59 {
        return false;
    }
    let Some(rest) = text[16..].strip_suffix('Z') else { return false };
    if rest.is_empty() {
        return true;
    }
    let Some(seconds) = rest.strip_prefix(':') else { return false };
    let (whole, fraction) = seconds.split_once('.').map_or((seconds, None), |(w, f)| (w, Some(f)));
    let two_digits =
        whole.len() == 2 && whole.bytes().all(|b| b.is_ascii_digit()) && whole.parse::<u32>().unwrap_or(99) <= 59;
    two_digits && fraction.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
}

/// `Date.toISOString()` for milliseconds since 1970.
pub fn millis_to_iso(millis: i64) -> String {
    let days = millis.div_euclid(86_400_000);
    let rest = millis.rem_euclid(86_400_000);
    let (h, m, s, ms) = (rest / 3_600_000, rest / 60_000 % 60, rest / 1000 % 60, rest % 1000);
    format!("{}T{h:02}:{m:02}:{s:02}.{ms:03}Z", from_days(days))
}

/// A day as written in Switzerland (`1.3.2027`, `01.03.27`) as `YYYY-MM-DD`; None if it does not exist.
/// Two-digit years are taken as 20xx.
pub fn parse_swiss_date(text: &str) -> Option<String> {
    let mut fields = text.trim().split('.');
    let mut number = |max_len: usize| {
        let field = fields.next()?.trim();
        (!field.is_empty() && field.len() <= max_len && field.bytes().all(|b| b.is_ascii_digit()))
            .then(|| field.parse::<i64>().ok())
            .flatten()
            .map(|n| (n, field.len()))
    };
    let (d, _) = number(2)?;
    let (m, _) = number(2)?;
    let (y, len) = number(4)?;
    if fields.next().is_some_and(|rest| !rest.trim().is_empty()) {
        return None;
    }
    let y = match len {
        2 => 2000 + y,
        4 => y,
        _ => return None,
    };
    let iso = format!("{y:04}-{m:02}-{d:02}");
    is_iso_date(&iso).then_some(iso)
}

/// `YYYY-MM-DD` as written in Switzerland (`01.03.2027`); anything else unchanged.
pub fn format_swiss_date(iso: &str) -> String {
    match parts(iso) {
        Some((y, m, d)) if is_iso_date(iso) => format!("{d:02}.{m:02}.{y:04}"),
        _ => iso.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::is_iso_datetime;

    #[test]
    fn accepts_iso_timestamps_in_utc() {
        for valid in ["2026-11-28T10:00:00.000Z", "2026-11-28T10:00:00Z", "2026-11-28T10:00Z"] {
            assert!(is_iso_datetime(valid), "{valid}");
        }
        for invalid in [
            "2026-11-28T10:00:00+01:00",
            "2026-13-28T10:00:00Z",
            "2026-02-30T10:00:00Z",
            "2026-11-28T10:00:00.Z",
            "gestern",
        ] {
            assert!(!is_iso_datetime(invalid), "{invalid}");
        }
    }
}
