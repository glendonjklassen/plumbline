use super::*;

fn read(id: &'static str, days: i64, words: u64, prev_days: i64, prev_words: u64) -> PaceWindow {
    PaceWindow {
        id,
        days,
        words,
        chapters: 0,
        words_per_day: 0.0,
        chapters_per_day: 0.0,
        prev_days,
        prev_words,
        prev_chapters: 0,
    }
}
fn day(words: u64, prev_words: u64) -> PaceWindow {
    read("day", 1, words, 7, prev_words)
}
fn mem(
    id: &'static str,
    days: i64,
    kept: u32,
    kept_of: u32,
    prev_days: i64,
    prev_kept: u32,
    added: u32,
) -> MemoryWindow {
    MemoryWindow { id, days, reviews: 0, added, prev_days, prev_reviews: 0, prev_added: 0, kept, kept_of, prev_kept }
}
fn pray(id: &'static str, days: i64, prayed_days: u32, prev_days: i64, prev_prayed_days: u32) -> PrayerWindow {
    PrayerWindow { id, days, prayed_days, prev_days, prev_prayed_days }
}

fn rank(s: &Standing) -> u32 {
    let level = ["none", "empty", "low", "most", "steady", "ahead", "best"].iter().position(|x| *x == s.id).unwrap();
    level as u32 * 1000 + s.ahead * 100 + s.read * 10 + s.mem
}

#[test]
fn a_reader_over_the_yearly_pace_is_told_what_holding_the_earlier_period_takes() {
    let s = standing_of("day", &[day(2500, 35000)], &[], &[], 0);
    assert_eq!(s.id, "steady");
    assert_eq!(s.next, Some(Next::Read { words: 2000, today: true }));
    assert_eq!(standing_of("day", &[day(4500, 35000)], &[], &[], 0).id, "ahead");
}

#[test]
fn under_the_yearly_pace_the_next_badge_is_the_pace_or_ten_percent_up_whichever_is_nearer() {
    assert_eq!(standing_of("day", &[day(1000, 7000)], &[], &[], 0).next, Some(Next::Read { words: 101, today: true }));
    assert_eq!(standing_of("day", &[day(2100, 14700)], &[], &[], 0).next, Some(Next::Read { words: 62, today: true }));
}

#[test]
fn past_the_star_the_next_badge_is_the_next_time_a_year_through_the_bible() {
    let s = standing_of("day", &[day(3000, 7000)], &[], &[], 0);
    assert_eq!((s.id, s.read), ("ahead", 1));
    assert_eq!(s.next, Some(Next::Besides { have: "read" }));
    let all = read("all", 10, 30000, 0, 0);
    let words = (2.0 * YEAR_WORDS_A_DAY - 3000.0) as u64;
    assert_eq!(standing_of("all", &[all], &[], &[], 0).next, Some(Next::Read { words, today: false }));
}

struct Seeded(u32);
impl Seeded {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let a = self.0;
        let mut x = (a ^ (a >> 15)).wrapping_mul(1 | a);
        x = x.wrapping_add((x ^ (x >> 7)).wrapping_mul(61 | x)) ^ x;
        f64::from(x ^ (x >> 14)) / 4_294_967_296.0
    }
    fn int(&mut self, n: u32) -> u32 {
        (self.next() * f64::from(n)).floor() as u32
    }
}

#[derive(Clone, Debug)]
struct Case {
    pace_id: &'static str,
    reads: Vec<PaceWindow>,
    mems: Vec<MemoryWindow>,
    prays: Vec<PrayerWindow>,
    known: u32,
}

