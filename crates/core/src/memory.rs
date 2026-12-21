pub mod passage;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::civil::{add_days, date_to_days, days_to_date};
use crate::reference::VRef;
use crate::Error;

const FORMAT: &str = "overlay-memory-v1";

const EASE_START: f32 = 2.5;
const EASE_FLOOR: f32 = 1.3;
const HARD_FACTOR: f32 = 1.2;
const EASY_BONUS: f32 = 1.3;
const MATURE_DAYS: u32 = 21;
pub const MAX_BLANK_LEVEL: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Grade {
    Again,
    Hard,
    Good,
    Easy,
}

impl Grade {
    pub fn parse(s: &str) -> Option<Grade> {
        match s {
            "again" => Some(Grade::Again),
            "hard" => Some(Grade::Hard),
            "good" => Some(Grade::Good),
            "easy" => Some(Grade::Easy),
            _ => None,
        }
    }

    fn quality(self) -> u8 {
        match self {
            Grade::Again => 1,
            Grade::Hard => 3,
            Grade::Good => 4,
            Grade::Easy => 5,
        }
    }
    pub(crate) fn passed(self) -> bool {
        self.quality() >= 3
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Review {
    pub at: String,
    pub grade: Grade,
    #[serde(rename = "intervalDays")]
    pub interval_days: u32,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub verse: VRef,
    pub through: Option<VRef>,
    pub per_verse: bool,
    pub tok_version: String,
    pub created: String,
    pub ease: f32,
    pub interval_days: u32,
    pub reps: u32,
    pub lapses: u32,
    pub due: String,
    pub reviews: Vec<Review>,
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
struct CardRepr {
    format: String,
    #[serde(rename = "ref")]
    ref_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    through: Option<String>,
    #[serde(rename = "perVerse", default, skip_serializing_if = "std::ops::Not::not")]
    per_verse: bool,
    tokenization: String,
    created: String,
    ease: f32,
    #[serde(rename = "intervalDays")]
    interval_days: u32,
    reps: u32,
    lapses: u32,
    due: String,
    #[serde(default)]
    reviews: Vec<Review>,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

impl Card {
    pub fn new(vref: VRef, tok_version: &str, created: &str) -> Card {
        Card {
            verse: vref,
            through: None,
            per_verse: false,
            tok_version: tok_version.to_string(),
            created: created.to_string(),
            ease: EASE_START,
            interval_days: 0,
            reps: 0,
            lapses: 0,
            due: days_to_date(date_to_days(created).unwrap_or(0)),
            reviews: Vec::new(),
            extra: crate::i18n::stamped_extra(),
        }
    }

    pub fn new_passage(start: VRef, through: &VRef, tok_version: &str, created: &str) -> Card {
        let spans = Card::spans(&start, through);
        Card { through: spans.then(|| through.clone()), per_verse: spans, ..Card::new(start, tok_version, created) }
    }

    pub fn spans(start: &VRef, through: &VRef) -> bool {
        through.book == start.book && through.chapter == start.chapter && through.verse > start.verse
    }

    pub fn verses(&self) -> Vec<VRef> {
        match &self.through {
            Some(end) => (self.verse.verse..=end.verse)
                .map(|v| VRef::new(self.verse.book.clone(), self.verse.chapter, v))
                .collect(),
            None => vec![self.verse.clone()],
        }
    }

    pub fn label(&self) -> String {
        match &self.through {
            Some(end) => format!("{}\u{2013}{}", self.verse.ref_key(), end.verse),
            None => self.verse.ref_key(),
        }
    }

    fn to_repr(&self) -> CardRepr {
        CardRepr {
            format: FORMAT.to_string(),
            ref_key: self.verse.ref_key(),
            through: self.through.as_ref().map(VRef::ref_key),
            per_verse: self.per_verse && self.through.is_some(),
            tokenization: self.tok_version.clone(),
            created: self.created.clone(),
            ease: self.ease,
            interval_days: self.interval_days,
            reps: self.reps,
            lapses: self.lapses,
            due: self.due.clone(),
            reviews: self.reviews.clone(),
            extra: self.extra.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Mastery {
    New,
    Learning,
    Young,
    Mature,
}

impl Mastery {
    pub fn rank(self) -> u8 {
        match self {
            Mastery::New => 0,
            Mastery::Learning => 1,
            Mastery::Young => 2,
            Mastery::Mature => 3,
        }
    }
}

pub fn review(card: &mut Card, grade: Grade, now: &str) {
    let q = grade.quality() as f32;
    card.ease = (card.ease + (0.1 - (5.0 - q) * (0.08 + (5.0 - q) * 0.02))).max(EASE_FLOOR);

    if grade.passed() {
        card.reps += 1;
        let pick = |hard: u32, good: u32, easy: u32| match grade {
            Grade::Easy => easy,
            Grade::Good => good,
            _ => hard,
        };
        let base = card.interval_days;
        let apart = |hard: u32, good: u32, easy: u32| {
            let hard = hard.max(base + 1);
            let good = good.max(hard + 1);
            pick(hard, good, easy.max(good + 1))
        };
        let grown = |factor: f32| (base.max(1) as f32 * factor).round() as u32;
        card.interval_days = match card.reps {
            1 => pick(1, 2, 4),
            2 => apart(3, 6, 10),
            _ => apart(grown(HARD_FACTOR), grown(card.ease), grown(card.ease * EASY_BONUS)),
        };
    } else {
        card.lapses += 1;
        card.reps = 0;
        card.interval_days = 1;
    }

    card.due = add_days(now, card.interval_days as i64);
    card.reviews.push(Review { at: now.to_string(), grade, interval_days: card.interval_days, extra: Map::new() });
}

pub fn next_intervals(card: &Card, now: &str) -> [u32; 4] {
    [Grade::Again, Grade::Hard, Grade::Good, Grade::Easy].map(|g| {
        let mut probe = card.clone();
        review(&mut probe, g, now);
        probe.interval_days
    })
}

pub fn is_due(card: &Card, now: &str) -> bool {
    match (date_to_days(&card.due), date_to_days(now)) {
        (Some(due), Some(today)) => due <= today,
        _ => true,
    }
}

pub fn known(cards: &HashMap<VRef, Card>) -> u32 {
    cards.values().filter(|c| matches!(mastery(c), Mastery::Young | Mastery::Mature)).count() as u32
}

pub fn mastery(card: &Card) -> Mastery {
    if card.reviews.is_empty() && card.reps == 0 {
        Mastery::New
    } else if card.reps == 0 || card.interval_days < 1 {
        Mastery::Learning
    } else if card.interval_days < MATURE_DAYS {
        Mastery::Young
    } else {
        Mastery::Mature
    }
}

fn memory_dir(home: impl AsRef<Path>) -> PathBuf {
    home.as_ref().join("memory")
}

pub fn card_file(home: impl AsRef<Path>, vref: &VRef) -> PathBuf {
    memory_dir(home).join(format!("{}.json", crate::store::slug(&vref.ref_key(), "card")))
}

pub fn load_cards(home: impl AsRef<Path>) -> (HashMap<VRef, Card>, Vec<String>) {
    let dir = memory_dir(&home);
    let mut cards = HashMap::new();
    let mut errors = Vec::new();
    let entries = match std::fs::read_dir(&dir) {
        Ok(e) => e,
        Err(_) => return (cards, errors),
    };
    for path in entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")) {
        match std::fs::read(&path) {
            Err(e) => errors.push(format!("{}: {e}", path.display())),
            Ok(bytes) => match parse_card(&path, &bytes) {
                Ok(card) => {
                    cards.insert(card.verse.clone(), card);
                }
                Err(msg) => errors.push(msg),
            },
        }
    }
    (cards, errors)
}

fn parse_card(path: &Path, bytes: &[u8]) -> Result<Card, String> {
    let r: CardRepr = serde_json::from_slice(bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    if r.format != FORMAT {
        return Err(format!("{}: unknown memory format {}", path.display(), r.format));
    }
    let Some(vref) = VRef::parse_ref_key(&r.ref_key) else {
        return Err(format!("{}: bad ref {}", path.display(), r.ref_key));
    };
    let through = r.through.as_deref().and_then(VRef::parse_ref_key).filter(|t| Card::spans(&vref, t));
    Ok(Card {
        verse: vref,
        per_verse: r.per_verse && through.is_some(),
        through,
        tok_version: r.tokenization,
        created: r.created,
        ease: r.ease,
        interval_days: r.interval_days,
        reps: r.reps,
        lapses: r.lapses,
        due: r.due,
        reviews: r.reviews,
        extra: r.extra,
    })
}

pub fn to_json(card: &Card) -> Result<String, Error> {
    serde_json::to_string_pretty(&card.to_repr()).map(|s| s + "\n").map_err(|e| Error::Parse(e.to_string()))
}

pub fn write_card(home: impl AsRef<Path>, card: &Card) -> Result<(), Error> {
    let path = card_file(&home, &card.verse);
    if let Ok(bytes) = std::fs::read(&path) {
        let empty = bytes.iter().all(|b| b.is_ascii_whitespace());
        if !empty && parse_card(&path, &bytes).is_err() {
            return Err(Error::Corpus(format!(
                "{} exists but could not be read — refusing to overwrite",
                path.display()
            )));
        }
    }
    crate::store::write_atomic(path, &to_json(card)?)
}

pub fn grade_verse(
    home: impl AsRef<Path>,
    loaded: &HashMap<VRef, Card>,
    vref: &VRef,
    tok_version: &str,
    grade: Grade,
    now: &str,
) -> Result<Card, Error> {
    passage::grade(home, loaded, vref, tok_version, grade, now)
}

pub fn remove_card(home: impl AsRef<Path>, vref: &VRef) -> Result<(), Error> {
    let path = card_file(&home, vref);
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(Error::Corpus(format!("{}: {e}", path.display()))),
    }
}

pub fn due_queue(cards: &HashMap<VRef, Card>, now: &str) -> Vec<VRef> {
    passage::Deck::new(cards).queue(now)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TodayQueue {
    pub refs: Vec<VRef>,
    pub due_total: usize,
    pub reviewed_today: usize,
    pub cap: u32,
}

pub fn today_queue(cards: &HashMap<VRef, Card>, now: &str, cap: u32) -> TodayQueue {
    passage::Deck::new(cards).today(now, cap)
}

pub fn first_letters(text: &str) -> String {
    text.split_whitespace().map(first_letter_hint).collect::<Vec<_>>().join(" ")
}

fn first_letter_hint(word: &str) -> String {
    let chars: Vec<char> = word.chars().collect();
    let lead: String = chars.iter().take_while(|c| !c.is_alphanumeric()).collect();
    let first = chars.iter().find(|c| c.is_alphanumeric()).copied();
    let trail: String =
        chars.iter().rev().take_while(|c| !c.is_alphanumeric()).collect::<Vec<_>>().into_iter().rev().collect();
    match first {
        Some(c) => format!("{lead}{c}{trail}"),
        None => word.to_string(),
    }
}

pub fn blank_out(text: &str, level: u8) -> String {
    let f = (level.min(MAX_BLANK_LEVEL) as f64) / (MAX_BLANK_LEVEL as f64);
    text.split_whitespace()
        .enumerate()
        .map(|(i, w)| if hide_fraction(i) < f { mask_word(w) } else { w.to_string() })
        .collect::<Vec<_>>()
        .join(" ")
}

fn hide_fraction(i: usize) -> f64 {
    let h = (i as u64).wrapping_mul(2_654_435_761) ^ 0x9e37_79b9;
    ((h >> 11) & 0xffff) as f64 / 65535.0
}

fn mask_word(w: &str) -> String {
    w.chars()
        .filter(|&c| !crate::search::is_combining_mark(c))
        .map(|c| if c.is_alphanumeric() { '_' } else { c })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RecallScore {
    pub accuracy: f32,
    pub words: Vec<WordHit>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WordHit {
    pub word: String,
    pub ok: bool,
}

pub fn score_recall(typed: &str, actual: &str) -> RecallScore {
    let expected: Vec<&str> = actual.split_whitespace().collect();
    let exp_norm: Vec<String> = expected.iter().map(|w| normalize(w)).collect();
    let got_norm: Vec<String> = typed.split_whitespace().map(normalize).collect();
    let hits = lcs_hits(&exp_norm, &got_norm);
    let correct = hits.iter().filter(|&&h| h).count();
    let accuracy = if exp_norm.is_empty() { 0.0 } else { correct as f32 / exp_norm.len() as f32 };
    let words = expected.iter().zip(hits.iter()).map(|(w, &ok)| WordHit { word: (*w).to_string(), ok }).collect();
    RecallScore { accuracy, words }
}

fn normalize(w: &str) -> String {
    w.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

fn lcs_hits(expected: &[String], got: &[String]) -> Vec<bool> {
    let (n, m) = (expected.len(), got.len());
    let mut dp = vec![vec![0u16; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] = if expected[i] == got[j] { dp[i + 1][j + 1] + 1 } else { dp[i + 1][j].max(dp[i][j + 1]) };
        }
    }
    let mut hits = vec![false; n];
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if expected[i] == got[j] {
            hits[i] = true;
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    hits
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct VerseCoverage {
    #[serde(rename = "ref")]
    pub ref_key: String,
    pub mastery: Mastery,
    pub reps: u32,
    pub lapses: u32,
    #[serde(default, rename = "lastAt", skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_at: Option<String>,
    pub due: bool,
}

pub fn coverage(cards: &HashMap<VRef, Card>, now: &str) -> Vec<VerseCoverage> {
    passage::Deck::new(cards).coverage(now)
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CardSummary {
    #[serde(rename = "ref")]
    pub ref_key: String,
    pub label: String,
    pub verses: u32,
    pub learned: u32,
    pub mastery: Mastery,
    pub reps: u32,
    pub lapses: u32,
    pub due: bool,
    pub interval: u32,
}

impl CardSummary {
    fn known_key(&self) -> (u8, u32, u32) {
        (self.mastery.rank(), self.interval, self.reps)
    }
}

pub fn card_list(cards: &HashMap<VRef, Card>, now: &str) -> Vec<CardSummary> {
    let mut rows = passage::Deck::new(cards).list(now);
    rows.sort_by_key(CardSummary::known_key);
    rows
}

pub const LOG_DAYS: i64 = 14;
pub const LOG_NONE: u8 = 0;
pub const LOG_PASSED: u8 = 1;
pub const LOG_FORGOT: u8 = 2;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LogRow {
    #[serde(rename = "ref")]
    pub ref_key: String,
    pub label: String,
    pub days: Vec<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last: Option<String>,
}

pub fn review_log(cards: &HashMap<VRef, Card>, now: &str) -> Vec<LogRow> {
    passage::Deck::new(cards).log(now)
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DayActivity {
    pub day: String,
    pub reviews: u32,
}

pub fn activity_by_day(cards: &HashMap<VRef, Card>) -> Vec<DayActivity> {
    let mut by_day: HashMap<String, u32> = HashMap::new();
    for c in cards.values() {
        for r in &c.reviews {
            if date_to_days(&r.at).is_some() {
                *by_day.entry(crate::civil::day_of(&r.at)).or_insert(0) += 1;
            }
        }
    }
    let mut out: Vec<DayActivity> = by_day.into_iter().map(|(day, reviews)| DayActivity { day, reviews }).collect();
    out.sort_by(|a, b| a.day.cmp(&b.day));
    out
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct MemoryWindow {
    pub id: &'static str,
    pub days: i64,
    pub reviews: u32,
    pub added: u32,
    pub prev_days: i64,
    pub prev_reviews: u32,
    pub prev_added: u32,
    pub kept: u32,
    pub kept_of: u32,
    pub prev_kept: u32,
}

pub const DAY_MISSED: u8 = 0;
pub const DAY_REVIEWED: u8 = 1;
pub const DAY_FREE: u8 = 2;

pub struct Upkeep {
    start: i64,
    days: Vec<u8>,
}

impl Upkeep {
    pub fn new(cards: &HashMap<VRef, Card>, today: i64) -> Upkeep {
        let mut reviewed = std::collections::BTreeSet::new();
        let mut delta: std::collections::BTreeMap<i64, i32> = std::collections::BTreeMap::new();
        let mut owe = |from: i64, until: i64| {
            if from < until {
                *delta.entry(from).or_insert(0) += 1;
                *delta.entry(until).or_insert(0) -= 1;
            }
        };
        for c in cards.values() {
            let mut due = date_to_days(&c.created);
            for r in &c.reviews {
                let Some(at) = date_to_days(&r.at) else { continue };
                reviewed.insert(at);
                if let Some(due) = due {
                    owe(due, at);
                }
                due = Some(at + i64::from(r.interval_days));
            }
            if let Some(due) = date_to_days(&c.due).or(due) {
                owe(due, today + 1);
            }
        }
        let start = delta.keys().chain(reviewed.iter()).copied().min().unwrap_or(today).min(today);
        let mut owed = 0;
        let days = (start..=today)
            .map(|d| {
                owed += delta.get(&d).copied().unwrap_or(0);
                match (reviewed.contains(&d), owed > 0) {
                    (true, _) => DAY_REVIEWED,
                    (false, true) => DAY_MISSED,
                    (false, false) => DAY_FREE,
                }
            })
            .collect();
        Upkeep { start, days }
    }

    pub fn at(&self, day: i64) -> u8 {
        usize::try_from(day - self.start).ok().and_then(|i| self.days.get(i)).copied().unwrap_or(DAY_FREE)
    }

    pub fn kept(&self, from: i64, to: i64) -> u32 {
        (from..=to).filter(|d| self.at(*d) != DAY_MISSED).count() as u32
    }
}

pub fn recent(cards: &HashMap<VRef, Card>, now: &str) -> Option<Vec<u8>> {
    let today = date_to_days(now)?;
    if cards.is_empty() {
        return None;
    }
    let upkeep = Upkeep::new(cards, today);
    Some(crate::reading::recent(today, |d| upkeep.at(d)))
}

pub fn pace(cards: &HashMap<VRef, Card>, now: &str, since: Option<&str>) -> Option<Vec<MemoryWindow>> {
    let today = date_to_days(now)?;
    let began = cards.values().filter_map(|c| date_to_days(&c.created)).min()?;
    let first = crate::reading::all_time_from(began, since);
    let deck = passage::Deck::new(cards);
    let upkeep = Upkeep::new(cards, today);
    let window = |id: &'static str, days: i64| {
        let from = today - days + 1;
        let prev = crate::reading::baseline(id, days, today, began);
        let within = |stamp: &str| date_to_days(stamp).is_some_and(|d| d >= from);
        let before = |stamp: &str| prev.is_some_and(|(a, b)| date_to_days(stamp).is_some_and(|d| (a..=b).contains(&d)));
        let (mut reviews, mut added) = (0u32, 0u32);
        let (mut prev_reviews, mut prev_added) = (0u32, 0u32);
        for c in cards.values() {
            reviews += c.reviews.iter().filter(|r| within(&r.at)).count() as u32;
            prev_reviews += c.reviews.iter().filter(|r| before(&r.at)).count() as u32;
            if within(&c.created) {
                added += deck.added_by(c);
            } else if before(&c.created) {
                prev_added += deck.added_by(c);
            }
        }
        MemoryWindow {
            id,
            days,
            reviews,
            added,
            prev_days: prev.map_or(0, |(a, b)| b - a + 1),
            prev_reviews,
            prev_added,
            kept: upkeep.kept(from.max(began), today),
            kept_of: (today - from.max(began) + 1).max(0) as u32,
            prev_kept: prev.map_or(0, |(a, b)| upkeep.kept(a, b)),
        }
    };
    Some(vec![
        window("day", 1),
        window("week", 7),
        window("month", 30),
        window("year", crate::reading::YEAR_DAYS),
        window("all", (today - first).max(0) + 1),
    ])
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SectionCoverage {
    pub label: String,
    pub cards: u32,
    pub mature: u32,
    pub reviews: u32,
}

pub fn coverage_by_section(cards: &HashMap<VRef, Card>) -> Vec<SectionCoverage> {
    use crate::reference::CANON_SEGMENTS;
    let mut acc: Vec<SectionCoverage> = CANON_SEGMENTS
        .iter()
        .map(|(label, _, _)| SectionCoverage {
            label: crate::reference::segment_label(label, crate::i18n::active()),
            cards: 0,
            mature: 0,
            reviews: 0,
        })
        .collect();
    let section = |v: &VRef| {
        let bi = crate::canon::book_order(&v.book)?;
        CANON_SEGMENTS.iter().position(|(_, lo, hi)| bi >= *lo && bi <= *hi)
    };
    let deck = passage::Deck::new(cards);
    for (verse, card) in deck.verses() {
        if let Some(si) = section(&verse) {
            acc[si].cards += 1;
            if card.is_some_and(|c| mastery(c) == Mastery::Mature) {
                acc[si].mature += 1;
            }
        }
    }
    for c in cards.values() {
        if let Some(si) = section(&c.verse) {
            acc[si].reviews += c.reviews.len() as u32;
        }
    }
    acc
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: &str = "2026-01-01T00:00:00Z";

    #[test]
    fn today_queue_caps_the_day_and_counts_what_was_reviewed() {
        let now = "2026-01-10T12:00:00Z";
        let mut cards = HashMap::new();
        let mut late = Card::new(VRef::new("Rom", 8, 28), "kjv1769-tok2", T0);
        late.due = "2026-01-08".to_string();
        cards.insert(late.verse.clone(), late);
        for v in [VRef::new("Gen", 1, 1), VRef::new("John", 3, 16)] {
            cards.insert(v.clone(), Card::new(v, "kjv1769-tok2", now));
        }
        let mut later = Card::new(VRef::new("Ps", 23, 1), "kjv1769-tok2", T0);
        review(&mut later, Grade::Good, T0);
        later.due = "2026-01-17".to_string();
        cards.insert(later.verse.clone(), later);

        let q = today_queue(&cards, now, 2);
        assert_eq!(q.due_total, 3);
        assert_eq!(q.reviewed_today, 0);
        assert_eq!(q.refs, [VRef::new("Rom", 8, 28), VRef::new("Gen", 1, 1)]);

        assert_eq!(today_queue(&cards, now, 0).refs.len(), 3);

        let rom = VRef::new("Rom", 8, 28);
        review(cards.get_mut(&rom).unwrap(), Grade::Again, now);
        let q = today_queue(&cards, now, 2);
        assert_eq!((q.due_total, q.reviewed_today), (2, 1));
        assert_eq!(q.refs, [VRef::new("Gen", 1, 1)]);

        review(cards.get_mut(&VRef::new("Gen", 1, 1)).unwrap(), Grade::Good, now);
        let q = today_queue(&cards, now, 2);
        assert_eq!((q.due_total, q.reviewed_today), (1, 2));
        assert!(q.refs.is_empty());
        assert_eq!(today_queue(&cards, "2026-01-11T12:00:00Z", 2).reviewed_today, 0);
    }

    #[test]
    fn sm2_interval_progression_on_good() {
        let mut c = Card::new(VRef::new("John", 3, 16), "kjv1769-tok2", T0);
        review(&mut c, Grade::Good, T0);
        assert_eq!((c.reps, c.interval_days), (1, 2));
        review(&mut c, Grade::Good, "2026-01-02T00:00:00Z");
        assert_eq!((c.reps, c.interval_days), (2, 6));
        review(&mut c, Grade::Good, "2026-01-08T00:00:00Z");
        assert!(c.interval_days >= 14, "interval was {}", c.interval_days);
        assert_eq!(c.reviews.len(), 3);
        assert_eq!(c.due, add_days("2026-01-08T00:00:00Z", c.interval_days as i64));
    }

    #[test]
    fn again_lapses_and_resets() {
        let mut c = Card::new(VRef::new("John", 3, 16), "kjv1769-tok2", T0);
        review(&mut c, Grade::Good, T0);
        review(&mut c, Grade::Good, "2026-01-02T00:00:00Z");
        let ease_before = c.ease;
        review(&mut c, Grade::Again, "2026-01-08T00:00:00Z");
        assert_eq!((c.reps, c.interval_days, c.lapses), (0, 1, 1));
        assert!(c.ease < ease_before && c.ease >= EASE_FLOOR);
        assert_eq!(mastery(&c), Mastery::Learning);
    }

    #[test]
    fn mastery_buckets_and_due() {
        let mut c = Card::new(VRef::new("Ps", 23, 1), "kjv1769-tok2", T0);
        assert_eq!(mastery(&c), Mastery::New);
        assert!(is_due(&c, T0));
        let mut day = 0i64;
        for _ in 0..6 {
            let now = add_days(T0, day) + "T00:00:00Z";
            review(&mut c, Grade::Good, &now);
            day += c.interval_days as i64;
        }
        assert!(c.interval_days >= MATURE_DAYS, "interval {}", c.interval_days);
        assert_eq!(mastery(&c), Mastery::Mature);
        let fresh = Card::new(VRef::new("Ps", 23, 2), "kjv1769-tok2", T0);
        let cards: HashMap<VRef, Card> =
            [(VRef::new("Ps", 23, 1), c.clone()), (VRef::new("Ps", 23, 2), fresh)].into_iter().collect();
        assert_eq!(known(&cards), 1);
        assert!(is_due(&c, &(add_days(T0, day) + "T00:00:00Z")));
        assert!(!is_due(&c, &(add_days(T0, day - 1) + "T00:00:00Z")));
    }

    #[test]
    fn first_letters_prompt() {
        assert_eq!(first_letters("For God so loved the world,"), "F G s l t w,");
        assert_eq!(first_letters("(the LORD)"), "(t L)");
    }

    #[test]
    fn a_blanked_word_keeps_no_mark_of_the_word_it_hid() {
        for word in ["परमेश्वर", "ਪਰਮੇਸ਼ੁਰ", "ٱلْبَدْءِ", "अर्थात्"]
        {
            let masked = blank_out(word, MAX_BLANK_LEVEL);
            assert!(
                masked.chars().all(|c| c == '_' || c.is_ascii_punctuation()),
                "{word} masked to {masked:?}, which still carries the word's marks"
            );
        }
        assert_eq!(blank_out("(the LORD)", MAX_BLANK_LEVEL), "(___ ____)");
    }

    #[test]
    fn blank_out_progressive() {
        let v = "For God so loved the world";
        assert_eq!(blank_out(v, 0), v);
        assert_eq!(blank_out(v, MAX_BLANK_LEVEL).replace(['_', ' '], ""), "");
        let mid = blank_out(v, 2);
        assert!(mid.contains('_') && mid.split_whitespace().any(|w| !w.contains('_')));
    }

    #[test]
    fn recall_scoring_is_alignment_tolerant() {
        let actual = "For God so loved the world";
        assert_eq!(score_recall("for god so loved the world", actual).accuracy, 1.0);
        let s = score_recall("For God loved the world", actual);
        assert_eq!(s.words.iter().filter(|w| w.ok).count(), 5);
        assert!(!s.words[2].ok && s.words[2].word == "so");
        assert!((s.accuracy - 5.0 / 6.0).abs() < 1e-6);
    }

    #[test]
    fn store_roundtrip_and_queue() {
        let home = std::env::temp_dir().join(format!("plumbline-mem-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let (loaded, _) = load_cards(&home);
        assert!(loaded.is_empty());

        let jn = VRef::new("John", 3, 16);
        grade_verse(&home, &loaded, &jn, "kjv1769-tok2", Grade::Good, T0).unwrap();
        let (loaded, errs) = load_cards(&home);
        assert!(errs.is_empty());
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[&jn].reps, 1);

        let ps = VRef::new("Ps", 119, 11);
        grade_verse(&home, &loaded, &ps, "kjv1769-tok2", Grade::Easy, T0).unwrap();
        let (loaded, _) = load_cards(&home);
        assert!(due_queue(&loaded, "2026-01-02T00:00:00Z").is_empty(), "Good waits two days");
        let q = due_queue(&loaded, "2026-01-03T00:00:00Z");
        assert_eq!(q, [jn]);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn coverage_and_activity() {
        let mut cards = HashMap::new();
        let mut c = Card::new(VRef::new("John", 3, 16), "kjv1769-tok2", T0);
        review(&mut c, Grade::Good, T0);
        review(&mut c, Grade::Good, "2026-01-03T00:00:00Z");
        cards.insert(c.verse.clone(), c);

        let cov = coverage(&cards, "2026-01-10T00:00:00Z");
        assert_eq!(cov.len(), 1);
        assert_eq!(cov[0].ref_key, "John 3:16");
        assert_eq!(cov[0].reps, 2);

        let act = activity_by_day(&cards);
        assert_eq!(
            act,
            vec![
                DayActivity { day: "2026-01-01".into(), reviews: 1 },
                DayActivity { day: "2026-01-03".into(), reviews: 1 },
            ]
        );

        let sec = coverage_by_section(&cards);
        let gospels = sec.iter().find(|s| s.label == "Gospels").unwrap();
        assert_eq!((gospels.cards, gospels.reviews), (1, 2));
    }

    #[test]
    fn passage_card_spans_verses_and_normalizes_its_end() {
        let ps1 = VRef::new("Ps", 23, 1);
        let card = Card::new_passage(ps1.clone(), &VRef::new("Ps", 23, 6), "kjv1769-tok2", T0);
        assert_eq!(card.label(), "Ps 23:1\u{2013}6");
        assert_eq!(card.verses().len(), 6);
        assert_eq!(card.verses().first().unwrap().ref_key(), "Ps 23:1");
        assert_eq!(card.verses().last().unwrap().ref_key(), "Ps 23:6");

        let one = Card::new(ps1.clone(), "kjv1769-tok2", T0);
        assert_eq!(one.label(), "Ps 23:1");
        assert_eq!(one.verses(), vec![ps1.clone()]);

        for bad in [VRef::new("Ps", 23, 1), VRef::new("Ps", 24, 2), VRef::new("Prov", 23, 6)] {
            let c = Card::new_passage(ps1.clone(), &bad, "kjv1769-tok2", T0);
            assert_eq!(c.through, None, "{} should not span", bad.ref_key());
            assert_eq!(c.verses(), vec![ps1.clone()]);
        }
    }

    #[test]
    fn passage_card_round_trips_and_shades_every_verse_it_covers() {
        let home = std::env::temp_dir().join(format!("plumbline-passage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let start = VRef::new("Ps", 23, 1);
        let card = Card::new_passage(start.clone(), &VRef::new("Ps", 23, 4), "kjv1769-tok2", T0);
        write_card(&home, &card).unwrap();

        let (loaded, errs) = load_cards(&home);
        assert!(errs.is_empty());
        assert_eq!(loaded.len(), 1, "one card, filed under its first verse");
        assert_eq!(loaded[&start].through, Some(VRef::new("Ps", 23, 4)));
        assert!(to_json(&card).unwrap().contains("\"through\": \"Ps 23:4\""));

        assert!(!to_json(&Card::new(start.clone(), "kjv1769-tok2", T0)).unwrap().contains("through"));

        grade_verse(&home, &loaded, &start, "kjv1769-tok2", Grade::Good, T0).unwrap();
        let (loaded, _) = load_cards(&home);
        assert_eq!(loaded[&start].through, Some(VRef::new("Ps", 23, 4)));
        assert_eq!(loaded[&start].reps, 1);

        let cov = coverage(&loaded, "2026-01-10T00:00:00Z");
        assert_eq!(
            cov.iter().map(|v| v.ref_key.as_str()).collect::<Vec<_>>(),
            ["Ps 23:1", "Ps 23:2", "Ps 23:3", "Ps 23:4"]
        );
        assert_eq!(due_queue(&loaded, "2026-01-10T00:00:00Z"), vec![start.clone()]);
        let sec = coverage_by_section(&loaded);
        let writings = sec.iter().find(|s| s.cards > 0).unwrap();
        assert_eq!((writings.cards, writings.reviews), (4, 1), "4 verses, one review");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_through_the_reader_cannot_use_degrades_to_one_verse() {
        let home = std::env::temp_dir().join(format!("plumbline-badspan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("memory")).unwrap();
        std::fs::write(
            home.join("memory").join("ps-23-1.json"),
            r#"{"format":"overlay-memory-v1","ref":"Ps 23:1","through":"Rev 22:21",
                "tokenization":"kjv1769-tok2","created":"2026-01-01T00:00:00Z",
                "ease":2.5,"intervalDays":0,"reps":0,"lapses":0,"due":"2026-01-01"}"#,
        )
        .unwrap();
        let (loaded, errs) = load_cards(&home);
        assert!(errs.is_empty());
        let c = &loaded[&VRef::new("Ps", 23, 1)];
        assert_eq!(c.through, None);
        assert_eq!(c.verses().len(), 1);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_card_file_we_cannot_read_is_never_overwritten() {
        let home = std::env::temp_dir().join(format!("plumbline-noclobber-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let jn = VRef::new("John", 3, 16);
        let path = card_file(&home, &jn);

        let future = r#"{"format":"overlay-memory-v9","ref":"John 3:16","tokenization":"kjv1769-tok2","created":"2026-01-01T00:00:00Z","ease":2.5,"intervalDays":40,"reps":9,"lapses":0,"due":"2026-02-10","reviews":[]}"#;
        for content in ["{ not json".to_string(), future.to_string()] {
            crate::store::write_atomic(&path, &content).unwrap();
            let (cards, errs) = load_cards(&home);
            assert!(!cards.contains_key(&jn), "a file we cannot read must not become a card");
            assert_eq!(errs.len(), 1, "it is reported, not read as absent: {errs:?}");

            for e in [
                grade_verse(&home, &cards, &jn, "kjv1769-tok2", Grade::Good, T0).err(),
                write_card(&home, &Card::new(jn.clone(), "kjv1769-tok2", T0)).err(),
            ] {
                let msg = e.map(|e| e.to_string()).unwrap_or_default();
                assert!(msg.contains("refusing to overwrite"), "want a refusal, got {msg:?}");
            }
            assert_eq!(
                std::fs::read_to_string(&path).unwrap(),
                content,
                "the bytes on disk must be exactly as the reader left them",
            );
        }

        std::fs::remove_file(&path).unwrap();
        let (cards, _) = load_cards(&home);
        grade_verse(&home, &cards, &jn, "kjv1769-tok2", Grade::Good, T0).unwrap();
        let (cards, errs) = load_cards(&home);
        assert!(errs.is_empty(), "{errs:?}");
        assert_eq!(cards[&jn].reps, 1);
        grade_verse(&home, &cards, &jn, "kjv1769-tok2", Grade::Good, "2026-01-02T00:00:00Z").unwrap();
        assert_eq!(load_cards(&home).0[&jn].reps, 2, "a readable card is still graded");

        crate::store::write_atomic(&path, "").unwrap();
        write_card(&home, &Card::new(jn.clone(), "kjv1769-tok2", T0)).unwrap();
        assert_eq!(load_cards(&home).0[&jn].reps, 0);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_card_keeps_the_keys_of_a_later_build() {
        let home = std::env::temp_dir().join(format!("plumbline-mem-forward-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let jn = VRef::new("John", 3, 16);
        let path = card_file(&home, &jn);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            r#"{"format":"overlay-memory-v1","ref":"John 3:16","tokenization":"kjv1769-tok2",
                "created":"2026-01-01T00:00:00Z","ease":2.5,"intervalDays":1,"reps":1,
                "lapses":0,"due":"2026-01-02",
                "reviews":[{"at":"2026-01-01T00:00:00Z","grade":"good","intervalDays":1,
                            "seconds":12,"device":{"kind":"phone"},"hints":["first letters"]}],
                "deck":"AWANA","fsrs":{"stability":4.2},"decks":["AWANA","family"]}"#,
        )
        .unwrap();

        let (cards, errs) = load_cards(&home);
        assert!(errs.is_empty(), "{errs:?}");
        grade_verse(&home, &cards, &jn, "kjv1769-tok2", Grade::Good, "2026-01-02T00:00:00Z").unwrap();

        let back: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(back["reps"], 2, "the grade itself must land");
        assert_eq!(back["reviews"].as_array().unwrap().len(), 2);
        assert_eq!(back["deck"], "AWANA", "an unknown scalar was stripped");
        assert_eq!(back["fsrs"], serde_json::json!({"stability":4.2}), "an unknown object was stripped");
        assert_eq!(back["decks"], serde_json::json!(["AWANA", "family"]), "an unknown array was stripped");
        assert_eq!(back["reviews"][0]["seconds"], 12, "a review's unknown scalar was stripped");
        assert_eq!(
            back["reviews"][0]["device"],
            serde_json::json!({"kind":"phone"}),
            "a review's unknown object was stripped"
        );
        assert_eq!(
            back["reviews"][0]["hints"],
            serde_json::json!(["first letters"]),
            "a review's unknown array was stripped"
        );
        assert!(back["reviews"][1].get("seconds").is_none());

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_card_with_no_unknown_keys_is_written_exactly_as_before() {
        let card = Card::new(VRef::new("John", 3, 16), "kjv1769-tok2", T0);
        assert_eq!(
            to_json(&card).unwrap(),
            r#"{
  "format": "overlay-memory-v1",
  "ref": "John 3:16",
  "tokenization": "kjv1769-tok2",
  "created": "2026-01-01T00:00:00Z",
  "ease": 2.5,
  "intervalDays": 0,
  "reps": 0,
  "lapses": 0,
  "due": "2026-01-01",
  "reviews": [],
  "lang": "en"
}
"#
        );
    }

    #[test]
    fn date_math_handles_month_and_leap_boundaries() {
        assert_eq!(add_days("2026-01-31T00:00:00Z", 1), "2026-02-01");
        assert_eq!(add_days("2026-12-31T12:00:00Z", 1), "2027-01-01");
        assert_eq!(add_days("2024-02-28T00:00:00Z", 1), "2024-02-29");
        assert_eq!(add_days("2026-02-28T00:00:00Z", 1), "2026-03-01");
    }
}
