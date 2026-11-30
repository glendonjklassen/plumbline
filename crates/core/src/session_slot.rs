//! Which SEATING a reader is in, so opening the app at church resumes church and
//! opening it on a Tuesday morning resumes Tuesday morning.
//!
//! A reader's last chapter is not one thing: somebody who studies on weekday
//! mornings, sits in a Sunday service and goes to a Wednesday meeting has three
//! separate places they were, and one "last chapter" serves whichever they did
//! most recently. A position per SLOT picks up each of them where it was left.
//!
//! The boundaries are a judgement, stated here rather than buried in a shell:
//!
//! | slot               | when                        |
//! |--------------------|-----------------------------|
//! | `sunday-morning`   | Sunday before noon          |
//! | `sunday-evening`   | Sunday from noon            |
//! | `wednesday-evening`| Wednesday from 5pm          |
//! | `other`            | everything else             |
//!
//! Wednesday MORNING is deliberately `other`: the slot exists for the midweek
//! meeting, and a Wednesday morning is a weekday morning like any other. When
//! the reader sets a Sunday service time
//! ([`crate::config::Config::sunday_service`]), `sunday-morning` stops meaning
//! "before noon" and starts meaning AT CHURCH — see [`slot_for_at`].
//!
//! The shell passes its own LOCAL date and hour. The core has no clock and no
//! timezone, and a slot computed in UTC would put a Sunday-evening service in
//! Monday for half the world.

use serde::{Deserialize, Serialize};

use crate::civil::date_to_days;

/// A seating a reading position is remembered against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionSlot {
    SundayMorning,
    SundayEvening,
    WednesdayEvening,
    Other,
}

impl SessionSlot {
    /// The token stored in the config. Frozen once written into a reader's file.
    pub fn token(self) -> &'static str {
        match self {
            SessionSlot::SundayMorning => "sunday-morning",
            SessionSlot::SundayEvening => "sunday-evening",
            SessionSlot::WednesdayEvening => "wednesday-evening",
            SessionSlot::Other => "other",
        }
    }

    /// A token back to a slot. An unknown token (a later build's) answers `None`
    /// rather than `Other`, so a caller can tell "I do not know this slot" from
    /// "this is the everyday one".
    pub fn parse(t: &str) -> Option<SessionSlot> {
        match t {
            "sunday-morning" => Some(SessionSlot::SundayMorning),
            "sunday-evening" => Some(SessionSlot::SundayEvening),
            "wednesday-evening" => Some(SessionSlot::WednesdayEvening),
            "other" => Some(SessionSlot::Other),
            _ => None,
        }
    }

    /// Every slot, for a shell enumerating them.
    pub const ALL: [SessionSlot; 4] =
        [SessionSlot::SundayMorning, SessionSlot::SundayEvening, SessionSlot::WednesdayEvening, SessionSlot::Other];
}

/// Day of the week for a `YYYY-MM-DD` date: 0 = Sunday … 6 = Saturday.
///
/// The `+ 4` is because 1970-01-01 was a Thursday. `date_to_days` is negative
/// before the epoch, so the remainder is brought back into range.
pub fn weekday(date: &str) -> Option<u8> {
    let days = date_to_days(date)?;
    Some((((days + 4) % 7 + 7) % 7) as u8)
}

/// The slot a local date and hour fall in. `hour` is 0–23 local time.
pub fn slot_for(date: &str, hour: u32) -> SessionSlot {
    slot_for_at(date, hour * 60, None)
}

/// How long a Sunday service window lasts after the start, in minutes. Three
/// hours, not one service's length: a church with two morning services has one
/// stored time, and at 90 minutes the late service fell outside it — the
/// reader's place and the Sunday verse numbers were both gone by the second
/// sermon (maintainer, 2026-11-29).
pub const SERVICE_WINDOW_MIN: u32 = 180;

