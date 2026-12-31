//! Local wall-clock formatting through Win32, without a date crate.

use windows::core::PCWSTR;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Globalization::{GetTimeFormatEx, TIME_NOSECONDS};
use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};

pub fn local_time() -> SYSTEMTIME {
    // SAFETY: trivial Win32 call.
    unsafe { GetLocalTime() }
}

/// ISO-8601 local timestamp with milliseconds, e.g. `2026-11-06T14:03:22.125`.
pub fn local_timestamp() -> String {
    let t = local_time();
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
    )
}

/// `HH:mm:ss` local clock time for activity entries (`Time.ToString("HH:mm:ss")`).
pub fn clock(time: std::time::SystemTime) -> String {
    let now = std::time::SystemTime::now();
    let ago = now.duration_since(time).unwrap_or_default();
    let t = local_time();
    let seconds_now = i64::from(t.wHour) * 3600 + i64::from(t.wMinute) * 60 + i64::from(t.wSecond);
    let total = (seconds_now - i64::try_from(ago.as_secs()).unwrap_or(0)).rem_euclid(24 * 3600);
    format!("{:02}:{:02}:{:02}", total / 3600, total / 60 % 60, total % 60)
}

/// Local time's current offset from UTC in seconds, to the nearest quarter
/// hour (every time zone offset is a multiple of 15 minutes).
pub fn utc_offset_seconds() -> i64 {
    // SAFETY: trivial Win32 calls.
    let (local, utc) = unsafe { (GetLocalTime(), GetSystemTime()) };
    let date = |t: &SYSTEMTIME| (t.wYear, t.wMonth, t.wDay);
    let day = match date(&local).cmp(&date(&utc)) {
        std::cmp::Ordering::Greater => 86_400,
        std::cmp::Ordering::Less => -86_400,
        std::cmp::Ordering::Equal => 0,
    };
    let of_day = |t: &SYSTEMTIME| i64::from(t.wHour) * 3600 + i64::from(t.wMinute) * 60 + i64::from(t.wSecond);
    let offset = day + of_day(&local) - of_day(&utc);
    (offset as f64 / 900.0).round() as i64 * 900
}

/// A clock time in the user's own Windows format, such as `4:51 PM` or
/// `16:51`.
pub fn short_time(hour: u16, minute: u16) -> String {
    let time = SYSTEMTIME { wYear: 2000, wMonth: 1, wDay: 1, wHour: hour, wMinute: minute, ..Default::default() };
    let mut buffer = [0u16; 64];
    // SAFETY: `time` and `buffer` outlive the call, which writes at most
    // `buffer.len()` characters and returns the count with the terminator.
    let length = unsafe { GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, Some(&raw const time), PCWSTR::null(), Some(&mut buffer)) };
    match usize::try_from(length) {
        Ok(length) if length > 1 => String::from_utf16_lossy(&buffer[..length - 1]),
        _ => format!("{hour:02}:{minute:02}"),
    }
}

/// Seconds since the Unix epoch.
pub fn unix_seconds() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// `yyyyMMdd-HHmmss` local time for file names.
pub fn file_stamp() -> String {
    let t = local_time();
    format!("{:04}{:02}{:02}-{:02}{:02}{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}
