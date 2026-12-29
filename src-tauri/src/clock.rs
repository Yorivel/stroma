//! Times as Stroma keeps and compares them: whole seconds since 1970 (UTC).

use std::time::{SystemTime, UNIX_EPOCH};

/// `t` in seconds since 1970; 0 for a time before it.
pub fn secs(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Now, in seconds since 1970.
pub fn now() -> u64 {
    secs(SystemTime::now())
}

/// When the file was last changed, in seconds since 1970; 0 when the system can't tell.
pub fn modified(meta: &std::fs::Metadata) -> u64 {
    meta.modified().map_or(0, secs)
}

/// Today as the user's calendar has it (Windows' time zone), as `2026-12-26`: for names people read.
pub fn today() -> String {
    stamp()[..10].to_owned()
}

/// Now as the user's clock has it, as `2026-12-26 21.05.09`: for the names of folders, which sort by it.
#[allow(unsafe_code)] // (a call into Windows)
pub fn stamp() -> String {
    #[cfg(windows)]
    {
        // SAFETY: it takes nothing and answers with a plain value.
        let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        format!(
            "{:04}-{:02}-{:02} {:02}.{:02}.{:02}",
            now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute, now.wSecond
        )
    }
    #[cfg(not(windows))]
    {
        let now = crate::library::install::now();
        let time = now.time.map_or_default(|t| format!("{:02}.{:02}.{:02}", t.hour, t.minute, t.second.unwrap_or(0)));
        format!("{} {time}", now.date.map_or_else(|| "0000-00-00".to_owned(), |d| d.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn seconds_since_1970() {
        assert_eq!(secs(UNIX_EPOCH + Duration::from_millis(90_500)), 90);
        assert_eq!(secs(UNIX_EPOCH - Duration::from_secs(1)), 0);
        assert!(now() > 1_700_000_000);
    }

    #[test]
    fn today_is_the_users_day() {
        let today: toml::value::Datetime = today().parse().expect("a date");
        let day = |d: toml::value::Date| u32::from(d.year) * 372 + u32::from(d.month) * 31 + u32::from(d.day);
        let utc = crate::library::install::now().date.map(day).unwrap();
        // (a time zone is at most a day away)
        assert!(day(today.date.unwrap()).abs_diff(utc) <= 4, "{today}");
        assert!(today.time.is_none());
    }
}
