use serde::Serialize;

use crate::memory::MemoryWindow;
use crate::prayer::PrayerWindow;
use crate::reading::PaceWindow;

pub const HOLD: f64 = 0.9;
pub const HALF: f64 = 0.5;
pub const BEAT: f64 = 1.1;
pub const YEAR_WORDS_A_DAY: f64 = 2162.0;
pub const MEM_TIERS: [u32; 4] = [50, 100, 250, 500];
const READ_PACES: [u32; 4] = [1, 2, 3, 5];
pub const PRAY_SPANS: [&str; 3] = ["week", "month", "year"];

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pair {
    now: f64,
    spared: f64,
    before: f64,
    days: i64,
}

type Row<'a> = (&'a str, i64, i64, f64, f64);

fn pair_of(rows: &[Row], pace_id: &str) -> Option<Pair> {
    let &(_, days, prev_days, total, before) = rows.iter().find(|r| r.0 == pace_id)?;
    if prev_days == 0 {
        return None;
    }
    let now = total / days.max(1) as f64;
    let spared = match rows.iter().find(|r| r.0 == "day") {
        Some(today) if days > 1 => now.max((total - today.3) / (days - 1) as f64),
        _ => now,
    };
    Some(Pair { now, spared, before: before / prev_days as f64, days: prev_days })
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Next {
    Read { words: u64, today: bool },
    Kept { days: u64 },
    Pray { days: u64 },
    KeptToday,
    PrayToday,
    Verses { n: u32 },
    Add,
    Besides { have: &'static str },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Standing {
    pub id: &'static str,
    pub days: i64,
    pub grew: &'static str,
    pub ahead: u32,
    pub next: Option<Next>,
    pub read: u32,
    pub mem: u32,
    pub pray: u32,
    pub per_year: u32,
    pub mem_high: bool,
    pub mem_tier: u32,
    pub pray_tier: u32,
    pub pray_held_days: i64,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Read,
    Mem,
    Pray,
}

impl Kind {
    fn token(self) -> &'static str {
        match self {
            Kind::Read => "read",
            Kind::Mem => "mem",
            Kind::Pray => "pray",
        }
    }
}

#[derive(Clone, Copy)]
struct Practice {
    kind: Kind,
    p: Pair,
    high: bool,
    earns: bool,
}

fn read_rows(reads: &[PaceWindow]) -> Vec<Row<'_>> {
    reads.iter().map(|w| (w.id, w.days, w.prev_days, w.words as f64, w.prev_words as f64)).collect()
}
fn chapter_rows(reads: &[PaceWindow]) -> Vec<Row<'_>> {
    reads.iter().map(|w| (w.id, w.days, w.prev_days, f64::from(w.chapters), f64::from(w.prev_chapters))).collect()
}
fn mem_rows(mems: &[MemoryWindow]) -> Vec<Row<'_>> {
    mems.iter().map(|w| (w.id, w.days, w.prev_days, f64::from(w.kept), f64::from(w.prev_kept))).collect()
}
fn pray_rows(prays: &[PrayerWindow]) -> Vec<Row<'_>> {
    prays.iter().map(|w| (w.id, w.days, w.prev_days, f64::from(w.prayed_days), f64::from(w.prev_prayed_days))).collect()
}

