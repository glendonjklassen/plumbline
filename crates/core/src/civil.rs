use std::sync::atomic::{AtomicI32, Ordering};

pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

static UTC_OFFSET_MIN: AtomicI32 = AtomicI32::new(0);

pub fn set_utc_offset_minutes(minutes: i32) {
    UTC_OFFSET_MIN.store(minutes.clamp(-14 * 60, 14 * 60), Ordering::Relaxed);
}

pub fn utc_offset_minutes() -> i32 {
    UTC_OFFSET_MIN.load(Ordering::Relaxed)
}

pub fn date_to_days(stamp: &str) -> Option<i64> {
    date_to_days_at(stamp, utc_offset_minutes())
}

pub fn date_to_days_at(stamp: &str, offset_min: i32) -> Option<i64> {
    let mut it = stamp.get(0..10)?.split('-');
    let y: i64 = it.next()?.parse().ok()?;
    let m: i64 = it.next()?.parse().ok()?;
    let d: i64 = it.next()?.parse().ok()?;
    let day = days_from_civil(y, m, d);
    let minute_of_day = || -> Option<i64> {
        if !stamp.ends_with('Z') || stamp.as_bytes().get(10) != Some(&b'T') {
            return None;
        }
        let h: i64 = stamp.get(11..13)?.parse().ok()?;
        let min: i64 = stamp.get(14..16)?.parse().ok()?;
        Some(h * 60 + min)
    };
    match minute_of_day() {
        Some(at) => Some(day + (at + offset_min as i64).div_euclid(24 * 60)),
        None => Some(day),
    }
}

pub fn day_of(stamp: &str) -> String {
    match date_to_days(stamp) {
        Some(d) => days_to_date(d),
        None => stamp.to_string(),
    }
}

pub fn days_to_date(days: i64) -> String {
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn add_days(stamp: &str, n: i64) -> String {
    days_to_date(date_to_days(stamp).unwrap_or(0) + n)
}

pub fn stamp_from_epoch_secs(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    format!("{}T{:02}:{:02}:{:02}Z", days_to_date(days), rem / 3600, (rem % 3600) / 60, rem % 60)
}

pub fn days_between(from: &str, to: &str) -> Option<i64> {
    Some(date_to_days(to)? - date_to_days(from)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_utc_instant_is_dated_on_the_readers_own_day() {
        let evening = "2026-11-29T03:41:00Z";
        assert_eq!(days_to_date(date_to_days_at(evening, 0).unwrap()), "2026-11-29");
        assert_eq!(days_to_date(date_to_days_at(evening, -360).unwrap()), "2026-11-28");
        let morning = "2026-11-28T19:00:00Z";
        assert_eq!(days_to_date(date_to_days_at(morning, 13 * 60).unwrap()), "2026-11-29");
        assert_eq!(days_to_date(date_to_days_at("2026-11-29T05:59:59Z", -360).unwrap()), "2026-11-28");
        assert_eq!(days_to_date(date_to_days_at("2026-11-29T06:00:00Z", -360).unwrap()), "2026-11-29");
        assert_eq!(days_to_date(date_to_days_at("2027-01-01T02:00:00Z", -360).unwrap()), "2026-12-31");
        assert_eq!(days_to_date(date_to_days_at("2026-12-31T20:00:00Z", 330).unwrap()), "2027-01-01");
        assert_eq!(days_to_date(date_to_days_at("2026-11-28T18:29:00Z", 330).unwrap()), "2026-11-28");
        assert_eq!(days_to_date(date_to_days_at("2026-11-28T18:30:00Z", 330).unwrap()), "2026-11-29");
    }

    #[test]
    fn a_bare_date_is_already_a_day_and_is_never_moved() {
        for offset in [-720, -360, 0, 330, 840] {
            assert_eq!(days_to_date(date_to_days_at("2026-11-28", offset).unwrap()), "2026-11-28", "{offset}");
        }
        assert_eq!(days_to_date(date_to_days_at("2026-11-29T03:41:00", -360).unwrap()), "2026-11-29");
        assert_eq!(days_to_date(date_to_days_at("2026-11-29 03:41:00Z", -360).unwrap()), "2026-11-29");
        assert_eq!(days_to_date(date_to_days_at("2026-11-29TxxZ", -360).unwrap()), "2026-11-29");
        assert_eq!(date_to_days_at("not a date", -360), None);
    }

    #[test]
    fn with_no_offset_set_every_day_is_the_utc_day() {
        assert_eq!(utc_offset_minutes(), 0);
        assert_eq!(day_of("2026-11-29T03:41:00Z"), "2026-11-29");
        assert_eq!(day_of("2026-11-28"), "2026-11-28");
        assert_eq!(day_of("garbage"), "garbage");
    }

    #[test]
    fn round_trips_and_boundaries() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_to_date(0), "1970-01-01");
        assert_eq!(add_days("2024-02-28T00:00:00Z", 1), "2024-02-29");
        assert_eq!(add_days("2024-02-29T00:00:00Z", 1), "2024-03-01");
        assert_eq!(add_days("2025-02-28T00:00:00Z", 1), "2025-03-01");
        assert_eq!(add_days("2026-12-31T23:59:59Z", 1), "2027-01-01");
        for z in [-100_000i64, -1, 0, 1, 20_000, 100_000] {
            let (y, m, d) = civil_from_days(z);
            assert_eq!(days_from_civil(y, m, d), z, "round trip at {z}");
        }
    }

    #[test]
    fn spans_days_in_both_directions() {
        assert_eq!(days_between("2026-01-01", "2026-01-01"), Some(0));
        assert_eq!(days_between("2026-01-01T09:00:00Z", "2026-12-31T01:00:00Z"), Some(364));
        assert_eq!(days_between("2026-12-31", "2026-01-01"), Some(-364));
        assert_eq!(days_between("2024-01-01", "2025-01-01"), Some(366));
        assert_eq!(days_between("nonsense", "2026-01-01"), None);
    }

    #[test]
    fn parses_bare_dates_and_full_stamps_alike() {
        assert_eq!(date_to_days("2026-07-28"), date_to_days("2026-07-28T13:45:01Z"));
    }

    #[test]
    fn formats_epoch_seconds_as_the_wire_stamp() {
        assert_eq!(stamp_from_epoch_secs(0), "1970-01-01T00:00:00Z");
        assert_eq!(stamp_from_epoch_secs(1), "1970-01-01T00:00:01Z");
        assert_eq!(stamp_from_epoch_secs(86_399), "1970-01-01T23:59:59Z");
        assert_eq!(stamp_from_epoch_secs(86_400), "1970-01-02T00:00:00Z");
        let secs = days_from_civil(2026, 7, 30) * 86_400 + 12 * 3600 + 34 * 60 + 56;
        assert_eq!(stamp_from_epoch_secs(secs), "2026-07-30T12:34:56Z");
        assert_eq!(stamp_from_epoch_secs(-1), "1969-12-31T23:59:59Z");
    }

    #[test]
    fn the_stamp_it_writes_is_one_date_to_days_can_parse() {
        for secs in [0i64, 1_000_000, 1_785_000_000, -86_400] {
            let stamp = stamp_from_epoch_secs(secs);
            assert_eq!(date_to_days(&stamp), Some(secs.div_euclid(86_400)), "{stamp}");
        }
    }
}