/// How long BEFORE the service start the window opens, in minutes: the walk in
/// from the car and the minutes in the pew before the first hymn. Without it
/// the app opened at 10:20 for a 10:30 service was ordinary reading — and a
/// seating being resolved once per launch, it stayed ordinary reading through
/// the whole service (maintainer, 2026-09-21).
pub const SERVICE_LEAD_MIN: u32 = 30;

/// The slot a local date and minute-of-day fall in, honouring a configured
/// Sunday service time. `minute` is 0–1439 local; `sunday_service` is the
/// service start in minutes since local midnight, or `None` when unset.
///
/// With a service time set, `sunday-morning` means AT CHURCH: from
/// [`SERVICE_LEAD_MIN`] before the start until [`SERVICE_WINDOW_MIN`] after it,
/// wherever in the day that lands (an afternoon congregation is still the Sunday
/// service). The rest of Sunday keeps the noon split, and the hours before the
/// lead are ordinary reading, so an early Sunday riser resumes Saturday night's
/// study.
pub fn slot_for_at(date: &str, minute: u32, sunday_service: Option<u32>) -> SessionSlot {
    let hour = minute / 60;
    match weekday(date) {
        Some(0) => match sunday_service {
            // `minute + LEAD >= start`, never `minute >= start - LEAD`: a service
            // inside the first half hour of the day would underflow.
            Some(start) if minute + SERVICE_LEAD_MIN >= start && minute < start + SERVICE_WINDOW_MIN => {
                SessionSlot::SundayMorning
            }
            Some(_) if hour >= 12 => SessionSlot::SundayEvening,
            Some(_) => SessionSlot::Other,
            None if hour < 12 => SessionSlot::SundayMorning,
            None => SessionSlot::SundayEvening,
        },
        Some(3) if hour >= 17 => SessionSlot::WednesdayEvening,
        // An unparseable date is the everyday slot: a shell with a broken clock
        // should still open a Bible.
        _ => SessionSlot::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekdays_are_right_against_known_dates() {
        assert_eq!(weekday("1970-01-01"), Some(4), "the epoch was a Thursday");
        assert_eq!(weekday("2026-08-13"), Some(4), "a Thursday");
        assert_eq!(weekday("2026-08-16"), Some(0), "a Sunday");
        assert_eq!(weekday("2026-08-19"), Some(3), "a Wednesday");
        assert_eq!(weekday("2000-01-01"), Some(6), "a Saturday");
        // Before the epoch, where a naive `%` would answer negative.
        assert_eq!(weekday("1969-12-31"), Some(3), "a Wednesday");
        assert_eq!(weekday("1900-01-01"), Some(1), "a Monday");
    }

    #[test]
    fn sunday_splits_at_noon() {
        assert_eq!(slot_for("2026-08-16", 0), SessionSlot::SundayMorning);
        assert_eq!(slot_for("2026-08-16", 11), SessionSlot::SundayMorning);
        assert_eq!(slot_for("2026-08-16", 12), SessionSlot::SundayEvening, "noon is the evening side");
        assert_eq!(slot_for("2026-08-16", 23), SessionSlot::SundayEvening);
    }

    #[test]
    fn wednesday_is_only_an_evening() {
        assert_eq!(slot_for("2026-08-19", 9), SessionSlot::Other);
        assert_eq!(slot_for("2026-08-19", 16), SessionSlot::Other);
        assert_eq!(slot_for("2026-08-19", 17), SessionSlot::WednesdayEvening);
        assert_eq!(slot_for("2026-08-19", 22), SessionSlot::WednesdayEvening);
    }

    #[test]
    fn every_other_day_is_the_everyday_slot() {
        for date in ["2026-08-17", "2026-08-18", "2026-08-20", "2026-08-21", "2026-08-22"] {
            for hour in [0, 9, 12, 19, 23] {
                assert_eq!(slot_for(date, hour), SessionSlot::Other, "{date} {hour}h");
            }
        }
    }

    #[test]
    fn a_service_time_makes_sunday_morning_mean_at_church() {
        let sunday = "2026-08-16";
        // Church at 10:30.
        let at = |m: u32| slot_for_at(sunday, m, Some(10 * 60 + 30));
        // Before the lead: ordinary reading, so an early riser resumes Saturday
        // night's study.
        assert_eq!(at(8 * 60), SessionSlot::Other);
        assert_eq!(at(9 * 60 + 59), SessionSlot::Other);
        // The window: half an hour before the start — arriving is being there —
        // through 3 hours after it, which takes in a late service too.
        assert_eq!(at(10 * 60), SessionSlot::SundayMorning, "10:00 is the walk in for a 10:30 service");
        assert_eq!(at(10 * 60 + 29), SessionSlot::SundayMorning);
        assert_eq!(at(10 * 60 + 30), SessionSlot::SundayMorning);
        assert_eq!(at(11 * 60 + 59), SessionSlot::SundayMorning);
        assert_eq!(at(12 * 60 + 15), SessionSlot::SundayMorning, "the late service, past noon");
        assert_eq!(at(13 * 60 + 29), SessionSlot::SundayMorning);
        // Past start + 3h, noon-side minutes fall to the evening slot as before.
        assert_eq!(at(13 * 60 + 30), SessionSlot::SundayEvening, "13:30 is past the 10:30+3h window");
        assert_eq!(at(19 * 60), SessionSlot::SundayEvening);
    }

    #[test]
    fn an_afternoon_service_still_wins_its_window() {
        // A 1pm congregation: the window outranks the noon split.
        let at = |m: u32| slot_for_at("2026-08-16", m, Some(13 * 60));
        assert_eq!(at(12 * 60 + 29), SessionSlot::SundayEvening);
        assert_eq!(at(12 * 60 + 30), SessionSlot::SundayMorning, "the lead outranks the noon split too");
        assert_eq!(at(13 * 60), SessionSlot::SundayMorning);
        assert_eq!(at(15 * 60 + 59), SessionSlot::SundayMorning);
        assert_eq!(at(16 * 60), SessionSlot::SundayEvening);
    }

    #[test]
    fn a_lead_that_would_reach_into_saturday_stops_at_midnight() {
        // A 00:10 service: the lead cannot underflow the day, and Saturday's
        // last minutes are Saturday's.
        assert_eq!(slot_for_at("2026-08-16", 0, Some(10)), SessionSlot::SundayMorning);
        assert_eq!(slot_for_at("2026-08-15", 23 * 60 + 50, Some(10)), SessionSlot::Other, "a Saturday");
    }

    #[test]
    fn a_service_time_changes_nothing_off_sunday() {
        assert_eq!(slot_for_at("2026-08-19", 10 * 60 + 45, Some(10 * 60 + 30)), SessionSlot::Other, "a Wednesday");
        assert_eq!(slot_for_at("2026-08-19", 18 * 60, Some(10 * 60 + 30)), SessionSlot::WednesdayEvening);
    }

    #[test]
    fn no_service_time_keeps_the_noon_rule() {
        assert_eq!(slot_for_at("2026-08-16", 11 * 60, None), SessionSlot::SundayMorning);
        assert_eq!(slot_for_at("2026-08-16", 12 * 60, None), SessionSlot::SundayEvening);
    }

    #[test]
    fn a_broken_clock_still_opens_a_bible() {
        assert_eq!(slot_for("not-a-date", 9), SessionSlot::Other);
        assert_eq!(slot_for("", 9), SessionSlot::Other);
    }

    #[test]
    fn tokens_round_trip_and_an_unknown_one_is_none() {
        for s in SessionSlot::ALL {
            assert_eq!(SessionSlot::parse(s.token()), Some(s));
        }
        // Not `Other`: a later build's token would otherwise silently overwrite
        // the everyday slot's position.
        assert_eq!(SessionSlot::parse("friday-vigil"), None);
    }
}
