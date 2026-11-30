//! "Today" is the reader's own day, through the real ABI call that sets it.
//!
//! Its own test binary, on purpose: the offset is process-wide, and every other
//! test in the crate dates its fixed stamps with none set. One test function
//! for the same reason — two would race on it.
//!
//! The scene is the report this fixes (maintainer, 2026-11-28): a reader at
//! UTC−6, at 9:41 in the evening of the 28th, which is 03:41 on the 29th in
//! UTC. Before the offset, everything below was dated the 29th: the evening's
//! work belonged to "tomorrow", and today's had already rolled over.
//!
//! Can it fail? Each assertion is made twice, once with no offset — where it
//! must give the UTC answer — and once with it, where it must give the other.
//! A setter that stored nothing fails the second; an offset applied with the
//! wrong sign lands on the 30th and fails it too; one applied to bare dates
//! moves `due` and fails the last block.

use std::collections::HashMap;

use plumbline_core::memory::{self, Card, Grade};
use plumbline_core::{civil, reading, VRef};
use plumbline_ffi::zone::plumbline_set_utc_offset_minutes;

const TOK: &str = "kjv1769-tok2";
/// 9:41 pm on the 28th at UTC−6.
const EVENING: &str = "2026-11-29T03:41:00Z";
/// 8:00 am on the 28th at UTC−6: the same local day, thirteen hours earlier.
const MORNING: &str = "2026-11-28T14:00:00Z";
/// 7:00 am on the 29th at UTC−6: the next local day.
const NEXT_MORNING: &str = "2026-11-29T13:00:00Z";

fn deck(reviewed_at: &str) -> HashMap<VRef, Card> {
    let v = VRef::new("John", 3, 16);
    let mut card = Card::new(v.clone(), TOK, MORNING);
    memory::review(&mut card, Grade::Hard, reviewed_at);
    HashMap::from([(v, card)])
}

#[test]
fn an_evening_west_of_greenwich_is_still_today() {
    // No offset: the UTC day, as before.
    assert_eq!(civil::utc_offset_minutes(), 0);
    assert_eq!(reading::day_of(EVENING), "2026-11-29");
    let utc = deck(EVENING);
    assert_eq!(utc[&VRef::new("John", 3, 16)].due, "2026-11-30");
    assert_eq!(memory::activity_by_day(&utc)[0].day, "2026-11-29");
    // The morning's review is not "today" by the evening: the day rolled over.
    assert_eq!(memory::today_queue(&deck(MORNING), EVENING, 0).reviewed_today, 0);

    plumbline_set_utc_offset_minutes(-360);
    assert_eq!(civil::utc_offset_minutes(), -360);

    // The evening is the 28th.
    assert_eq!(reading::day_of(EVENING), "2026-11-28");
    assert_eq!(reading::day_of(MORNING), "2026-11-28");
    assert_eq!(reading::day_of(NEXT_MORNING), "2026-11-29");

    // A verse reviewed that evening was reviewed on the 28th, is due the 29th,
    // and is not due again that same night.
    let local = deck(EVENING);
    let card = &local[&VRef::new("John", 3, 16)];
    assert_eq!(card.due, "2026-11-29");
    assert_eq!(memory::activity_by_day(&local)[0].day, "2026-11-28");
    assert!(!memory::is_due(card, EVENING));
    assert!(memory::is_due(card, NEXT_MORNING));
    // The stamp itself is untouched: still the UTC instant, for ordering.
    assert_eq!(card.reviews[0].at, EVENING);

    // What was done in the morning is still today's work in the evening — the
    // daily cap does not reopen at six — and is yesterday's by the next morning.
    let morning = deck(MORNING);
    assert_eq!(memory::today_queue(&morning, EVENING, 0).reviewed_today, 1);
    assert_eq!(memory::today_queue(&morning, NEXT_MORNING, 0).reviewed_today, 0);
    assert_eq!(memory::pace(&morning, EVENING, None).unwrap()[0].reviews, 1, "the Today window");

    // A bare date is a day already and does not move: what the shell asks
    // about ("2026-11-28") and what a card stores as `due`.
    assert_eq!(reading::day_of("2026-11-28"), "2026-11-28");
    assert_eq!(memory::today_queue(&morning, "2026-11-28", 0).reviewed_today, 1);
    assert_eq!(memory::today_queue(&morning, "2026-11-29", 0).reviewed_today, 0);

    // Out of range is clamped, not trusted.
    plumbline_set_utc_offset_minutes(100_000);
    assert_eq!(civil::utc_offset_minutes(), 14 * 60);
    plumbline_set_utc_offset_minutes(0);
}
