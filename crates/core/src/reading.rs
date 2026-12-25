use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::canon;
use crate::civil::{date_to_days, days_between, days_to_date};
use crate::corpus::Corpus;
use crate::Error;

pub const FORMAT: &str = "plumbline-reading-v1";

pub const FILE_WORDS_PER_MINUTE: f32 = 700.0;

pub const DEFAULT_WORDS_PER_MINUTE: u32 = 300;

pub const SLOWEST_WORDS_PER_MINUTE: u32 = 100;

pub const FASTEST_WORDS_PER_MINUTE: u32 = 1000;

pub fn words_per_minute(setting: u32) -> f32 {
    let chosen = if setting == 0 { DEFAULT_WORDS_PER_MINUTE } else { setting };
    chosen.clamp(SLOWEST_WORDS_PER_MINUTE, FASTEST_WORDS_PER_MINUTE) as f32
}

pub const COMPLETE_AT: f32 = 0.85;

pub const FRESH_DAYS: i64 = 30;

pub const STALE_DAYS: i64 = 365;

pub const GRACE_SECONDS: f32 = 3.0;

pub const TICK_SECONDS: f32 = 30.0;

pub const IDLE_SECONDS: f32 = 120.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Spec {
    #[serde(rename = "wordsPerMinute")]
    pub words_per_minute: f32,
    #[serde(rename = "defaultWordsPerMinute")]
    pub default_words_per_minute: u32,
    #[serde(rename = "slowestWordsPerMinute")]
    pub slowest_words_per_minute: u32,
    #[serde(rename = "fastestWordsPerMinute")]
    pub fastest_words_per_minute: u32,
    #[serde(rename = "completeAt")]
    pub complete_at: f32,
    #[serde(rename = "freshDays")]
    pub fresh_days: i64,
    #[serde(rename = "staleDays")]
    pub stale_days: i64,
    #[serde(rename = "graceSeconds")]
    pub grace_seconds: f32,
    #[serde(rename = "tickSeconds")]
    pub tick_seconds: f32,
    #[serde(rename = "idleSeconds")]
    pub idle_seconds: f32,
    #[serde(rename = "smallestRowPercent")]
    pub smallest_row_percent: u32,
    #[serde(rename = "rowPercentStep")]
    pub row_percent_step: u32,
    #[serde(rename = "defaultRowPercent")]
    pub default_row_percent: u32,
}

