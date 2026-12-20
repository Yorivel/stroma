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
}