fn random_case(r: &mut Seeded) -> Case {
    let (pace_id, days) = [("day", 1i64), ("week", 7), ("month", 30), ("year", 365)][r.int(4) as usize];
    let prev_days = if r.int(6) == 0 {
        0
    } else if pace_id == "day" {
        7
    } else {
        days
    };
    let day_prev = if pace_id == "day" { prev_days } else { 7 };
    let words = |r: &mut Seeded| if r.int(5) == 0 { 0 } else { u64::from(r.int(13000)) };
    let today_words = words(r);
    let mut reads = vec![read("day", 1, today_words, day_prev, words(r) * 7)];
    if pace_id != "day" {
        let now = today_words + words(r) * (days as u64 - 1);
        reads.push(read(pace_id, days, now, prev_days, words(r) * prev_days as u64));
    }
    let mut mems = Vec::new();
    let mut prays = Vec::new();
    if r.int(2) == 0 {
        let today = r.int(2);
        mems.push(mem("day", 1, today, 1, day_prev, r.int(8), r.int(2)));
        if pace_id != "day" {
            let kept = today + r.int(days as u32);
            mems.push(mem(pace_id, days, kept, days as u32, prev_days, r.int(prev_days as u32 + 1), r.int(8)));
        }
    }
    if r.int(2) == 0 {
        let today = r.int(2);
        prays.push(pray("day", 1, today, day_prev, r.int(8)));
        if pace_id != "day" {
            let prayed = today + r.int(days as u32);
            prays.push(pray(pace_id, days, prayed, prev_days, r.int(prev_days as u32 + 1)));
        }
    }
    let known = if r.int(3) == 0 { r.int(600) } else { 0 };
    Case { pace_id, reads, mems, prays, known }
}

fn stand(c: &Case) -> Standing {
    standing_of(c.pace_id, &c.reads, &c.mems, &c.prays, c.known)
}

fn after_reading(c: &Case, words: u64, today: bool) -> Case {
    let mut out = c.clone();
    for w in &mut out.reads {
        if today {
            w.words += words;
        } else if w.id == c.pace_id {
            w.words += words * w.days as u64;
        }
    }
    out
}

#[test]
fn reading_what_the_card_asks_for_moves_the_card_in_every_case() {
    let mut r = Seeded(20_261_212);
    let mut asked = 0;
    for _ in 0..6000 {
        let c = random_case(&mut r);
        let before = stand(&c);
        match before.next {
            Some(Next::Kept { days }) | Some(Next::Pray { days }) => assert!(days >= 1, "{c:?}"),
            _ => {}
        }
        let Some(Next::Read { words, today }) = before.next else { continue };
        asked += 1;
        assert!(words >= 1, "{c:?}");
        assert_eq!(today, c.pace_id == "day", "{c:?}");
        let after = stand(&after_reading(&c, words, today));
        let moved = rank(&after) > rank(&before) || !matches!(after.next, Some(Next::Read { .. }));
        assert!(moved, "{c:?} asked for {words}, then {:?}", after.next);
        if today && words > 1 {
            let short = stand(&after_reading(&c, words - 1, today));
            assert!(
                !(rank(&short) > rank(&before) && short.id != before.id),
                "{c:?} asked for {words}, one fewer was enough"
            );
        }
    }
    assert!(asked > 1500, "{asked}");
}

#[test]
fn a_line_always_carries_one_of_four_arrows() {
    let reads = [day(500, 7000), read("week", 7, 7000, 7, 7000), read("all", 40, 9000, 0, 0)];
    let prays = [pray("day", 1, 1, 7, 7), pray("week", 7, 7, 7, 7), pray("month", 30, 10, 30, 20)];
    let a = activity(&reads, &[], &prays, 0);
    let of = |id: &str| a.iter().find(|w| w.id == id).unwrap();
    assert_eq!(of("day").words.id, "open", "500 today against 1,000 a day is a day not over");
    assert_eq!((of("week").words.id, of("week").words.days), ("level", 7));
    assert_eq!(of("all").words.id, "none");
    assert_eq!((of("week").prayed.id, of("week").prayed.every_day), ("up", true));
    assert_eq!((of("day").prayed.id, of("day").prayed.every_day), ("up", true));
    assert_eq!(of("month").prayed.id, "down");
    assert_eq!(of("week").kept.id, "none", "no verses, no earlier period of them");
    assert_eq!(of("week").standing.pray_held_days, 7);
}