pub fn standing_of(
    pace_id: &str,
    reads: &[PaceWindow],
    mems: &[MemoryWindow],
    prays: &[PrayerWindow],
    known: u32,
) -> Standing {
    let today = pace_id == "day";
    let read = reads.iter().find(|w| w.id == pace_id);
    let mem = mems.iter().find(|w| w.id == pace_id);
    let pray = prays.iter().find(|w| w.id == pace_id);
    let rate = read.map_or(0.0, |r| r.words as f64 / r.days.max(1) as f64);

    let per_year = (rate / YEAR_WORDS_A_DAY).floor() as u32;
    let read_tier = if per_year >= 5 { 4 } else { per_year.min(3) };
    let mem_day = mems.iter().find(|w| w.id == "day");
    let mem_kept = mem.is_some_and(|m| {
        let (kept, of) = (f64::from(m.kept), f64::from(m.kept_of));
        m.kept_of > 0
            && (kept >= of * HOLD
                || (m.kept_of > 1 && mem_day.is_some_and(|d| kept - f64::from(d.kept) >= (of - 1.0) * HOLD)))
    });
    let mem_tier = if mem_kept { MEM_TIERS.iter().filter(|n| known >= **n).count() as u32 } else { 0 };
    let mem_high = mem_kept && (mem_tier > 0 || mem.is_some_and(|m| i64::from(m.added) * 7 >= m.days));
    let pray_high = pray.is_some_and(|p| f64::from(p.prayed_days) >= p.days as f64 * HOLD);
    let mut pray_tier = 0;
    let mut pray_held_days = 0;
    for id in PRAY_SPANS {
        match prays.iter().find(|w| w.id == id) {
            Some(w) if f64::from(w.prayed_days) >= w.days as f64 * HOLD => {
                pray_tier += 1;
                pray_held_days = w.days;
            }
            _ => break,
        }
    }

    let next_read = |words: f64| Some(Next::Read { words: words.ceil().max(1.0) as u64, today });
    let read_up_to = |to: f64| next_read(to - rate);
    let next_days = |kind: Kind, have: f64, days: f64, share: f64| {
        let more = (days * share - have).ceil().max(1.0) as u64;
        Some(match (kind, today) {
            (Kind::Mem, true) => Next::KeptToday,
            (_, true) => Next::PrayToday,
            (Kind::Mem, false) => Next::Kept { days: more },
            (_, false) => Next::Pray { days: more },
        })
    };
    let mem_have = mem.map_or((0.0, 1.0), |m| (f64::from(m.kept), f64::from(m.kept_of)));
    let pray_have = pray.map_or((0.0, 1.0), |p| (f64::from(p.prayed_days), p.days as f64));
    let next_shine = || {
        if let Some(pace) = READ_PACES.iter().find(|x| **x > per_year) {
            return read_up_to(f64::from(*pace) * YEAR_WORDS_A_DAY);
        }
        if mem.is_some() && !mem_kept {
            return next_days(Kind::Mem, mem_have.0, mem_have.1, HOLD);
        }
        MEM_TIERS.iter().find(|x| **x > known).map(|tier| Next::Verses { n: tier - known })
    };
    let next_share = |e: &Practice, share: f64| match e.kind {
        Kind::Read => {
            let to_share = e.p.before * share - e.p.spared;
            next_read(if e.high { to_share } else { to_share.min(YEAR_WORDS_A_DAY - rate) })
        }
        Kind::Mem => next_days(Kind::Mem, mem_have.0, mem_have.1, e.p.before * share),
        Kind::Pray => next_days(Kind::Pray, pray_have.0, pray_have.1, e.p.before * share),
    };
    let next_ahead = |e: &Practice| {
        if e.high {
            return next_share(e, HOLD);
        }
        match e.kind {
            Kind::Read => next_read((YEAR_WORDS_A_DAY - rate).min((e.p.before * BEAT - rate).floor() + 1.0)),
            Kind::Mem if mem.is_some() && !mem_kept => next_days(Kind::Mem, mem_have.0, mem_have.1, HOLD),
            Kind::Mem => Some(Next::Add),
            Kind::Pray => next_days(Kind::Pray, pray_have.0, pray_have.1, HOLD),
        }
    };

    let make = |id: &'static str, days: i64, grew: &'static str, ahead: u32, next: Option<Next>, lit: bool| Standing {
        id,
        days,
        grew,
        ahead,
        next,
        read: if lit { read_tier } else { 0 },
        mem: if lit { mem_tier } else { 0 },
        pray: if lit { pray_tier } else { 0 },
        per_year,
        mem_high,
        mem_tier,
        pray_tier,
        pray_held_days,
    };
    let known_practices: Vec<Practice> = [
        (Kind::Read, pair_of(&read_rows(reads), pace_id), per_year >= 1, true),
        (Kind::Mem, pair_of(&mem_rows(mems), pace_id), mem_high, true),
        (Kind::Pray, pair_of(&pray_rows(prays), pace_id), pray_high, false),
    ]
    .into_iter()
    .filter_map(|(kind, p, high, earns)| p.map(|p| Practice { kind, p, high, earns }))
    .collect();

    if known_practices.is_empty() {
        if per_year >= 1 || mem_high {
            return make("steady", 0, "none", 0, next_shine(), true);
        }
        return make("none", 0, "none", 0, read_up_to(YEAR_WORDS_A_DAY), false);
    }
    let days = known_practices[0].p.days;
    let all: Vec<Practice> = known_practices.into_iter().filter(|e| e.p.now > 0.0 || e.p.before > 0.0).collect();
    if all.iter().all(|e| e.p.now == 0.0) {
        return make("empty", days, "none", 0, None, false);
    }
    let ratio = |e: &Practice| e.p.spared / e.p.before;
    let weak = all.iter().filter(|e| !e.high).min_by(|a, b| ratio(a).total_cmp(&ratio(b)));
    if let Some(w) = weak {
        if w.p.spared < w.p.before * HALF {
            return make("low", days, "none", 0, next_share(w, HALF), false);
        }
        if w.p.spared < w.p.before * HOLD {
            return make("most", days, "none", 0, next_share(w, HOLD), false);
        }
    }
    let grew = |e: &Practice| e.p.now > e.p.before * BEAT;
    let is_ahead = |e: &Practice| grew(e) || (e.high && e.earns && e.p.spared >= e.p.before * HOLD);
    let ahead = all.iter().filter(|e| is_ahead(e)).count() as u32;
    let best = all.len() > 1 && ahead > 0 && all.iter().all(|e| e.high || is_ahead(e));
    let id = if best {
        "best"
    } else if ahead > 0 {
        "ahead"
    } else {
        "steady"
    };
    let next = match id {
        "best" => next_shine(),
        "ahead" => {
            let short = all.iter().find(|e| !e.high && !is_ahead(e));
            if all.len() < 2 {
                Some(Next::Besides { have: all[0].kind.token() })
            } else if let Some(s) = short {
                next_ahead(s)
            } else {
                next_shine()
            }
        }
        _ => match all.iter().find(|e| e.earns) {
            Some(e) => next_ahead(e),
            None => Some(Next::Besides { have: "pray" }),
        },
    };
    let grew_word = if all.len() > 1 && all.iter().all(grew) {
        "all"
    } else if all.iter().any(grew) {
        "some"
    } else {
        "none"
    };
    make(id, days, grew_word, ahead, next, true)
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Trend {
    pub id: &'static str,
    pub every_day: bool,
    pub days: i64,
}

fn trend_of(p: Option<Pair>, today: bool, by_day: bool) -> Trend {
    let Some(p) = p else { return Trend { id: "none", every_day: false, days: 0 } };
    let (id, every_day) = if p.now > p.before {
        ("up", false)
    } else if p.now == p.before {
        if by_day && p.now >= 1.0 {
            ("up", true)
        } else {
            ("level", false)
        }
    } else if today {
        ("open", false)
    } else {
        ("down", false)
    };
    Trend { id, every_day, days: p.days }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub id: &'static str,
    pub standing: Standing,
    pub words: Trend,
    pub chapters: Trend,
    pub kept: Trend,
    pub prayed: Trend,
}

pub const WINDOWS: [&str; 5] = ["day", "week", "month", "year", "all"];

pub fn activity(reads: &[PaceWindow], mems: &[MemoryWindow], prays: &[PrayerWindow], known: u32) -> Vec<Activity> {
    WINDOWS
        .into_iter()
        .map(|id| {
            let today = id == "day";
            Activity {
                id,
                standing: standing_of(id, reads, mems, prays, known),
                words: trend_of(pair_of(&read_rows(reads), id), today, false),
                chapters: trend_of(pair_of(&chapter_rows(reads), id), today, false),
                kept: trend_of(pair_of(&mem_rows(mems), id), today, true),
                prayed: trend_of(pair_of(&pray_rows(prays), id), today, true),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
