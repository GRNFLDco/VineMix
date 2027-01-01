//! UTC instants as the update records store them: .NET ticks and
//! `DateTimeOffset` strings, unchanged since 0.5.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// .NET ticks between 0001-01-01 and 1970-01-01.
const UNIX_EPOCH_TICKS: i64 = 621_355_968_000_000_000;
const TICKS_PER_SECOND: i64 = 10_000_000;

/// Days from 1970-01-01 to a civil date (Howard Hinnant's algorithm).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// A UTC instant as .NET ticks, serialized like `DateTimeOffset.UtcNow`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct UtcTime(pub i64);

impl UtcTime {
    pub fn now() -> Self {
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        Self(UNIX_EPOCH_TICKS + i64::try_from(since.as_nanos() / 100).unwrap_or(0))
    }

    pub fn plus_seconds(self, seconds: i64) -> Self {
        Self(self.0 + seconds * TICKS_PER_SECOND)
    }

    /// The calendar date in local time, such as `7 Dec 2026`.
    pub fn local_date(self) -> String {
        const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        let seconds = (self.0 - UNIX_EPOCH_TICKS).div_euclid(TICKS_PER_SECOND) + crate::time::utc_offset_seconds();
        let (year, month, day) = civil_from_days(seconds.div_euclid(86_400));
        format!("{day} {} {year}", MONTHS[usize::try_from(month - 1).unwrap_or(0).min(11)])
    }

    /// When this was in local time: `today at 4:51 PM`, `yesterday at
    /// 9:05 AM`, or the date for anything older.
    pub fn local_when(self) -> String {
        let offset = crate::time::utc_offset_seconds();
        let seconds = (self.0 - UNIX_EPOCH_TICKS).div_euclid(TICKS_PER_SECOND) + offset;
        let days_ago = (crate::time::unix_seconds() + offset).div_euclid(86_400) - seconds.div_euclid(86_400);
        let of_day = seconds.rem_euclid(86_400);
        let time = || crate::time::short_time(u16::try_from(of_day / 3600).unwrap_or(0), u16::try_from(of_day / 60 % 60).unwrap_or(0));
        match days_ago {
            0 => format!("today at {}", time()),
            1 => format!("yesterday at {}", time()),
            _ => self.local_date(),
        }
    }

    pub fn format(self) -> String {
        let unix = self.0 - UNIX_EPOCH_TICKS;
        let seconds = unix.div_euclid(TICKS_PER_SECOND);
        let fraction = unix.rem_euclid(TICKS_PER_SECOND);
        let days = seconds.div_euclid(86_400);
        let second_of_day = seconds.rem_euclid(86_400);
        let (year, month, day) = civil_from_days(days);
        format!(
            "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{fraction:07}+00:00",
            second_of_day / 3600,
            second_of_day / 60 % 60,
            second_of_day % 60
        )
    }

    /// ISO 8601 with optional fraction and a `Z` or `±hh:mm` offset.
    pub fn parse(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        let number = |range: std::ops::Range<usize>| -> Option<i64> { text.get(range)?.parse().ok() };
        if bytes.len() < 19 || bytes[4] != b'-' || bytes[7] != b'-' || bytes[10] != b'T' || bytes[13] != b':' || bytes[16] != b':' {
            return None;
        }
        let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
        let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 59 {
            return None;
        }
        let mut index = 19;
        let mut fraction = 0i64;
        if bytes.get(index) == Some(&b'.') {
            index += 1;
            let start = index;
            while bytes.get(index).is_some_and(u8::is_ascii_digit) {
                index += 1;
            }
            let digits = &text[start..index];
            if digits.is_empty() || digits.len() > 7 {
                return None;
            }
            fraction = digits.parse::<i64>().ok()? * 10i64.pow(7 - digits.len() as u32);
        }
        let offset_minutes = match &text[index..] {
            "Z" => 0,
            rest if rest.len() == 6 && (rest.starts_with('+') || rest.starts_with('-')) && rest.as_bytes()[3] == b':' => {
                let sign = if rest.starts_with('-') { -1 } else { 1 };
                sign * (rest[1..3].parse::<i64>().ok()? * 60 + rest[4..6].parse::<i64>().ok()?)
            }
            _ => return None,
        };
        let seconds = days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second - offset_minutes * 60;
        Some(Self(UNIX_EPOCH_TICKS + seconds * TICKS_PER_SECOND + fraction))
    }
}

impl Serialize for UtcTime {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.format())
    }
}

impl<'de> Deserialize<'de> for UtcTime {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).ok_or_else(|| serde::de::Error::custom("invalid date"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_match_dotnet() {
        // DateTimeOffset(2026, 11, 7, 2, 3, 4, TimeSpan.Zero).AddTicks(1234567).Ticks
        let time = UtcTime::parse("2026-11-07T02:03:04.1234567+00:00").unwrap();
        assert_eq!(time.format(), "2026-11-07T02:03:04.1234567+00:00");
        assert_eq!(UtcTime::parse("2026-11-07T02:03:04Z").unwrap().0, time.0 - 1_234_567);
        assert_eq!(UtcTime::parse("2026-11-07T03:03:04.1234567+01:00").unwrap(), time);
        // 1970-01-01 is the Unix epoch in ticks.
        assert_eq!(UtcTime::parse("1970-01-01T00:00:00Z").unwrap().0, UNIX_EPOCH_TICKS);
        assert!(UtcTime::parse("2026-13-07T02:03:04Z").is_none());
    }
}