pub fn spec(words_per_minute: f32) -> Spec {
    Spec {
        words_per_minute,
        default_words_per_minute: DEFAULT_WORDS_PER_MINUTE,
        slowest_words_per_minute: SLOWEST_WORDS_PER_MINUTE,
        fastest_words_per_minute: FASTEST_WORDS_PER_MINUTE,
        complete_at: COMPLETE_AT,
        fresh_days: FRESH_DAYS,
        stale_days: STALE_DAYS,
        grace_seconds: GRACE_SECONDS,
        tick_seconds: TICK_SECONDS,
        idle_seconds: IDLE_SECONDS,
        smallest_row_percent: crate::rows::SMALLEST_ROW_PERCENT,
        row_percent_step: crate::rows::ROW_PERCENT_STEP,
        default_row_percent: crate::rows::DEFAULT_ROW_PERCENT,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", ts(rename = "ReadingStanding"))]
pub enum Standing {
    Unread,
    Partial,
    Read,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ChapterReading {
    #[serde(rename = "c")]
    pub chapter: u16,
    #[serde(default)]
    pub reached: u16,
    #[serde(default)]
    pub dwell: f32,
    #[serde(rename = "lastRead", skip_serializing_if = "Option::is_none", default)]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_read: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub touched: Option<String>,
    #[serde(skip_serializing_if = "says_no_more_than_the_date", default)]
    pub reads: u32,
    #[serde(rename = "perVerse", skip_serializing_if = "Vec::is_empty", default)]
    pub per_verse: Vec<u16>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn says_no_more_than_the_date(n: &u32) -> bool {
    *n <= 1
}

impl ChapterReading {
    pub fn times_read(&self) -> u32 {
        self.reads.max(u32::from(self.last_read.is_some()))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
struct BookFile {
    format: String,
    book: String,
    chapters: Vec<ChapterReading>,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
struct SinceFile {
    format: String,
    since: String,
}

pub type Store = HashMap<String, Vec<ChapterReading>>;

fn reading_dir(home: impl AsRef<Path>) -> PathBuf {
    home.as_ref().join("reading")
}

fn book_file(home: impl AsRef<Path>, book: &str) -> PathBuf {
    reading_dir(home).join(format!("{}.json", book.to_lowercase()))
}

fn since_file(home: impl AsRef<Path>) -> PathBuf {
    reading_dir(home).join("_since.json")
}

pub fn load(home: impl AsRef<Path>) -> (Store, Vec<String>) {
    let mut store = Store::new();
    let mut errors = Vec::new();
    let dir = reading_dir(&home);
    let entries = match std::fs::read_dir(&dir) {
        Ok(e) => e,
        Err(_) => return (store, errors),
    };
    for path in entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .filter(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('_')))
    {
        match std::fs::read(&path) {
            Err(e) => errors.push(format!("{}: {e}", path.display())),
            Ok(bytes) => match serde_json::from_slice::<BookFile>(&bytes) {
                Ok(f) if f.format == FORMAT => {
                    if canon::book_by_id(&f.book).is_some() {
                        store.insert(f.book, f.chapters);
                    } else {
                        errors.push(format!("{}: unknown book {}", path.display(), f.book));
                    }
                }
                Ok(f) => errors.push(format!("{}: unknown reading format {}", path.display(), f.format)),
                Err(e) => errors.push(format!("{}: {e}", path.display())),
            },
        }
    }
    (store, errors)
}

pub fn load_book(home: impl AsRef<Path>, book: &str) -> Result<Vec<ChapterReading>, Error> {
    let path = book_file(&home, book);
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(Error::Io { path: path.display().to_string(), source: e }),
    };
    if bytes.iter().all(|b| b.is_ascii_whitespace()) {
        return Ok(Vec::new());
    }
    match serde_json::from_slice::<BookFile>(&bytes) {
        Ok(f) if f.format == FORMAT && f.book == book => Ok(f.chapters),
        _ => Err(Error::Corpus(format!("{} exists but could not be read — refusing to overwrite", path.display()))),
    }
}

pub fn write_book(home: impl AsRef<Path>, book: &str, chapters: &[ChapterReading]) -> Result<(), Error> {
    let path = book_file(&home, book);
    if chapters.is_empty() {
        return match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(Error::Io { path: path.display().to_string(), source: e }),
        };
    }
    let mut chapters = chapters.to_vec();
    chapters.sort_by_key(|c| c.chapter);
    let extra = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice::<BookFile>(&b).ok())
        .map(|f| f.extra)
        .unwrap_or_default();
    let f = BookFile { format: FORMAT.to_string(), book: book.to_string(), chapters, extra };
    let json = serde_json::to_string_pretty(&f).map_err(|e| Error::Parse(e.to_string()))?;
    crate::store::write_atomic(path, &(json + "\n"))
}

pub fn ensure_since(home: impl AsRef<Path>, now: &str) -> Result<String, Error> {
    if let Some(s) = since(&home) {
        return Ok(s);
    }
    let path = since_file(&home);
    if std::fs::read(&path).is_ok_and(|b| !b.iter().all(|b| b.is_ascii_whitespace())) {
        return Err(Error::Corpus(format!("{} exists but could not be read — refusing to overwrite", path.display())));
    }
    let date = day_of(now);
    let f = SinceFile { format: FORMAT.to_string(), since: date.clone() };
    let json = serde_json::to_string_pretty(&f).map_err(|e| Error::Parse(e.to_string()))?;
    crate::store::write_atomic(path, &(json + "\n"))?;
    Ok(date)
}

pub fn since(home: impl AsRef<Path>) -> Option<String> {
    let bytes = std::fs::read(since_file(&home)).ok()?;
    let f: SinceFile = serde_json::from_slice(&bytes).ok()?;
    (f.format == FORMAT).then_some(f.since)
}

pub fn day_of(stamp: &str) -> String {
    crate::civil::day_of(stamp)
}

#[derive(Clone, Debug, Default)]
pub struct ChapterWords {
    by_book: HashMap<String, Vec<u32>>,
}

impl ChapterWords {
    #[cfg(test)]
    pub(crate) fn from_counts(by_book: impl IntoIterator<Item = (String, Vec<u32>)>) -> Self {
        ChapterWords { by_book: by_book.into_iter().collect() }
    }

    pub fn build(corpus: &Corpus) -> Self {
        let mut by_book: HashMap<String, Vec<u32>> = HashMap::new();
        for v in corpus.verses_iter() {
            let slot = by_book.entry(v.book.clone()).or_default();
            let idx = v.chapter as usize;
            if slot.len() < idx {
                slot.resize(idx, 0);
            }
            slot[idx - 1] += verse_words(v);
        }
        ChapterWords { by_book }
    }

    pub fn words(&self, book: &str, chapter: u16) -> u32 {
        self.by_book.get(book).and_then(|v| v.get(chapter.checked_sub(1)? as usize)).copied().unwrap_or(0)
    }

    pub fn chapters(&self, book: &str) -> u16 {
        self.by_book.get(book).map_or(0, |v| v.len() as u16)
    }

    pub fn book_words(&self, book: &str) -> u32 {
        self.by_book.get(book).map_or(0, |v| v.iter().sum())
    }
}

fn verse_words(v: &crate::corpus::Verse) -> u32 {
    v.tokens.iter().filter(|t| !t.word.is_empty()).count() as u32
}

pub fn cumulative_words(corpus: &Corpus, book: &str, chapter: u16) -> Vec<(u16, u32)> {
    let mut out = Vec::new();
    let mut acc = 0u32;
    for v in corpus.chapter_verses(book, chapter) {
        acc += verse_words(v);
        out.push((v.verse, acc));
    }
    out
}

#[cfg(test)]
fn words_through(corpus: &Corpus, book: &str, chapter: u16, reached: u16) -> u32 {
    if reached == 0 {
        return 0;
    }
    let cum = cumulative_words(corpus, book, chapter);
    let mut words = 0;
    for (verse, acc) in &cum {
        if *verse <= reached {
            words = *acc;
        }
    }
    if cum.last().is_some_and(|(v, _)| reached >= *v) {
        words = cum.last().map_or(0, |(_, a)| *a);
    }
    words
}

fn last_verse(corpus: &Corpus, book: &str, chapter: u16) -> u16 {
    corpus.chapter_verses(book, chapter).last().map_or(0, |v| v.verse)
}

fn reached_end(corpus: &Corpus, book: &str, chapter: u16, reached: u16) -> bool {
    let end = last_verse(corpus, book, chapter);
    end > 0 && reached >= end
}

pub fn seconds_for_words(words: u32) -> f32 {
    words as f32 * 60.0 / FILE_WORDS_PER_MINUTE
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Heat {
    pub pct: f32,
    pub standing: Standing,
    pub glow: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub days: Option<i64>,
    #[serde(default, rename = "lastRead", skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_read: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ChapterHeat {
    pub chapter: u16,
    pub words: u32,
    pub reads: u32,
    #[serde(flatten)]
    pub heat: Heat,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BookHeat {
    pub book: String,
    pub name: String,
    pub chapters: u16,
    pub words: u32,
    pub read: u16,
    pub reads: u32,
    pub ahead: u16,
    #[serde(flatten)]
    pub heat: Heat,
}

pub fn glow_for_days(days: i64) -> f32 {
    if days <= FRESH_DAYS {
        return 0.0;
    }
    let span = (STALE_DAYS - FRESH_DAYS) as f32;
    (((days - FRESH_DAYS) as f32) / span).clamp(0.0, 1.0)
}

fn pass_pct(corpus: &Corpus, book: &str, r: &ChapterReading, words: u32) -> f32 {
    if words == 0 {
        return 0.0;
    }
    let covered: f32 = pass_seconds(corpus, book, r).iter().sum::<f32>() * FILE_WORDS_PER_MINUTE / 60.0;
    (covered / words as f32).clamp(0.0, 1.0)
}

fn verse_need(v: &crate::corpus::Verse) -> f32 {
    seconds_for_words(verse_words(v))
}

fn spend(secs: &mut [f32], needs: &[f32], from: usize, to: usize, mut seconds: f32) {
    for i in from..to.min(needs.len()) {
        if seconds <= 0.0 {
            break;
        }
        let take = (needs[i] - secs[i]).max(0.0).min(seconds);
        secs[i] += take;
        seconds -= take;
    }
}

fn verses_through(numbers: &[u16], verse: u16) -> usize {
    numbers.iter().take_while(|n| **n <= verse).count()
}

fn pass_seconds(corpus: &Corpus, book: &str, r: &ChapterReading) -> Vec<f32> {
    let verses = corpus.chapter_verses(book, r.chapter);
    let needs: Vec<f32> = verses.iter().map(verse_need).collect();
    let mut secs: Vec<f32> = needs
        .iter()
        .enumerate()
        .map(|(i, need)| need * f32::from(r.per_verse.get(i).copied().unwrap_or(0).min(1000)) / 1000.0)
        .collect();
    let loose = r.dwell - secs.iter().sum::<f32>();
    if loose > LOOSE_SECONDS {
        let numbers: Vec<u16> = verses.iter().map(|v| v.verse).collect();
        spend(&mut secs, &needs, 0, verses_through(&numbers, r.reached), loose);
    }
    secs
}

const LOOSE_SECONDS: f32 = 0.05;

fn heat_of(corpus: &Corpus, book: &str, r: Option<&ChapterReading>, words: u32, now: &str) -> Heat {
    let last_read = r.and_then(|r| r.last_read.clone());
    let touched = r.and_then(|r| r.touched.clone());

    let contact = [last_read.as_deref(), touched.as_deref()].into_iter().flatten().filter_map(date_to_days).max();
    let has_progress = r.is_some_and(|r| r.dwell > 0.0);
    let ramp = match contact {
        Some(d) => glow_for_days((date_to_days(now).unwrap_or(d) - d).max(0)),
        None if has_progress => 0.0,
        None => 1.0,
    };

    match &last_read {
        Some(from) => {
            let elapsed = days_between(from, now).unwrap_or(0).max(0);
            Heat { pct: 1.0, standing: Standing::Read, glow: ramp, days: Some(elapsed), last_read }
        }
        None => {
            let pct = r.map_or(0.0, |r| pass_pct(corpus, book, r, words));
            let standing = if pct > 0.0 { Standing::Partial } else { Standing::Unread };
            let glow = if pct > 0.0 { (1.0 - pct).clamp(0.0, 1.0) * ramp } else { 1.0 };
            Heat { pct, standing, glow, days: None, last_read: None }
        }
    }
}

pub fn book_chapters(corpus: &Corpus, words: &ChapterWords, store: &Store, book: &str, now: &str) -> Vec<ChapterHeat> {
    let recs = store.get(book);
    (1..=words.chapters(book))
        .map(|c| {
            let r = recs.and_then(|v| v.iter().find(|r| r.chapter == c));
            let w = words.words(book, c);
            let reads = r.map_or(0, ChapterReading::times_read);
            ChapterHeat { chapter: c, words: w, reads, heat: heat_of(corpus, book, r, w, now) }
        })
        .collect()
}

pub fn books(corpus: &Corpus, words: &ChapterWords, store: &Store, now: &str) -> Vec<BookHeat> {
    canon::book_ids()
        .map(|book| {
            let chapters = book_chapters(corpus, words, store, book, now);
            let total: u32 = chapters.iter().map(|c| c.words).sum();
            let weight = |f: fn(&ChapterHeat) -> f32| -> f32 {
                if total == 0 {
                    return 0.0;
                }
                let sum: f32 = chapters.iter().map(|c| f(c) * c.words as f32).sum();
                (sum / total as f32).clamp(0.0, 1.0)
            };
            let pct = weight(|c| c.heat.pct);
            let glow = weight(|c| c.heat.glow);
            let real: Vec<&ChapterHeat> = chapters.iter().filter(|c| c.words > 0).collect();
            let read = real.iter().filter(|c| c.heat.standing == Standing::Read).count() as u16;
            let reads = real.iter().map(|c| c.reads).min().unwrap_or(0);
            let ahead = real.iter().filter(|c| c.reads > reads).count() as u16;
            let days = chapters.iter().filter_map(|c| c.heat.days).min();
            let last_read = chapters
                .iter()
                .filter_map(|c| c.heat.last_read.clone())
                .max_by_key(|d| date_to_days(d).unwrap_or(i64::MIN));
            let standing = match () {
                _ if pct <= 0.0 => Standing::Unread,
                _ if !real.is_empty() && read == real.len() as u16 => Standing::Read,
                _ => Standing::Partial,
            };
            BookHeat {
                book: book.to_string(),
                name: crate::i18n::book_name(crate::i18n::active(), book),
                chapters: chapters.len() as u16,
                words: total,
                read,
                reads,
                ahead,
                heat: Heat { pct, standing, glow, days, last_read },
            }
        })
        .collect()
}

pub type Section = (&'static str, u8, &'static [(usize, usize)]);

pub const SECTIONS: [Section; 11] = [
    ("bible", 0, &[(0, 65)]),
    ("ot", 0, &[(0, 38)]),
    ("law", 1, &[(0, 4)]),
    ("history", 1, &[(5, 16)]),
    ("psalms", 1, &[(18, 18)]),
    ("wisdom", 1, &[(17, 17), (19, 21)]),
    ("prophets", 1, &[(22, 38)]),
    ("nt", 0, &[(39, 65)]),
    ("gospelsActs", 1, &[(39, 43)]),
    ("lettersRevelation", 1, &[(44, 65)]),
    ("prophecy", 0, &[(26, 26), (65, 65)]),
];

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SectionReads {
    pub id: &'static str,
    pub name: String,
    pub depth: u8,
    pub chapters: u16,
    pub reads: u32,
    pub ahead: u16,
    pub books: Vec<&'static str>,
}

fn section_name(id: &str) -> String {
    let lang = crate::i18n::active();
    match id {
        "ot" => crate::i18n::t(lang, "booknav.old", &[]),
        "nt" => crate::i18n::t(lang, "booknav.new", &[]),
        "psalms" => crate::i18n::book_name(lang, "Ps"),
        "law" => crate::reference::segment_label("Law", lang),
        "history" => crate::reference::segment_label("History", lang),
        "wisdom" => crate::reference::segment_label("Wisdom", lang),
        "prophets" => crate::reference::segment_label("Prophets", lang),
        _ => crate::i18n::t(lang, &format!("reading.section.{id}"), &[]),
    }
}

pub fn sections(words: &ChapterWords, store: &Store) -> Vec<SectionReads> {
    let ids: Vec<&str> = canon::book_ids().collect();
    SECTIONS
        .iter()
        .map(|&(id, depth, ranges)| {
            let mut counts = Vec::new();
            let mut books = Vec::new();
            for &(lo, hi) in ranges {
                for book in &ids[lo..=hi] {
                    books.push(*book);
                    let recs = store.get(*book);
                    for c in 1..=words.chapters(book) {
                        if words.words(book, c) == 0 {
                            continue;
                        }
                        let r = recs.and_then(|v| v.iter().find(|r| r.chapter == c));
                        counts.push(r.map_or(0, ChapterReading::times_read));
                    }
                }
            }
            let reads = counts.iter().copied().min().unwrap_or(0);
            SectionReads {
                id,
                name: section_name(id),
                depth,
                chapters: counts.len() as u16,
                reads,
                ahead: counts.iter().filter(|&&n| n > reads).count() as u16,
                books,
            }
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Forecast {
    pub start: String,
    pub days: i64,
    pub words_read: u32,
    pub words_left: u32,
    pub chapters_read: u16,
    pub chapters_left: u16,
    pub finish: String,
}

pub fn forecast(words: &ChapterWords, store: &Store, now: &str) -> Option<Forecast> {
    let today = date_to_days(now)?;
    let (mut words_read, mut words_left) = (0u32, 0u32);
    let (mut chapters_read, mut chapters_left) = (0u16, 0u16);
    let mut start: Option<i64> = None;
    let chapters: Vec<(u32, Option<&ChapterReading>)> = canon::book_ids()
        .flat_map(|book| {
            let recs = store.get(book);
            (1..=words.chapters(book))
                .map(move |c| (words.words(book, c), recs.and_then(|v| v.iter().find(|r| r.chapter == c))))
        })
        .filter(|(w, _)| *w > 0)
        .collect();
    let floor = chapters.iter().map(|(_, r)| r.map_or(0, ChapterReading::times_read)).min().unwrap_or(0);
    for &(w, r) in &chapters {
        let last = r.filter(|r| r.times_read() > floor).and_then(|r| r.last_read.as_deref());
        match last.and_then(date_to_days) {
            Some(d) => {
                words_read += w;
                chapters_read += 1;
                start = Some(start.map_or(d, |s| s.min(d)));
            }
            None => {
                words_left += w;
                chapters_left += 1;
            }
        }
    }
    let start = start?;
    if chapters_left == 0 || words_read == 0 {
        return None;
    }
    let days = (today - start).max(0) + 1;
    let per_day = f64::from(words_read) / days as f64;
    let days_left = (f64::from(words_left) / per_day).ceil().max(1.0) as i64;
    Some(Forecast {
        start: days_to_date(start),
        days,
        words_read,
        words_left,
        chapters_read,
        chapters_left,
        finish: days_to_date(today + days_left),
    })
}

pub const LEDGER_FORMAT: &str = "plumbline-reading-days-v1";
pub const LEDGER_FILE: &str = "_days.json";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DayCount {
    #[serde(rename = "w")]
    pub words: u32,
    #[serde(rename = "c")]
    pub chapters: u16,
}

pub type Ledger = BTreeMap<String, DayCount>;

#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
struct LedgerDoc {
    format: String,
    #[serde(default)]
    days: Ledger,
}

pub enum LedgerFile {
    Absent,
    Damaged,
    Read(Ledger),
}

fn ledger_path(home: impl AsRef<Path>) -> PathBuf {
    home.as_ref().join("reading").join(LEDGER_FILE)
}

pub fn parse_ledger(bytes: &[u8]) -> Option<Ledger> {
    serde_json::from_slice::<LedgerDoc>(bytes).ok().filter(|d| d.format == LEDGER_FORMAT).map(|d| d.days)
}

pub fn ledger_to_bytes(days: &Ledger) -> Vec<u8> {
    let doc = LedgerDoc { format: LEDGER_FORMAT.to_string(), days: days.clone() };
    (serde_json::to_string_pretty(&doc).unwrap_or_default() + "\n").into_bytes()
}

pub fn read_ledger(home: impl AsRef<Path>) -> LedgerFile {
    match std::fs::read(ledger_path(home)) {
        Ok(b) => parse_ledger(&b).map_or(LedgerFile::Damaged, LedgerFile::Read),
        Err(_) => LedgerFile::Absent,
    }
}

pub fn backfill_ledger(store: &Store, words: &ChapterWords) -> Ledger {
    let mut days = Ledger::new();
    for book in canon::book_ids() {
        for r in store.get(book).into_iter().flatten() {
            let Some(day) = r.last_read.as_deref() else { continue };
            let w = words.words(book, r.chapter);
            if w == 0 {
                continue;
            }
            let e = days.entry(day.to_string()).or_default();
            e.words += w;
            e.chapters += 1;
        }
    }
    days
}

pub fn ledger(home: impl AsRef<Path>, words: &ChapterWords) -> Ledger {
    match read_ledger(&home) {
        LedgerFile::Read(l) => l,
        LedgerFile::Absent | LedgerFile::Damaged => backfill_ledger(&load(&home).0, words),
    }
}

fn ledger_adjust(
    home: impl AsRef<Path>,
    words: &ChapterWords,
    day: &str,
    chapter_words: u32,
    delta: i32,
) -> Result<(), Error> {
    let mut days = match read_ledger(&home) {
        LedgerFile::Read(l) => l,
        LedgerFile::Absent => backfill_ledger(&load(&home).0, words),
        LedgerFile::Damaged => return Ok(()),
    };
    let e = days.entry(day.to_string()).or_default();
    if delta > 0 {
        e.words = e.words.saturating_add(chapter_words);
        e.chapters = e.chapters.saturating_add(1);
    } else {
        e.words = e.words.saturating_sub(chapter_words);
        e.chapters = e.chapters.saturating_sub(1);
    }
    if *e == DayCount::default() {
        days.remove(day);
    }
    let path = ledger_path(&home);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Error::Io { path: dir.display().to_string(), source: e })?;
    }
    crate::store::write_atomic_bytes(path, &ledger_to_bytes(&days))
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PaceWindow {
    pub id: &'static str,
    pub days: i64,
    pub words: u64,
    pub chapters: u32,
    pub words_per_day: f64,
    pub chapters_per_day: f64,
    pub prev_days: i64,
    pub prev_words: u64,
    pub prev_chapters: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Pace {
    pub windows: Vec<PaceWindow>,
    pub recent: Vec<u8>,
}

pub const YEAR_DAYS: i64 = 365;

pub const RECENT_DAYS: i64 = 7;

pub fn recent(today: i64, mark: impl Fn(i64) -> u8) -> Vec<u8> {
    (today - RECENT_DAYS + 1..=today).map(mark).collect()
}

pub fn all_time_from(first: i64, since: Option<&str>) -> i64 {
    since.and_then(date_to_days).map_or(first, |s| s.min(first))
}

pub fn baseline(id: &str, days: i64, today: i64, first: i64) -> Option<(i64, i64)> {
    let len = match id {
        "day" => 7,
        "week" | "month" | "year" => days,
        _ => return None,
    };
    let to = today - days;
    let from = to - len + 1;
    (first <= from).then_some((from, to))
}

pub fn pace(ledger: &Ledger, now: &str, since: Option<&str>) -> Option<Pace> {
    let today = date_to_days(&day_of(now))?;
    let first = all_time_from(ledger.keys().filter_map(|d| date_to_days(d)).min()?, since);
    let all = (today - first).max(0) + 1;
    let window = |id: &'static str, days: i64| {
        let from = today - days + 1;
        let prev = baseline(id, days, today, first);
        let (mut words, mut chapters) = (0u64, 0u32);
        let (mut prev_words, mut prev_chapters) = (0u64, 0u32);
        for (d, c) in ledger {
            let Some(d) = date_to_days(d) else { continue };
            if d >= from {
                words += u64::from(c.words);
                chapters += u32::from(c.chapters);
            } else if prev.is_some_and(|(a, b)| (a..=b).contains(&d)) {
                prev_words += u64::from(c.words);
                prev_chapters += u32::from(c.chapters);
            }
        }
        PaceWindow {
            id,
            days,
            words,
            chapters,
            words_per_day: words as f64 / days as f64,
            chapters_per_day: f64::from(chapters) / days as f64,
            prev_days: prev.map_or(0, |(a, b)| b - a + 1),
            prev_words,
            prev_chapters,
        }
    };
    let read: std::collections::BTreeSet<i64> =
        ledger.iter().filter(|(_, c)| c.chapters > 0).filter_map(|(d, _)| date_to_days(d)).collect();
    Some(Pace {
        windows: vec![
            window("day", 1),
            window("week", 7),
            window("month", 30),
            window("year", YEAR_DAYS),
            window("all", all),
        ],
        recent: recent(today, |d| u8::from(read.contains(&d))),
    })
}

pub const MAX_STEP_SECONDS: f32 = 5.0;

#[derive(Clone, Debug, PartialEq)]
pub struct DwellReport {
    pub book: String,
    pub chapter: u16,
    pub reached: u16,
    pub seconds: f32,
    pub spans: Vec<Span>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub first: u16,
    pub last: u16,
    pub seconds: f32,
}

#[derive(Clone, Debug, Default)]
pub struct DwellTracker {
    owner: Option<(String, u16)>,
    finished: Option<(String, u16)>,
    reached: u16,
    on_screen: f32,
    since_input: f32,
    pending: f32,
    spans: Vec<Span>,
    graced: bool,
    read_out: Vec<(String, ScreenKey)>,
    held: Option<(String, ScreenKey, f32)>,
}

type ScreenKey = (u16, u16, u16);

pub const MAX_SCREEN_CHAPTERS: usize = 8;

#[derive(Clone, Debug, PartialEq)]
pub struct OnScreen {
    pub chapter: u16,
    pub first: u16,
    pub last: u16,
    pub need: f32,
}

impl OnScreen {
    fn key(&self) -> ScreenKey {
        (self.chapter, self.first, self.last)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn screen(
    corpus: &Corpus,
    book: &str,
    chapter: u16,
    first: u16,
    last: u16,
    through_chapter: u16,
    through_verse: u16,
    words_per_minute: f32,
) -> Vec<OnScreen> {
    if through_chapter <= chapter {
        return vec![OnScreen { chapter, first, last, need: f32::INFINITY }];
    }
    let need = |chapter: u16, first: u16, last: u16| {
        let words: u32 = corpus
            .chapter_verses(book, chapter)
            .iter()
            .filter(|v| v.verse >= first && v.verse <= last)
            .map(verse_words)
            .sum();
        words as f32 * 60.0 / words_per_minute
    };
    (chapter..=through_chapter)
        .take(MAX_SCREEN_CHAPTERS)
        .filter_map(|c| {
            let first = if c == chapter { first.max(1) } else { 1 };
            let last = match c {
                c if c == chapter => last,
                c if c == through_chapter => through_verse,
                c => last_verse(corpus, book, c),
            };
            (last >= first).then(|| OnScreen { chapter: c, first, last, need: need(c, first, last) })
        })
        .collect()
}

impl DwellTracker {
    pub fn tick(
        &mut self,
        target: Option<(&str, u16)>,
        reached: u16,
        interacted: bool,
        step: f32,
    ) -> Option<DwellReport> {
        self.tick_span(target, 0, reached, interacted, step)
    }

    pub fn tick_span(
        &mut self,
        target: Option<(&str, u16)>,
        first: u16,
        last: u16,
        interacted: bool,
        step: f32,
    ) -> Option<DwellReport> {
        match target {
            Some((book, chapter)) => self.tick_screen(
                Some(book),
                &[OnScreen { chapter, first, last, need: f32::INFINITY }],
                interacted,
                step,
            ),
            None => self.tick_screen(None, &[], interacted, step),
        }
    }

    pub fn tick_screen(
        &mut self,
        book: Option<&str>,
        screen: &[OnScreen],
        interacted: bool,
        step: f32,
    ) -> Option<DwellReport> {
        let (Some(book), Some(lowest)) = (book, screen.last()) else {
            self.read_out.clear();
            self.held = None;
            return self.advance(None, 0, 0, interacted, step);
        };
        let shown = |b: &str, c: u16| b == book && screen.iter().any(|s| s.chapter == c);
        if self.finished.as_ref().is_some_and(|(b, c)| !shown(b, *c)) {
            self.finished = None;
        }
        let finished = self.finished.as_ref().map(|(_, c)| *c);
        self.read_out.retain(|(b, key)| b == book && screen.iter().any(|s| s.key() == *key));
        let at = screen
            .iter()
            .find(|s| Some(s.chapter) != finished && !self.read_out.iter().any(|(_, key)| *key == s.key()))
            .unwrap_or(lowest);
        if Some(at.chapter) == finished {
            self.held = None;
            return self.advance(None, 0, 0, interacted, step);
        }
        let step = if step.is_finite() { step.clamp(0.0, MAX_STEP_SECONDS) } else { 0.0 };
        let held = match self.held.take() {
            Some((b, key, seconds)) if b == book && key == at.key() => seconds + step,
            _ => 0.0,
        };
        if held >= at.need {
            self.read_out.push((book.to_string(), at.key()));
        }
        self.held = Some((book.to_string(), at.key(), held));
        self.advance(Some((book, at.chapter)), at.first, at.last, interacted, step)
    }

    fn advance(
        &mut self,
        target: Option<(&str, u16)>,
        first: u16,
        last: u16,
        interacted: bool,
        step: f32,
    ) -> Option<DwellReport> {
        let reached = last;
        let step = if step.is_finite() { step.clamp(0.0, MAX_STEP_SECONDS) } else { 0.0 };
        let same = match (self.owner.as_ref(), target) {
            (Some((b, c)), Some((nb, nc))) => b == nb && *c == nc,
            (None, None) => true,
            _ => false,
        };
        if !same {
            let out = self.bank();
            self.owner = target.map(|(b, c)| (b.to_string(), c));
            self.reached = reached;
            self.on_screen = 0.0;
            self.since_input = 0.0;
            self.graced = false;
            return out;
        }
        self.owner.as_ref()?;
        if interacted {
            self.since_input = 0.0;
        }
        self.reached = self.reached.max(reached);
        self.on_screen += step;
        self.since_input += step;
        if self.on_screen < GRACE_SECONDS || self.since_input > IDLE_SECONDS {
            return None;
        }
        let mut earned = step;
        if !self.graced {
            self.graced = true;
            earned += self.on_screen - step;
        }
        self.pending += earned;
        let last = if first == 0 { self.reached } else { last };
        match self.spans.last_mut() {
            Some(s) if first == 0 && s.first == 0 => {
                s.last = last;
                s.seconds += earned;
            }
            Some(s) if s.first == first && s.last == last => s.seconds += earned,
            _ => self.spans.push(Span { first, last, seconds: earned }),
        }
        (self.pending >= TICK_SECONDS).then(|| self.bank()).flatten()
    }

    pub fn finish(&mut self, book: &str, chapter: u16) {
        self.finished = Some((book.to_string(), chapter));
        self.owner = None;
        self.pending = 0.0;
        self.spans.clear();
    }

    pub fn stop(&mut self) -> Option<DwellReport> {
        self.tick(None, 0, false, 0.0)
    }

    fn bank(&mut self) -> Option<DwellReport> {
        let seconds = std::mem::take(&mut self.pending);
        let spans = std::mem::take(&mut self.spans);
        let (book, chapter) = self.owner.clone()?;
        (seconds > 0.0).then_some(DwellReport { book, chapter, reached: self.reached, seconds, spans })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Recorded {
    pub book: String,
    pub chapter: u16,
    pub pct: f32,
    pub completed: bool,
    #[serde(skip)]
    pub first_pass: bool,
    #[serde(default, rename = "lastRead", skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_read: Option<String>,
}

#[allow(clippy::too_many_arguments)]
pub fn record(
    home: impl AsRef<Path>,
    corpus: &Corpus,
    words: &ChapterWords,
    book: &str,
    chapter: u16,
    reached: u16,
    seconds: f32,
    now: &str,
    words_per_minute: f32,
) -> Result<Recorded, Error> {
    record_spans(
        home,
        corpus,
        words,
        book,
        chapter,
        &[Span { first: 0, last: reached, seconds }],
        now,
        words_per_minute,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn record_spans(
    home: impl AsRef<Path>,
    corpus: &Corpus,
    words: &ChapterWords,
    book: &str,
    chapter: u16,
    spans: &[Span],
    now: &str,
    words_per_minute: f32,
) -> Result<Recorded, Error> {
    let on_file = words_per_minute / FILE_WORDS_PER_MINUTE;
    let reached = spans.iter().map(|s| s.last).max().unwrap_or(0);
    let seconds: f32 = spans.iter().map(|s| s.seconds.max(0.0)).sum();
    let mut list = load_book(&home, book)?;
    let idx = match list.iter().position(|r| r.chapter == chapter) {
        Some(i) => i,
        None => {
            list.push(ChapterReading { chapter, ..Default::default() });
            list.len() - 1
        }
    };
    let total = words.words(book, chapter);
    let rec = &mut list[idx];
    let mut secs = pass_seconds(corpus, book, rec);
    rec.reached = rec.reached.max(reached);
    let verses = corpus.chapter_verses(book, chapter);
    let needs: Vec<f32> = verses.iter().map(verse_need).collect();
    let numbers: Vec<u16> = verses.iter().map(|v| v.verse).collect();
    for s in spans {
        let from = if s.first == 0 { 0 } else { verses_through(&numbers, s.first.saturating_sub(1)) };
        let through = if s.first == 0 { rec.reached } else { s.last };
        spend(&mut secs, &needs, from, verses_through(&numbers, through), s.seconds.max(0.0) * on_file);
    }
    rec.per_verse = secs
        .iter()
        .zip(&needs)
        .map(|(s, need)| if *need > 0.0 { (s / need * 1000.0).round().min(1000.0) as u16 } else { 0 })
        .collect();
    while rec.per_verse.last() == Some(&0) {
        rec.per_verse.pop();
    }
    rec.dwell = needs.iter().zip(&rec.per_verse).map(|(need, m)| need * f32::from(*m) / 1000.0).sum();
    if seconds > 0.0 {
        rec.touched = Some(day_of(now));
    }

    let pct = pass_pct(corpus, book, rec, total);
    let completed = pct >= COMPLETE_AT && total > 0 && reached_end(corpus, book, chapter, rec.reached);
    let first_pass = completed && rec.last_read.is_none();
    if completed {
        rec.reads = rec.times_read() + 1;
        rec.last_read = Some(day_of(now));
        rec.touched = Some(day_of(now));
        rec.reached = 0;
        rec.dwell = 0.0;
        rec.per_verse.clear();
    }
    let out = Recorded {
        book: book.to_string(),
        chapter,
        pct: if completed { 1.0 } else { pct },
        completed,
        first_pass,
        last_read: rec.last_read.clone(),
    };
    if completed {
        ledger_adjust(&home, words, &day_of(now), total, 1)?;
    }
    write_book(&home, book, &list)?;
    Ok(out)
}

pub fn mark_read(home: impl AsRef<Path>, book: &str, chapter: u16, date: &str) -> Result<bool, Error> {
    mark_read_inner(home, None, book, chapter, date)
}

pub fn mark_read_counted(
    home: impl AsRef<Path>,
    words: &ChapterWords,
    book: &str,
    chapter: u16,
    date: &str,
) -> Result<bool, Error> {
    mark_read_inner(home, Some(words), book, chapter, date)
}

fn mark_read_inner(
    home: impl AsRef<Path>,
    words: Option<&ChapterWords>,
    book: &str,
    chapter: u16,
    date: &str,
) -> Result<bool, Error> {
    let mut list = load_book(&home, book)?;
    let day = day_of(date);
    let (first_pass, added) = match list.iter_mut().find(|r| r.chapter == chapter) {
        Some(r) => {
            let first = r.last_read.is_none();
            let added = r.last_read.as_deref() != Some(day.as_str());
            if added {
                r.reads = r.times_read() + 1;
            }
            r.last_read = Some(day.clone());
            r.touched = Some(day.clone());
            r.reached = 0;
            r.dwell = 0.0;
            r.per_verse.clear();
            (first, added)
        }
        None => {
            list.push(ChapterReading {
                chapter,
                reached: 0,
                dwell: 0.0,
                last_read: Some(day.clone()),
                touched: Some(day.clone()),
                reads: 1,
                per_verse: Vec::new(),
                extra: Map::new(),
            });
            (true, true)
        }
    };
    if let (Some(words), true) = (words, added) {
        ledger_adjust(&home, words, &day, words.words(book, chapter), 1)?;
    }
    write_book(&home, book, &list)?;
    Ok(first_pass)
}

pub fn forget(home: impl AsRef<Path>, book: &str, chapter: u16) -> Result<(), Error> {
    forget_inner(home, None, book, chapter)
}

pub fn forget_counted(home: impl AsRef<Path>, words: &ChapterWords, book: &str, chapter: u16) -> Result<(), Error> {
    forget_inner(home, Some(words), book, chapter)
}

fn forget_inner(home: impl AsRef<Path>, words: Option<&ChapterWords>, book: &str, chapter: u16) -> Result<(), Error> {
    let mut list = load_book(&home, book)?;
    if let Some(words) = words {
        if let Some(day) = list.iter().find(|r| r.chapter == chapter).and_then(|r| r.last_read.clone()) {
            ledger_adjust(&home, words, &day, words.words(book, chapter), -1)?;
        }
    }
    list.retain(|r| r.chapter != chapter);
    write_book(&home, book, &list)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus;

    const NOW: &str = "2026-07-28T12:00:00Z";

    fn verse(b: &str, c: u16, v: u16, words: usize) -> String {
        let toks: Vec<String> = (0..words).map(|i| format!(r#"["","w{i}","",[],0]"#)).collect();
        format!(r#"{{"b":"{b}","c":{c},"v":{v},"t":[{}]}}"#, toks.join(","))
    }

    fn toy() -> Corpus {
        let mut lines = vec![serde_json::to_string(&corpus::corpus_header(canon::TOKENIZATION_VERSION, 8)).unwrap()];
        for v in 1..=5 {
            lines.push(verse("Gen", 1, v, 2));
        }
        for v in 1..=2 {
            lines.push(verse("Gen", 2, v, 10));
        }
        lines.push(verse("Gen", 3, 1, 5));
        corpus::from_str(&lines.join("\n")).unwrap()
    }

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("plumbline-reading-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn counts_words_per_chapter_and_cumulatively() {
        let c = toy();
        let w = ChapterWords::build(&c);
        assert_eq!(w.words("Gen", 1), 10);
        assert_eq!(w.words("Gen", 2), 20);
        assert_eq!(w.words("Gen", 3), 5);
        assert_eq!(w.chapters("Gen"), 3);
        assert_eq!(w.book_words("Gen"), 35);
        assert_eq!(cumulative_words(&c, "Gen", 1), vec![(1, 2), (2, 4), (3, 6), (4, 8), (5, 10)]);
        assert_eq!(words_through(&c, "Gen", 1, 99), 10);
        assert_eq!(words_through(&c, "Gen", 1, 0), 0);
        assert_eq!(words_through(&c, "Gen", 1, 3), 6);
    }

    #[test]
    fn scrolling_without_time_credits_nothing() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let home = scratch("scroll-only");
        let r = record(&home, &c, &w, "Gen", 1, 5, 0.0, NOW, FILE_WORDS_PER_MINUTE).unwrap();
        assert_eq!(r.pct, 0.0, "flipping through must credit nothing");
        assert!(!r.completed);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn time_without_scrolling_credits_only_what_was_reached() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let home = scratch("dwell-only");
        let r = record(&home, &c, &w, "Gen", 1, 1, 3600.0, NOW, FILE_WORDS_PER_MINUTE).unwrap();
        assert!((r.pct - 0.2).abs() < 1e-6, "capped by how far you got, got {}", r.pct);
        assert!(!r.completed);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn reading_through_completes_generously_and_snaps() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let home = scratch("complete");
        let r = record(&home, &c, &w, "Gen", 1, 4, 60.0, NOW, FILE_WORDS_PER_MINUTE).unwrap();
        assert!((r.pct - 0.8).abs() < 1e-6);
        assert!(!r.completed, "80% is short of the bar");
        let r = record(&home, &c, &w, "Gen", 1, 5, 1.0, NOW, FILE_WORDS_PER_MINUTE).unwrap();
        assert!(r.completed);
        assert_eq!(r.pct, 1.0);
        assert_eq!(r.last_read.as_deref(), Some("2026-07-28"));

        let (store, errs) = load(&home);
        assert!(errs.is_empty(), "{errs:?}");
        let rec = &store["Gen"][0];
        assert_eq!((rec.reached, rec.dwell), (0, 0.0));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn the_snap_is_generous_about_time_not_about_scroll() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let home = scratch("generous");
        let r = record(&home, &c, &w, "Gen", 1, 5, seconds_for_words(9), NOW, FILE_WORDS_PER_MINUTE).unwrap();
        assert!(r.completed, "clearing COMPLETE_AT at the bottom is a full read");
        assert_eq!(r.pct, 1.0);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn time_enough_is_not_a_read_without_the_bottom_of_the_chapter() {
        let lines = [
            serde_json::to_string(&corpus::corpus_header(canon::TOKENIZATION_VERSION, 3)).unwrap(),
            verse("Gen", 1, 1, 17),
            verse("Gen", 1, 2, 2),
            verse("Gen", 1, 3, 1),
        ];
        let c = corpus::from_str(&lines.join("\n")).unwrap();
        let w = ChapterWords::build(&c);
        let home = scratch("no-bottom");

        let r = record(&home, &c, &w, "Gen", 1, 2, 3600.0, NOW, FILE_WORDS_PER_MINUTE).unwrap();
        assert!(!r.completed, "the last verse was never reached");
        assert!((r.pct - 0.95).abs() < 1e-6, "still an honest partial, got {}", r.pct);

        let r = record(&home, &c, &w, "Gen", 1, 3, 0.0, NOW, FILE_WORDS_PER_MINUTE).unwrap();
        assert!(r.completed, "reaching the bottom completes the banked pass");
        assert_eq!(r.pct, 1.0);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_fast_read_of_a_short_chapter_is_a_read() {
        let lines = [
            serde_json::to_string(&corpus::corpus_header(canon::TOKENIZATION_VERSION, 5)).unwrap(),
            verse("Gen", 1, 1, 59),
            verse("Gen", 1, 2, 59),
            verse("Gen", 1, 3, 59),
            verse("Gen", 1, 4, 59),
            verse("Gen", 1, 5, 59),
        ];
        let c = corpus::from_str(&lines.join("\n")).unwrap();
        let w = ChapterWords::build(&c);
        let home = scratch("fast-read");
        let wall = 295.0 * 60.0 / 600.0;
        let r = record(&home, &c, &w, "Gen", 1, 5, wall, NOW, FILE_WORDS_PER_MINUTE).unwrap();
        assert!(r.completed, "a 600 wpm read that reached the end is a read, got pct {}", r.pct);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn dwell_accumulates_across_calls() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let home = scratch("accumulate");
        let third = seconds_for_words(20) / 3.0;
        for (reached, secs) in [(1u16, third), (2, third)] {
            let r = record(&home, &c, &w, "Gen", 2, reached, secs, NOW, FILE_WORDS_PER_MINUTE).unwrap();
            assert!(!r.completed, "two thirds of the words is short of the bar");
        }
        let (store, _) = load(&home);
        let rec = &store["Gen"][0];
        assert!((rec.dwell - third * 2.0).abs() < 1e-3, "seconds carry over between calls");
        assert_eq!(rec.reached, 2);
        let r = record(&home, &c, &w, "Gen", 2, 2, third, NOW, FILE_WORDS_PER_MINUTE).unwrap();
        assert!(r.completed);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn scrolling_back_up_does_not_surrender_ground() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let home = scratch("high-water");
        let sip = seconds_for_words(2);
        let a = record(&home, &c, &w, "Gen", 1, 5, sip, NOW, FILE_WORDS_PER_MINUTE).unwrap();
        let b = record(&home, &c, &w, "Gen", 1, 1, sip, NOW, FILE_WORDS_PER_MINUTE).unwrap();
        assert!(!a.completed && !b.completed, "the pass must stay open for this to mean anything");
        let (store, _) = load(&home);
        assert_eq!(store["Gen"][0].reached, 5, "scrolling back up keeps the ground gained");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_chapter_you_just_read_is_quiet_even_when_it_did_not_complete() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let home = scratch("just-read");

        let r = record(&home, &c, &w, "Gen", 2, 1, seconds_for_words(10), NOW, FILE_WORDS_PER_MINUTE).unwrap();
        assert!(!r.completed, "half of Gen 2 is short of the bar");
        let (store, _) = load(&home);
        let ch = &book_chapters(&c, &w, &store, "Gen", NOW)[1];
        assert_eq!(ch.heat.standing, Standing::Partial);
        assert!(ch.heat.pct > 0.0 && ch.heat.pct < 1.0);
        assert_eq!(ch.heat.glow, 0.0, "just read, so the map says nothing about it");

        let later = "2027-07-28T12:00:00Z";
        let ch = &book_chapters(&c, &w, &store, "Gen", later)[1];
        assert_eq!(ch.heat.standing, Standing::Partial);
        let expected = 1.0 - ch.heat.pct;
        assert!(
            (ch.heat.glow - expected).abs() < 1e-6,
            "a long-abandoned partial glows by what is left: want {expected}, got {}",
            ch.heat.glow,
        );

        let ch1 = &book_chapters(&c, &w, &store, "Gen", NOW)[2];
        assert_eq!(ch1.heat.standing, Standing::Unread);
        assert_eq!(ch1.heat.glow, 1.0);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_pass_from_before_touched_existed_is_treated_as_recent() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let mut store = Store::new();
        store.insert("Gen".into(), vec![ChapterReading { chapter: 1, reached: 4, dwell: 600.0, ..Default::default() }]);
        let ch = &book_chapters(&c, &w, &store, "Gen", NOW)[0];
        assert_eq!(ch.heat.standing, Standing::Partial);
        assert_eq!(ch.heat.glow, 0.0, "an undated pass is read as recent, not as never");

        store.insert("Gen".into(), vec![ChapterReading { chapter: 1, ..Default::default() }]);
        let ch = &book_chapters(&c, &w, &store, "Gen", NOW)[0];
        assert_eq!(ch.heat.standing, Standing::Unread);
        assert_eq!(ch.heat.glow, 1.0);
    }

    #[test]
    fn a_completed_chapter_dipped_into_again_goes_quiet() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let mut store = Store::new();
        store.insert(
            "Gen".into(),
            vec![ChapterReading { chapter: 1, last_read: Some("2025-07-28".into()), ..Default::default() }],
        );
        assert_eq!(book_chapters(&c, &w, &store, "Gen", NOW)[0].heat.glow, 1.0);

        store.get_mut("Gen").unwrap()[0].touched = Some("2026-07-28".into());
        let ch = &book_chapters(&c, &w, &store, "Gen", NOW)[0];
        assert_eq!(ch.heat.standing, Standing::Read, "a dip does not undo a full read");
        assert_eq!(ch.heat.glow, 0.0);
        assert_eq!(ch.heat.days, Some(365), "`days` still reports the last full read");
    }

    #[test]
    fn glow_is_flat_then_ramps_to_full_at_a_year() {
        assert_eq!(glow_for_days(0), 0.0);
        assert_eq!(glow_for_days(FRESH_DAYS), 0.0, "a month is still fresh");
        assert_eq!(glow_for_days(STALE_DAYS), 1.0);
        assert_eq!(glow_for_days(10_000), 1.0, "clamped");
        let mid = glow_for_days((FRESH_DAYS + STALE_DAYS) / 2);
        assert!((mid - 0.5).abs() < 0.01, "halfway is half glow, got {mid}");
        let mut prev = -1.0;
        for d in 0..400 {
            let g = glow_for_days(d);
            assert!(g >= prev, "glow must never fall as days rise");
            prev = g;
        }
    }

    #[test]
    fn unread_chapters_glow_at_once_and_dim_as_they_fill() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let store = Store::new();
        for now in ["2026-07-28T12:00:00Z", "2030-01-01T00:00:00Z"] {
            let fresh = book_chapters(&c, &w, &store, "Gen", now);
            assert!(fresh.iter().all(|ch| ch.heat.standing == Standing::Unread));
            assert!(fresh.iter().all(|ch| ch.heat.glow == 1.0), "unread glows at once, at {now}");
            assert!(fresh.iter().all(|ch| ch.heat.days.is_none()), "never read has no last-read day");
        }

        let mut part = Store::new();
        part.insert(
            "Gen".into(),
            vec![ChapterReading {
                chapter: 1,
                reached: 4,
                dwell: 600.0,
                last_read: None,
                touched: Some("2020-01-01".into()),
                ..Default::default()
            }],
        );
        let ch = &book_chapters(&c, &w, &part, "Gen", NOW)[0];
        assert_eq!(ch.heat.standing, Standing::Partial);
        assert!((ch.heat.pct - 0.8).abs() < 1e-6, "got {}", ch.heat.pct);
        assert!((ch.heat.glow - 0.2).abs() < 1e-6, "glow tracks what is left, got {}", ch.heat.glow);
    }

    #[test]
    fn a_read_chapter_is_quiet_then_glows_again() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let mut store = Store::new();
        store.insert(
            "Gen".into(),
            vec![ChapterReading { chapter: 1, last_read: Some("2026-07-01".into()), ..Default::default() }],
        );
        let ch = &book_chapters(&c, &w, &store, "Gen", NOW)[0];
        assert_eq!(ch.heat.standing, Standing::Read);
        assert_eq!(ch.heat.pct, 1.0);
        assert_eq!(ch.heat.days, Some(27));
        assert_eq!(ch.heat.glow, 0.0, "read last month, so quiet");
        let ch = &book_chapters(&c, &w, &store, "Gen", "2027-07-28T12:00:00Z")[0];
        assert_eq!(ch.heat.glow, 1.0);
        assert_eq!(ch.heat.standing, Standing::Read);
    }

    #[test]
    fn chapters_sum_to_the_book_by_words() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let mut store = Store::new();
        store.insert(
            "Gen".into(),
            vec![ChapterReading { chapter: 2, last_read: Some("2026-07-20".into()), ..Default::default() }],
        );
        let gen = books(&c, &w, &store, NOW).into_iter().find(|b| b.book == "Gen").unwrap();
        assert_eq!(gen.words, 35);
        assert_eq!(gen.read, 1);
        assert_eq!(gen.chapters, 3);
        assert!((gen.heat.pct - 20.0 / 35.0).abs() < 1e-6, "word-weighted, got {}", gen.heat.pct);
        assert_eq!(gen.heat.standing, Standing::Partial);
        assert_eq!(gen.heat.days, Some(8), "most recent read in the book");
        let all = books(&c, &w, &Store::new(), NOW);
        assert_eq!(all.len(), 66);
        assert_eq!(all[0].book, "Gen");
        assert_eq!(all[65].book, "Rev");
    }

    #[test]
    fn a_fully_read_book_reads_as_read() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let mut store = Store::new();
        store.insert(
            "Gen".into(),
            (1..=3)
                .map(|ch| ChapterReading { chapter: ch, last_read: Some("2026-07-20".into()), ..Default::default() })
                .collect(),
        );
        let gen = books(&c, &w, &store, NOW).into_iter().find(|b| b.book == "Gen").unwrap();
        assert_eq!(gen.heat.standing, Standing::Read);
        assert!((gen.heat.pct - 1.0).abs() < 1e-6);
        assert_eq!(gen.read, 3);
    }

    #[test]
    fn every_full_pass_is_counted_and_a_pass_from_before_counting_is_one() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let home = scratch("count");
        for _ in 0..2 {
            assert!(record(&home, &c, &w, "Gen", 3, 1, 60.0, NOW, FILE_WORDS_PER_MINUTE).unwrap().completed);
        }
        record(&home, &c, &w, "Gen", 3, 1, 0.1, NOW, FILE_WORDS_PER_MINUTE).unwrap();
        mark_read(&home, "Gen", 3, "2026-05-04").unwrap();
        mark_read(&home, "Gen", 3, "2026-05-04").unwrap();
        let (store, _) = load(&home);
        assert_eq!(
            book_chapters(&c, &w, &store, "Gen", NOW)[2].reads,
            3,
            "two read, one marked, the second mark a repeat tap"
        );

        let old: ChapterReading = serde_json::from_str(r#"{"c":1,"lastRead":"2025-01-01"}"#).unwrap();
        assert_eq!(old.times_read(), 1);
        assert_eq!(ChapterReading::default().times_read(), 0);
        assert!(!serde_json::to_string(&old).unwrap().contains("reads"));
        let twice = ChapterReading { reads: 2, ..old };
        assert!(serde_json::to_string(&twice).unwrap().contains(r#""reads":2"#));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_section_has_been_read_as_often_as_its_least_read_chapter() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let mut store = Store::new();
        let ch = |chapter, reads| ChapterReading {
            chapter,
            reads,
            last_read: Some("2026-07-20".into()),
            ..Default::default()
        };
        store.insert("Gen".into(), vec![ch(1, 5), ch(2, 2), ch(3, 2)]);
        let all = sections(&w, &store);
        let law = all.iter().find(|s| s.id == "law").unwrap();
        assert_eq!((law.chapters, law.reads, law.ahead), (3, 2, 1), "Gen 1 read five times does not lift Genesis");
        assert_eq!(all[0].id, "bible");
        assert_eq!(all[0].reads, 2);
        let gen = books(&c, &w, &store, NOW).into_iter().find(|b| b.book == "Gen").unwrap();
        assert_eq!((gen.reads, gen.ahead), (2, 1));
        assert_eq!(law.books, ["Gen", "Exod", "Lev", "Num", "Deut"]);
        let ps = all.iter().find(|s| s.id == "psalms").unwrap();
        assert_eq!((ps.chapters, ps.reads), (0, 0));
        store.get_mut("Gen").unwrap().pop();
        assert_eq!(sections(&w, &store)[0].reads, 0);
    }

    #[test]
    fn the_sections_hold_the_books_they_are_named_for() {
        let ids: Vec<&str> = canon::book_ids().collect();
        let books_of = |id: &str| -> Vec<&str> {
            let (_, _, ranges) = SECTIONS.iter().find(|s| s.0 == id).unwrap();
            ranges.iter().flat_map(|&(lo, hi)| ids[lo..=hi].iter().copied()).collect()
        };
        assert_eq!(books_of("bible").len(), 66);
        assert_eq!(books_of("law"), ["Gen", "Exod", "Lev", "Num", "Deut"]);
        assert_eq!(books_of("history").first(), Some(&"Josh"));
        assert_eq!(books_of("history").last(), Some(&"Esth"));
        assert_eq!(books_of("psalms"), ["Ps"]);
        assert_eq!(books_of("wisdom"), ["Job", "Prov", "Eccl", "Song"]);
        assert_eq!(books_of("prophets").first(), Some(&"Isa"));
        assert_eq!(books_of("prophets").last(), Some(&"Mal"));
        assert_eq!(books_of("gospelsActs"), ["Matt", "Mark", "Luke", "John", "Acts"]);
        assert_eq!(books_of("lettersRevelation").first(), Some(&"Rom"));
        assert_eq!(books_of("lettersRevelation").last(), Some(&"Rev"));
        assert_eq!(books_of("prophecy"), ["Dan", "Rev"]);
        for (testament, parts) in [
            ("ot", ["law", "history", "psalms", "wisdom", "prophets"].as_slice()),
            ("nt", &["gospelsActs", "lettersRevelation"]),
        ] {
            let mut joined: Vec<&str> = parts.iter().flat_map(|p| books_of(p)).collect();
            joined.sort_by_key(|b| canon::book_order(b));
            assert_eq!(joined, books_of(testament), "{testament}");
        }
        for (id, ..) in SECTIONS {
            assert!(!section_name(id).starts_with("reading."), "{id} has no name");
        }
    }

    #[test]
    fn manual_mark_gives_full_credit_and_forget_undoes_it() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let home = scratch("manual");
        mark_read(&home, "Gen", 3, "2026-05-04T00:00:00Z").unwrap();
        let (store, errs) = load(&home);
        assert!(errs.is_empty(), "{errs:?}");
        let ch = &book_chapters(&c, &w, &store, "Gen", NOW)[2];
        assert_eq!(ch.heat.standing, Standing::Read);
        assert_eq!(ch.heat.pct, 1.0);
        assert_eq!(ch.heat.last_read.as_deref(), Some("2026-05-04"), "day only, no clock");

        record(&home, &c, &w, "Gen", 1, 2, 1.0, NOW, FILE_WORDS_PER_MINUTE).unwrap();
        mark_read(&home, "Gen", 1, "2026-06-01").unwrap();
        let (store, _) = load(&home);
        let rec = store["Gen"].iter().find(|r| r.chapter == 1).unwrap();
        assert_eq!((rec.reached, rec.dwell), (0, 0.0));

        forget(&home, "Gen", 1).unwrap();
        let (store, _) = load(&home);
        assert!(store["Gen"].iter().all(|r| r.chapter != 1));
        let ch = &book_chapters(&c, &w, &store, "Gen", NOW)[0];
        assert_eq!(ch.heat.standing, Standing::Unread);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn emptying_a_book_removes_its_file() {
        let home = scratch("empty");
        mark_read(&home, "Gen", 1, "2026-05-04").unwrap();
        assert!(book_file(&home, "Gen").exists());
        forget(&home, "Gen", 1).unwrap();
        assert!(!book_file(&home, "Gen").exists(), "no husk left behind");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn since_is_written_once_and_then_honoured() {
        let home = scratch("since");
        assert_eq!(since(&home), None);
        let first = ensure_since(&home, "2026-03-09T22:00:00Z").unwrap();
        assert_eq!(first, "2026-03-09");
        let again = ensure_since(&home, NOW).unwrap();
        assert_eq!(again, "2026-03-09");
        assert_eq!(since(&home).as_deref(), Some("2026-03-09"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_foreign_or_broken_file_is_skipped_not_fatal() {
        let home = scratch("junk");
        mark_read(&home, "Gen", 1, "2026-05-04").unwrap();
        crate::store::write_atomic(reading_dir(&home).join("exod.json"), "{ not json").unwrap();
        crate::store::write_atomic(
            reading_dir(&home).join("lev.json"),
            r#"{"format":"something-else","book":"Lev","chapters":[]}"#,
        )
        .unwrap();
        crate::store::write_atomic(
            reading_dir(&home).join("nope.json"),
            &format!(r#"{{"format":"{FORMAT}","book":"Nope","chapters":[]}}"#),
        )
        .unwrap();
        let (store, errors) = load(&home);
        assert!(store.contains_key("Gen"), "the good file still loads");
        assert_eq!(errors.len(), 3, "each bad file reported: {errors:?}");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_file_we_cannot_read_is_never_overwritten() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let home = scratch("no-clobber");
        let path = book_file(&home, "Gen");

        let future = r#"{"format":"plumbline-reading-v9","book":"Gen","chapters":[{"c":1,"lastRead":"2019-01-01"}]}"#;
        for content in ["{ not json".to_string(), future.to_string()] {
            crate::store::write_atomic(&path, &content).unwrap();
            assert!(load_book(&home, "Gen").is_err(), "must not read as no history: {content}");

            let refusals = [
                record(&home, &c, &w, "Gen", 1, 5, 60.0, NOW, FILE_WORDS_PER_MINUTE).err(),
                mark_read(&home, "Gen", 1, "2026-05-04").err(),
                forget(&home, "Gen", 1).err(),
            ];
            for e in refusals {
                let msg = e.map(|e| e.to_string()).unwrap_or_default();
                assert!(msg.contains("refusing to overwrite"), "want a refusal, got {msg:?}");
            }
            assert_eq!(
                std::fs::read_to_string(&path).unwrap_or_default(),
                content,
                "the bytes on disk must be exactly as the reader left them",
            );
        }

        std::fs::remove_file(&path).unwrap();
        assert!(load_book(&home, "Gen").unwrap().is_empty());
        mark_read(&home, "Gen", 1, "2026-05-04").unwrap();
        assert_eq!(load_book(&home, "Gen").unwrap().len(), 1);

        for content in [format!(r#"{{"format":"{FORMAT}","book":"Gen","chapters":[]}}"#), String::new()] {
            crate::store::write_atomic(&path, &content).unwrap();
            assert!(load_book(&home, "Gen").unwrap().is_empty(), "empty: {content:?}");
            mark_read(&home, "Gen", 3, "2026-05-04").unwrap();
            assert_eq!(load_book(&home, "Gen").unwrap().len(), 1);
        }

        for content in ["not json at all", r#"{"format":"plumbline-reading-v9","since":"2019-01-01"}"#] {
            crate::store::write_atomic(since_file(&home), content).unwrap();
            assert_eq!(since(&home), None, "unusable: {content}");
            let msg = ensure_since(&home, NOW).err().map(|e| e.to_string()).unwrap_or_default();
            assert!(msg.contains("refusing to overwrite"), "want a refusal, got {msg:?}");
            assert_eq!(std::fs::read_to_string(since_file(&home)).unwrap(), content);
        }
        std::fs::remove_file(since_file(&home)).unwrap();
        assert_eq!(ensure_since(&home, NOW).unwrap(), "2026-07-28", "absent still writes the anchor");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn the_stored_shape_is_the_documented_one() {
        let home = scratch("shape");
        mark_read(&home, "Gen", 2, "2026-05-04").unwrap();
        let raw = std::fs::read_to_string(book_file(&home, "Gen")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(v["format"], FORMAT);
        assert_eq!(v["book"], "Gen");
        assert_eq!(v["chapters"][0]["c"], 2);
        assert_eq!(v["chapters"][0]["lastRead"], "2026-05-04");
        assert!(v["chapters"][0].get("reached").is_none() || v["chapters"][0]["reached"] == 0);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_book_file_keeps_the_keys_of_a_later_build() {
        let home = scratch("forward");
        let path = book_file(&home, "Gen");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            r#"{"format":"plumbline-reading-v1","book":"Gen",
                "chapters":[
                  {"c":1,"reached":0,"dwell":0.0,"lastRead":"2026-05-04","touched":"2026-05-04",
                   "passes":3,"aloud":{"minutes":4},"plans":["chronological"]},
                  {"c":2,"reached":0,"dwell":0.0}
                ],
                "plan":"chronological","streak":{"days":9},"devices":["phone","laptop"]}"#,
        )
        .unwrap();

        mark_read(&home, "Gen", 2, "2026-07-28").unwrap();
        let back: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(back["chapters"][1]["lastRead"], "2026-07-28", "the mark itself must land");
        assert_eq!(back["plan"], "chronological", "an unknown scalar was stripped");
        assert_eq!(back["streak"], serde_json::json!({"days":9}), "an unknown object was stripped");
        assert_eq!(back["devices"], serde_json::json!(["phone", "laptop"]), "an unknown array was stripped");
        assert_eq!(back["chapters"][0]["passes"], 3, "a chapter's unknown scalar was stripped");
        assert_eq!(
            back["chapters"][0]["aloud"],
            serde_json::json!({"minutes":4}),
            "a chapter's unknown object was stripped"
        );
        assert_eq!(
            back["chapters"][0]["plans"],
            serde_json::json!(["chronological"]),
            "a chapter's unknown array was stripped"
        );

        std::fs::write(
            since_file(&home),
            r#"{"format":"plumbline-reading-v1","since":"2026-01-01","timezone":"Africa/Johannesburg"}"#,
        )
        .unwrap();
        assert_eq!(ensure_since(&home, NOW).unwrap(), "2026-01-01");
        let back: Value = serde_json::from_str(&std::fs::read_to_string(since_file(&home)).unwrap()).unwrap();
        assert_eq!(back["timezone"], "Africa/Johannesburg");

        let _ = std::fs::remove_dir_all(&home);
    }

    fn seconds(t: &mut DwellTracker, book: &str, chapter: u16, reached: u16, n: usize) -> Vec<DwellReport> {
        (0..n).filter_map(|_| t.tick(Some((book, chapter)), reached, false, 1.0)).collect()
    }

    #[test]
    fn flipping_through_a_book_credits_nothing() {
        let mut t = DwellTracker::default();
        for c in 1..=10u16 {
            assert!(seconds(&mut t, "Ps", c, 1, 2).is_empty());
        }
        assert_eq!(t.stop(), None, "a flip-through must bank no tail either");
    }

    #[test]
    fn dwell_is_reported_on_the_cores_cadence() {
        let mut t = DwellTracker::default();
        let tick = TICK_SECONDS as usize;
        let out = seconds(&mut t, "Gen", 1, 12, 1 + tick);
        assert_eq!(out.len(), 1, "exactly one report per {TICK_SECONDS}s of credited reading");
        assert_eq!(
            out[0],
            DwellReport {
                book: "Gen".into(),
                chapter: 1,
                reached: 12,
                seconds: TICK_SECONDS,
                spans: vec![Span { first: 0, last: 12, seconds: TICK_SECONDS }],
            }
        );
        assert!(seconds(&mut t, "Gen", 1, 12, tick - 1).is_empty());
    }

    #[test]
    fn a_phone_left_on_a_table_stops_reading() {
        let mut t = DwellTracker::default();
        let n = IDLE_SECONDS as usize + 10 * TICK_SECONDS as usize;
        let mut credited: f32 = seconds(&mut t, "Lev", 11, 4, n).iter().map(|r| r.seconds).sum();
        credited += t.stop().map_or(0.0, |r| r.seconds);
        assert!(credited <= IDLE_SECONDS, "{n}s of staring credited {credited}s");
        assert!(credited > IDLE_SECONDS - GRACE_SECONDS - 2.0, "the reader really was there at first");
    }

    #[test]
    fn a_touch_starts_the_clock_again_without_leaving_the_chapter() {
        let mut t = DwellTracker::default();
        let tick = TICK_SECONDS as usize;
        let banked: f32 =
            seconds(&mut t, "Lev", 11, 4, IDLE_SECONDS as usize + 4 * tick).iter().map(|r| r.seconds).sum();
        assert!(banked > 0.0, "the reader really was there at first");
        assert!(seconds(&mut t, "Lev", 11, 4, 2 * tick).is_empty());
        t.tick(Some(("Lev", 11)), 4, true, 1.0);
        assert_eq!(seconds(&mut t, "Lev", 11, 4, tick).len(), 1, "a touch must start the clock again");
    }

    #[test]
    fn seconds_are_credited_to_the_chapter_that_earned_them() {
        let mut t = DwellTracker::default();
        seconds(&mut t, "Gen", 1, 5, 13);
        let out = t.tick(Some(("Gen", 2)), 40, false, 1.0).expect("the tail of Gen 1");
        assert_eq!(out.book, "Gen");
        assert_eq!(out.chapter, 1);
        assert_eq!(out.reached, 5, "Gen 1 must not be credited with how far Gen 2 got");
        assert_eq!(out.seconds, 12.0);

        let mut t = DwellTracker::default();
        seconds(&mut t, "Gen", 1, 12, 8);
        seconds(&mut t, "Gen", 1, 3, 4);
        let back = t.stop().expect("the tail");
        assert_eq!(back.reached, 12, "scrolling back up surrendered ground already covered");
    }

    #[test]
    fn coming_back_serves_the_grace_window_again() {
        let mut t = DwellTracker::default();
        seconds(&mut t, "Gen", 1, 5, 13);
        assert!(t.stop().is_some(), "the tail is banked on the way out");
        assert!(seconds(&mut t, "Gen", 1, 5, 3).is_empty());
        assert_eq!(t.stop(), None, "a bounce credits nothing");
    }

    #[test]
    fn a_pass_that_survives_grace_is_credited_the_graced_seconds() {
        let mut t = DwellTracker::default();
        seconds(&mut t, "Gen", 1, 5, 11);
        let out = t.stop().expect("ten real seconds");
        assert_eq!(out.seconds, 10.0, "all ten seconds count, not ten minus the window");
        seconds(&mut t, "Gen", 1, 5, 11);
        let out = t.stop().expect("the second stay");
        assert_eq!(out.seconds, 10.0, "an interruption must not tax the pass");
    }

    #[test]
    fn the_tail_of_a_session_is_banked_not_lost() {
        let mut t = DwellTracker::default();
        seconds(&mut t, "John", 3, 16, 8);
        let out = t.stop().expect("seven credited seconds must survive being stopped");
        assert_eq!((out.book.as_str(), out.chapter, out.seconds), ("John", 3, 7.0));
        assert_eq!(t.stop(), None, "and only once");
    }

    #[test]
    fn a_late_sample_cannot_credit_an_hour() {
        let mut t = DwellTracker::default();
        t.tick(Some(("Gen", 1)), 1, true, MAX_STEP_SECONDS);
        t.tick(Some(("Gen", 1)), 1, true, MAX_STEP_SECONDS);
        assert_eq!(
            t.tick(Some(("Gen", 1)), 1, true, TICK_SECONDS * 2.0),
            None,
            "one sample can never carry a whole tick's worth",
        );
        assert_eq!(t.tick(Some(("Gen", 1)), 1, true, 3600.0), None);
        let tail = t.stop().expect("what it did carry").seconds;
        assert!(tail <= 4.0 * MAX_STEP_SECONDS, "two absurd samples banked {tail}s");
    }

    #[test]
    fn a_nan_sample_neither_credits_nor_poisons() {
        let mut t = DwellTracker::default();
        t.tick(Some(("Gen", 1)), 1, true, 1.0);
        assert_eq!(t.tick(Some(("Gen", 1)), 1, true, f32::NAN), None);
        let out = seconds(&mut t, "Gen", 1, 1, GRACE_SECONDS as usize + TICK_SECONDS as usize);
        assert_eq!(out.len(), 1, "reading after a bad sample still counts");
    }

    #[test]
    fn nothing_on_screen_accrues_nothing() {
        let mut t = DwellTracker::default();
        for _ in 0..600 {
            assert_eq!(t.tick(None, 0, true, 1.0), None);
        }
    }

    #[test]
    fn a_book_file_with_no_unknown_keys_is_written_exactly_as_before() {
        let home = scratch("golden");
        mark_read(&home, "Gen", 1, "2026-01-01").unwrap();
        assert_eq!(
            std::fs::read_to_string(book_file(&home, "Gen")).unwrap(),
            r#"{
  "format": "plumbline-reading-v1",
  "book": "Gen",
  "chapters": [
    {
      "c": 1,
      "reached": 0,
      "dwell": 0.0,
      "lastRead": "2026-01-01",
      "touched": "2026-01-01"
    }
  ]
}
"#
        );
        let _ = std::fs::remove_dir_all(&home);
    }
    #[test]
    fn the_ledger_backfills_once_then_counts_every_pass_and_forgets_a_mistake() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let home = scratch("ledger");
        mark_read(&home, "Gen", 1, "2026-01-10").unwrap();
        mark_read(&home, "Gen", 2, "2026-01-10").unwrap();
        assert!(matches!(read_ledger(&home), LedgerFile::Absent));
        let implied = ledger(&home, &w);
        assert_eq!(implied["2026-01-10"], DayCount { words: 30, chapters: 2 });

        mark_read_counted(&home, &w, "Gen", 3, "2026-01-11").unwrap();
        let l = match read_ledger(&home) {
            LedgerFile::Read(l) => l,
            _ => panic!("ledger written"),
        };
        assert_eq!(l["2026-01-10"], DayCount { words: 30, chapters: 2 });
        assert_eq!(l["2026-01-11"], DayCount { words: 5, chapters: 1 });

        mark_read_counted(&home, &w, "Gen", 1, "2026-01-12").unwrap();
        mark_read_counted(&home, &w, "Gen", 1, "2026-01-12").unwrap();
        let l = ledger(&home, &w);
        assert_eq!(l["2026-01-12"], DayCount { words: 10, chapters: 1 });
        assert_eq!(l["2026-01-10"], DayCount { words: 30, chapters: 2 }, "the earlier read of Gen 1 stays");

        record(&home, &c, &w, "Gen", 3, 1, 60.0, "2026-01-13T09:00:00Z", FILE_WORDS_PER_MINUTE).unwrap();
        assert_eq!(ledger(&home, &w)["2026-01-13"], DayCount { words: 5, chapters: 1 });

        forget_counted(&home, &w, "Gen", 1).unwrap();
        let l = ledger(&home, &w);
        assert!(!l.contains_key("2026-01-12"), "an emptied day is dropped: {l:?}");
        assert_eq!(l["2026-01-10"], DayCount { words: 30, chapters: 2 });

        let p = pace(&l, "2026-01-16T12:00:00Z", None).unwrap();
        let by = |id: &str| p.windows.iter().find(|x| x.id == id).unwrap().clone();
        let week = by("week");
        assert_eq!((week.days, week.words, week.chapters), (7, 40, 4));
        assert_eq!((by("day").days, by("day").words, by("day").chapters), (1, 0, 0));
        let on_13th = pace(&l, "2026-01-13T12:00:00Z", None).unwrap();
        let today = on_13th.windows.iter().find(|x| x.id == "day").unwrap();
        assert_eq!((today.words, today.chapters), (5, 1));
        assert_eq!(by("month").days, 30);
        assert_eq!(by("month").words, 40);
        let all = by("all");
        assert_eq!((all.days, all.words, all.chapters), (7, 40, 4), "the first day on the ledger is the 10th");
        assert!((all.words_per_day - 40.0 / 7.0).abs() < 1e-9);
        let since = |day: &str| pace(&l, "2026-01-16T12:00:00Z", Some(day)).unwrap().windows[4].clone();
        assert_eq!((since("2026-01-01").days, since("2026-01-01").words), (16, 40));
        assert!((since("2026-01-01").words_per_day - 40.0 / 16.0).abs() < 1e-9);
        assert_eq!(since("2026-01-14").days, 7);
        let p = pace(&l, "2026-01-20T12:00:00Z", Some("2026-01-01")).unwrap();
        let prev = |id: &str| {
            let w = p.windows.iter().find(|x| x.id == id).unwrap();
            (w.words, w.prev_days, w.prev_words, w.prev_chapters)
        };
        assert_eq!(prev("week"), (0, 7, 40, 4));
        assert_eq!(p.recent, [0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(pace(&l, "2026-01-16T12:00:00Z", None).unwrap().recent, [1, 1, 0, 1, 0, 0, 0]);
        assert_eq!(prev("day"), (0, 7, 5, 1));
        assert_eq!(prev("month"), (40, 0, 0, 0));
        assert_eq!(prev("all"), (40, 0, 0, 0));
        assert_eq!(pace(&l, "2026-01-20T12:00:00Z", None).unwrap().windows[1].prev_days, 0);
        assert!(pace(&Ledger::new(), "2026-01-16T12:00:00Z", None).is_none());
        std::fs::write(ledger_path(&home), b"{not json").unwrap();
        mark_read_counted(&home, &w, "Gen", 2, "2026-01-20").unwrap();
        assert_eq!(std::fs::read(ledger_path(&home)).unwrap(), b"{not json");
        assert!(matches!(read_ledger(&home), LedgerFile::Damaged));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn forecast_measures_pace_from_the_first_read_and_projects_the_rest() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let home = scratch("forecast");
        assert_eq!(forecast(&w, &load(&home).0, NOW), None);

        mark_read(&home, "Gen", 1, "2026-07-20").unwrap();
        mark_read(&home, "Gen", 2, "2026-07-27T09:00:00Z").unwrap();
        let f = forecast(&w, &load(&home).0, NOW).unwrap();
        assert_eq!(f.start, "2026-07-20");
        assert_eq!(f.days, 9);
        assert_eq!((f.words_read, f.words_left), (30, 5));
        assert_eq!((f.chapters_read, f.chapters_left), (2, 1));
        assert_eq!(f.finish, "2026-07-30");

        let home2 = scratch("forecast-today");
        mark_read(&home2, "Gen", 1, NOW).unwrap();
        let f = forecast(&w, &load(&home2).0, NOW).unwrap();
        assert_eq!(f.days, 1);
        assert_eq!(f.finish, "2026-07-31");

        mark_read(&home, "Gen", 3, NOW).unwrap();
        assert_eq!(forecast(&w, &load(&home).0, NOW), None);
        let _ = std::fs::remove_dir_all(&home);
        let _ = std::fs::remove_dir_all(&home2);
    }

    #[test]
    fn the_forecast_follows_the_second_time_through() {
        let w = ChapterWords::build(&toy());
        let home = scratch("forecast-again");
        for ch in 1..=3 {
            mark_read(&home, "Gen", ch, "2026-01-01").unwrap();
        }
        mark_read(&home, "Gen", 1, "2026-07-20").unwrap();
        let f = forecast(&w, &load(&home).0, NOW).unwrap();
        assert_eq!((f.start.as_str(), f.chapters_read, f.chapters_left), ("2026-07-20", 1, 2));
        assert_eq!(f.finish, "2026-08-20");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn time_at_the_end_of_a_chapter_is_its_last_screen_read_and_no_more() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let home = scratch("last-screen");
        let hour = [Span { first: 4, last: 5, seconds: 3600.0 }];
        let r = record_spans(&home, &c, &w, "Gen", 1, &hour, NOW, FILE_WORDS_PER_MINUTE).unwrap();
        assert!((r.pct - 0.4).abs() < 1e-6, "verses 4 and 5 of five, got {}", r.pct);
        assert!(!r.completed, "the bottom was reached but the chapter was not read");
        let (store, _) = load(&home);
        assert_eq!(store["Gen"][0].per_verse, vec![0, 0, 0, 1000, 1000]);

        let rest = [Span { first: 1, last: 3, seconds: seconds_for_words(6) }];
        let r = record_spans(&home, &c, &w, "Gen", 1, &rest, NOW, FILE_WORDS_PER_MINUTE).unwrap();
        assert!(r.completed);
        let (store, _) = load(&home);
        assert!(store["Gen"][0].per_verse.is_empty(), "a finished pass keeps no verses");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_screen_is_read_from_its_top_and_a_part_verse_is_kept() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let home = scratch("part-verse");
        let r = record_spans(
            &home,
            &c,
            &w,
            "Gen",
            1,
            &[Span { first: 2, last: 4, seconds: seconds_for_words(3) }],
            NOW,
            FILE_WORDS_PER_MINUTE,
        )
        .unwrap();
        assert!((r.pct - 0.3).abs() < 1e-6, "got {}", r.pct);
        let (store, _) = load(&home);
        assert_eq!(store["Gen"][0].per_verse, vec![0, 1000, 500]);
        assert_eq!(store["Gen"][0].reached, 4, "the furthest verse on screen, as it always was");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_pass_reads_the_same_in_a_build_without_per_verse_seconds() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let home = scratch("older-build");
        let old = ChapterReading { chapter: 1, reached: 3, dwell: seconds_for_words(4), ..Default::default() };
        write_book(&home, "Gen", std::slice::from_ref(&old)).unwrap();
        assert!((pass_pct(&c, "Gen", &old, 10) - 0.4).abs() < 1e-6, "verses 1 and 2, as that build had it");

        let r = record_spans(
            &home,
            &c,
            &w,
            "Gen",
            1,
            &[Span { first: 4, last: 5, seconds: seconds_for_words(2) }],
            NOW,
            FILE_WORDS_PER_MINUTE,
        )
        .unwrap();
        assert!((r.pct - 0.6).abs() < 1e-6, "got {}", r.pct);
        let (store, _) = load(&home);
        let rec = &store["Gen"][0];
        assert_eq!(rec.per_verse, vec![1000, 1000, 0, 1000]);

        let by_the_old_rule =
            (words_through(&c, "Gen", 1, rec.reached) as f32).min(rec.dwell * FILE_WORDS_PER_MINUTE / 60.0) / 10.0;
        assert!((by_the_old_rule - 0.6).abs() < 1e-4, "got {by_the_old_rule}");

        let mut theirs = rec.clone();
        theirs.dwell += seconds_for_words(2);
        assert!((pass_pct(&c, "Gen", &theirs, 10) - 0.8).abs() < 1e-4, "verse 3, the first one short");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_screen_holding_two_chapters_is_read_from_the_upper_one_down() {
        let mut t = DwellTracker::default();
        let screen = [
            OnScreen { chapter: 1, first: 4, last: 5, need: 6.0 },
            OnScreen { chapter: 2, first: 1, last: 2, need: 20.0 },
        ];
        let mut out = Vec::new();
        for _ in 0..20 {
            out.extend(t.tick_screen(Some("Gen"), &screen, true, 1.0));
        }
        out.extend(t.stop());
        let got: Vec<(u16, f32, Vec<Span>)> = out.into_iter().map(|r| (r.chapter, r.seconds, r.spans)).collect();
        assert_eq!(
            got,
            vec![
                (1, 6.0, vec![Span { first: 4, last: 5, seconds: 6.0 }]),
                (2, 12.0, vec![Span { first: 1, last: 2, seconds: 12.0 }]),
            ]
        );
    }

    #[test]
    fn a_finished_chapter_takes_nothing_more_until_it_has_left_the_screen() {
        let mut t = DwellTracker::default();
        t.finish("Gen", 1);
        let both = [
            OnScreen { chapter: 1, first: 4, last: 5, need: 6.0 },
            OnScreen { chapter: 2, first: 1, last: 2, need: 20.0 },
        ];
        let mut out = Vec::new();
        for _ in 0..10 {
            out.extend(t.tick_screen(Some("Gen"), &both, true, 1.0));
        }
        out.extend(t.tick_screen(Some("Gen"), &both[..1], true, 1.0));
        assert_eq!(out.iter().map(|r| (r.chapter, r.seconds)).collect::<Vec<_>>(), vec![(2, 9.0)]);
        assert!(t.tick_screen(Some("Gen"), &both[..1], true, 1.0).is_none(), "its own tail is still what is shown");

        t.tick_screen(Some("Gen"), &both[1..], true, 1.0);
        let mut again = Vec::new();
        for _ in 0..6 {
            again.extend(t.tick_screen(Some("Gen"), &both[..1], true, 1.0));
        }
        again.extend(t.stop());
        assert_eq!(again.iter().map(|r| (r.chapter, r.seconds)).collect::<Vec<_>>(), vec![(1, 5.0)]);
    }

    #[test]
    fn the_screen_is_each_chapter_shown_with_the_time_its_verses_take() {
        let c = toy();
        assert_eq!(
            screen(&c, "Gen", 1, 4, 5, 0, 0, 300.0),
            vec![OnScreen { chapter: 1, first: 4, last: 5, need: f32::INFINITY }]
        );
        assert_eq!(
            screen(&c, "Gen", 1, 4, 5, 3, 1, 300.0),
            vec![
                OnScreen { chapter: 1, first: 4, last: 5, need: 0.8 },
                OnScreen { chapter: 2, first: 1, last: 2, need: 4.0 },
                OnScreen { chapter: 3, first: 1, last: 1, need: 1.0 },
            ]
        );
        assert_eq!(
            screen(&c, "Gen", 1, 5, 5, 2, 0, 600.0),
            vec![OnScreen { chapter: 1, first: 5, last: 5, need: 0.2 }],
            "a chapter with no whole verse shown is not on the screen"
        );
    }

    #[test]
    fn the_tracker_reports_seconds_by_what_was_on_screen() {
        let mut t = DwellTracker::default();
        let mut out = Vec::new();
        out.extend(t.tick_span(Some(("Gen", 1)), 1, 3, true, 1.0));
        for _ in 0..10 {
            out.extend(t.tick_span(Some(("Gen", 1)), 1, 3, true, 1.0));
        }
        for _ in 0..5 {
            out.extend(t.tick_span(Some(("Gen", 1)), 3, 5, true, 1.0));
        }
        out.extend(t.stop());
        assert_eq!(out.len(), 1);
        assert_eq!(
            out[0].spans,
            vec![Span { first: 1, last: 3, seconds: 10.0 }, Span { first: 3, last: 5, seconds: 5.0 }]
        );
        assert_eq!((out[0].reached, out[0].seconds), (5, 15.0));
    }

    const PSALM_ONE: [usize; 6] = [35, 18, 33, 12, 15, 17];

    fn psalm_one() -> Corpus {
        let mut lines = vec![serde_json::to_string(&corpus::corpus_header(canon::TOKENIZATION_VERSION, 6)).unwrap()];
        for (i, words) in PSALM_ONE.iter().enumerate() {
            lines.push(verse("Ps", 1, i as u16 + 1, *words));
        }
        corpus::from_str(&lines.join("\n")).unwrap()
    }

    struct Sitting {
        home: PathBuf,
        corpus: Corpus,
        words: ChapterWords,
        tracker: DwellTracker,
        rate: f32,
        last: Option<Recorded>,
    }

    impl Sitting {
        fn at(tag: &str, rate: f32) -> Self {
            let corpus = psalm_one();
            let words = ChapterWords::build(&corpus);
            Self { home: scratch(tag), corpus, words, tracker: DwellTracker::default(), rate, last: None }
        }

        fn take(&mut self, report: Option<DwellReport>) {
            let Some(r) = report else { return };
            let out = record_spans(&self.home, &self.corpus, &self.words, &r.book, r.chapter, &r.spans, NOW, self.rate)
                .unwrap();
            if out.completed {
                self.tracker.finish(&out.book, out.chapter);
            }
            self.last = Some(out);
        }

        fn read(&mut self, seconds: u32) {
            for _ in 0..seconds {
                let report = self.tracker.tick_span(Some(("Ps", 1)), 1, 6, true, 1.0);
                self.take(report);
            }
        }

        fn panel_open(&mut self, seconds: u32) {
            for _ in 0..seconds {
                let report = self.tracker.tick_span(None, 0, 0, true, 1.0);
                self.take(report);
            }
        }

        fn leave(&mut self) {
            let report = self.tracker.stop();
            self.take(report);
        }

        fn reads(&self) -> u32 {
            load(&self.home).0.get("Ps").and_then(|l| l.iter().find(|r| r.chapter == 1)).map_or(0, |r| r.times_read())
        }

        fn day(&self) -> DayCount {
            ledger(&self.home, &self.words).get("2026-07-28").copied().unwrap_or_default()
        }
    }

    impl Drop for Sitting {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.home);
        }
    }

    #[test]
    fn fifty_one_seconds_on_a_short_psalm_is_one_read_of_its_words() {
        let mut s = Sitting::at("psalm-51", words_per_minute(0));
        s.read(51);
        s.leave();
        assert_eq!(s.reads(), 1);
        assert_eq!(s.day(), DayCount { words: 130, chapters: 1 });
    }

    #[test]
    fn a_faster_reader_completes_the_same_chapter_in_proportionally_less_time() {
        let seconds_to_complete = |tag: &str, rate: f32| {
            (1..200u32)
                .find(|t| {
                    let mut s = Sitting::at(&format!("{tag}-{t}"), rate);
                    let span = [Span { first: 1, last: 6, seconds: *t as f32 }];
                    record_spans(&s.home, &s.corpus, &s.words, "Ps", 1, &span, NOW, rate).unwrap().completed && {
                        s.last = None;
                        true
                    }
                })
                .unwrap()
        };
        let slow = seconds_to_complete("rate-default", words_per_minute(0));
        let fast = seconds_to_complete("rate-700", words_per_minute(700));
        assert_eq!(slow, 23, "111 of 130 words at 300 words a minute");
        assert_eq!(fast, 10, "111 of 130 words at 700 words a minute");
    }

    #[test]
    fn ten_minutes_left_open_is_one_read() {
        let mut s = Sitting::at("left-open", words_per_minute(0));
        s.read(600);
        s.leave();
        assert_eq!(s.reads(), 1);
        assert_eq!(s.day(), DayCount { words: 130, chapters: 1 });

        s.read(60);
        s.leave();
        assert_eq!(s.reads(), 1, "the clock stopping is not leaving the chapter");

        let elsewhere = s.tracker.tick_span(Some(("Ps", 2)), 1, 1, true, 1.0);
        s.take(elsewhere);
        s.read(60);
        s.leave();
        assert_eq!(s.reads(), 2, "left for another chapter and reopened, it is read again");
    }

    #[test]
    fn seconds_with_the_study_panel_open_credit_nothing() {
        let mut s = Sitting::at("panel", words_per_minute(0));
        s.read(10);
        s.panel_open(600);
        s.read(10);
        s.leave();
        assert_eq!(s.reads(), 0, "ten minutes with the chapter behind the panel would have read it");
        let pct = s.last.as_ref().map_or(0.0, |r| r.pct);
        assert!((pct - 90.0 / 130.0).abs() < 0.02, "two stretches of nine counted seconds, got {pct}");
    }

    #[test]
    fn the_reading_speed_setting_is_held_to_its_bounds() {
        assert_eq!(words_per_minute(0), 300.0);
        assert_eq!(words_per_minute(450), 450.0);
        assert_eq!(words_per_minute(5), 100.0);
        assert_eq!(words_per_minute(90_000), 1000.0);
    }
}
