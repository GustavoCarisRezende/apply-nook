//! Injectable notion of "now" and "today".
//!
//! Instants are stored in UTC; "today" (used by due dates and focus filters)
//! is the local calendar date of the person.

use chrono::{DateTime, Duration, FixedOffset, Local, NaiveDate, Offset, Utc};
use std::sync::Mutex;

/// Source of the current time.
pub trait Clock: Send + Sync {
    /// Current instant.
    fn now(&self) -> DateTime<Utc>;
    /// Offset of the person's local time zone at `now`.
    fn local_offset(&self) -> FixedOffset;
    /// Local calendar date at `now`.
    fn today(&self) -> NaiveDate {
        self.now().with_timezone(&self.local_offset()).date_naive()
    }
    /// Converts an instant to the local calendar date.
    fn local_date(&self, at: DateTime<Utc>) -> NaiveDate {
        at.with_timezone(&self.local_offset()).date_naive()
    }
}

/// The real system clock (local time zone from the OS).
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
    fn local_offset(&self) -> FixedOffset {
        Local::now().offset().fix()
    }
}

/// A manually controlled clock for tests and demo data.
#[derive(Debug)]
pub struct FixedClock {
    now: Mutex<DateTime<Utc>>,
    offset: FixedOffset,
}

impl FixedClock {
    /// Clock frozen at `now`, with the given local offset in hours (e.g. -3 for Brasília).
    pub fn new(now: DateTime<Utc>, offset_hours: i32) -> Self {
        let offset = FixedOffset::east_opt(offset_hours * 3600).expect("valid offset");
        FixedClock {
            now: Mutex::new(now),
            offset,
        }
    }

    /// Clock at local `date` and `hh:mm` in UTC-3.
    pub fn at_local(date: NaiveDate, hour: u32, minute: u32) -> Self {
        let offset = FixedOffset::east_opt(-3 * 3600).expect("valid offset");
        let local = date.and_hms_opt(hour, minute, 0).expect("valid time");
        let now = local
            .and_local_timezone(offset)
            .single()
            .expect("unambiguous")
            .with_timezone(&Utc);
        FixedClock {
            now: Mutex::new(now),
            offset,
        }
    }

    /// Moves the clock to `now`.
    pub fn set(&self, now: DateTime<Utc>) {
        *self.now.lock().expect("clock lock") = now;
    }

    /// Advances the clock.
    pub fn advance(&self, by: Duration) {
        let mut guard = self.now.lock().expect("clock lock");
        *guard += by;
    }
}

impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        *self.now.lock().expect("clock lock")
    }
    fn local_offset(&self) -> FixedOffset {
        self.offset
    }
}

impl<C: Clock + ?Sized> Clock for std::sync::Arc<C> {
    fn now(&self) -> DateTime<Utc> {
        (**self).now()
    }
    fn local_offset(&self) -> FixedOffset {
        (**self).local_offset()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn today_uses_local_offset() {
        // 01:00 UTC on Dec 5 is still Dec 4 in UTC-3.
        let now = "2026-12-05T01:00:00Z".parse::<DateTime<Utc>>().unwrap();
        let clock = FixedClock::new(now, -3);
        assert_eq!(clock.today(), NaiveDate::from_ymd_opt(2026, 12, 4).unwrap());
    }
}
