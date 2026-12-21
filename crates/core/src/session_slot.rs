use serde::{Deserialize, Serialize};

use crate::civil::date_to_days;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum SessionSlot {
    SundayMorning,
    SundayEvening,
    WednesdayEvening,
    Other,
}

impl SessionSlot {
    pub fn token(self) -> &'static str {
        match self {
            SessionSlot::SundayMorning => "sunday-morning",
            SessionSlot::SundayEvening => "sunday-evening",
            SessionSlot::WednesdayEvening => "wednesday-evening",
            SessionSlot::Other => "other",
        }
    }

    pub fn parse(t: &str) -> Option<SessionSlot> {
        match t {
            "sunday-morning" => Some(SessionSlot::SundayMorning),
            "sunday-evening" => Some(SessionSlot::SundayEvening),
            "wednesday-evening" => Some(SessionSlot::WednesdayEvening),
            "other" => Some(SessionSlot::Other),
            _ => None,
        }
    }

    pub const ALL: [SessionSlot; 4] =
        [SessionSlot::SundayMorning, SessionSlot::SundayEvening, SessionSlot::WednesdayEvening, SessionSlot::Other];
}

pub fn weekday(date: &str) -> Option<u8> {
    let days = date_to_days(date)?;
    Some((((days + 4) % 7 + 7) % 7) as u8)
}

pub fn slot_for(date: &str, hour: u32) -> SessionSlot {
    slot_for_at(date, hour * 60, None)
}

pub const SERVICE_WINDOW_MIN: u32 = 180;

pub const SERVICE_LEAD_MIN: u32 = 30;

pub fn slot_for_at(date: &str, minute: u32, sunday_service: Option<u32>) -> SessionSlot {
    let hour = minute / 60;
    match weekday(date) {
        Some(0) => match sunday_service {
            Some(start) if minute + SERVICE_LEAD_MIN >= start && minute < start + SERVICE_WINDOW_MIN => {
                SessionSlot::SundayMorning
            }
            Some(_) if hour >= 12 => SessionSlot::SundayEvening,
            Some(_) => SessionSlot::Other,
            None if hour < 12 => SessionSlot::SundayMorning,
            None => SessionSlot::SundayEvening,
        },
        Some(3) if hour >= 17 => SessionSlot::WednesdayEvening,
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
        let at = |m: u32| slot_for_at(sunday, m, Some(10 * 60 + 30));
        assert_eq!(at(8 * 60), SessionSlot::Other);
        assert_eq!(at(9 * 60 + 59), SessionSlot::Other);
        assert_eq!(at(10 * 60), SessionSlot::SundayMorning, "10:00 is the walk in for a 10:30 service");
        assert_eq!(at(10 * 60 + 29), SessionSlot::SundayMorning);
        assert_eq!(at(10 * 60 + 30), SessionSlot::SundayMorning);
        assert_eq!(at(11 * 60 + 59), SessionSlot::SundayMorning);
        assert_eq!(at(12 * 60 + 15), SessionSlot::SundayMorning, "the late service, past noon");
        assert_eq!(at(13 * 60 + 29), SessionSlot::SundayMorning);
        assert_eq!(at(13 * 60 + 30), SessionSlot::SundayEvening, "13:30 is past the 10:30+3h window");
        assert_eq!(at(19 * 60), SessionSlot::SundayEvening);
    }

    #[test]
    fn an_afternoon_service_still_wins_its_window() {
        let at = |m: u32| slot_for_at("2026-08-16", m, Some(13 * 60));
        assert_eq!(at(12 * 60 + 29), SessionSlot::SundayEvening);
        assert_eq!(at(12 * 60 + 30), SessionSlot::SundayMorning, "the lead outranks the noon split too");
        assert_eq!(at(13 * 60), SessionSlot::SundayMorning);
        assert_eq!(at(15 * 60 + 59), SessionSlot::SundayMorning);
        assert_eq!(at(16 * 60), SessionSlot::SundayEvening);
    }

    #[test]
    fn a_lead_that_would_reach_into_saturday_stops_at_midnight() {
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
        assert_eq!(SessionSlot::parse("friday-vigil"), None);
    }
}
