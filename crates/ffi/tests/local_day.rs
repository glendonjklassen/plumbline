use std::collections::HashMap;

use plumbline_core::memory::{self, Card, Grade};
use plumbline_core::{civil, reading, VRef};
use plumbline_ffi::zone::plumbline_set_utc_offset_minutes;

const TOK: &str = "kjv1769-tok2";
const EVENING: &str = "2026-11-29T03:41:00Z";
const MORNING: &str = "2026-11-28T14:00:00Z";
const NEXT_MORNING: &str = "2026-11-29T13:00:00Z";

fn deck(reviewed_at: &str) -> HashMap<VRef, Card> {
    let v = VRef::new("John", 3, 16);
    let mut card = Card::new(v.clone(), TOK, MORNING);
    memory::review(&mut card, Grade::Hard, reviewed_at);
    HashMap::from([(v, card)])
}

#[test]
fn an_evening_west_of_greenwich_is_still_today() {
    assert_eq!(civil::utc_offset_minutes(), 0);
    assert_eq!(reading::day_of(EVENING), "2026-11-29");
    let utc = deck(EVENING);
    assert_eq!(utc[&VRef::new("John", 3, 16)].due, "2026-11-30");
    assert_eq!(memory::activity_by_day(&utc)[0].day, "2026-11-29");
    assert_eq!(memory::today_queue(&deck(MORNING), EVENING, 0).reviewed_today, 0);

    plumbline_set_utc_offset_minutes(-360);
    assert_eq!(civil::utc_offset_minutes(), -360);

    assert_eq!(reading::day_of(EVENING), "2026-11-28");
    assert_eq!(reading::day_of(MORNING), "2026-11-28");
    assert_eq!(reading::day_of(NEXT_MORNING), "2026-11-29");

    let local = deck(EVENING);
    let card = &local[&VRef::new("John", 3, 16)];
    assert_eq!(card.due, "2026-11-29");
    assert_eq!(memory::activity_by_day(&local)[0].day, "2026-11-28");
    assert!(!memory::is_due(card, EVENING));
    assert!(memory::is_due(card, NEXT_MORNING));
    assert_eq!(card.reviews[0].at, EVENING);

    let morning = deck(MORNING);
    assert_eq!(memory::today_queue(&morning, EVENING, 0).reviewed_today, 1);
    assert_eq!(memory::today_queue(&morning, NEXT_MORNING, 0).reviewed_today, 0);
    assert_eq!(memory::pace(&morning, EVENING, None).unwrap()[0].reviews, 1, "the Today window");

    assert_eq!(reading::day_of("2026-11-28"), "2026-11-28");
    assert_eq!(memory::today_queue(&morning, "2026-11-28", 0).reviewed_today, 1);
    assert_eq!(memory::today_queue(&morning, "2026-11-29", 0).reviewed_today, 0);

    plumbline_set_utc_offset_minutes(100_000);
    assert_eq!(civil::utc_offset_minutes(), 14 * 60);
    plumbline_set_utc_offset_minutes(0);
}
