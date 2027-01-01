use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::font::Font;
use crate::theme::ThemeChoice;
use crate::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StudyMode {
    #[default]
    Simple,
    Full,
}

impl StudyMode {
    pub fn token(self) -> &'static str {
        match self {
            StudyMode::Simple => "simple",
            StudyMode::Full => "full",
        }
    }

    pub fn parse(t: &str) -> Option<StudyMode> {
        match t {
            "simple" => Some(StudyMode::Simple),
            "full" => Some(StudyMode::Full),
            _ => None,
        }
    }

    pub fn is_full(self) -> bool {
        matches!(self, StudyMode::Full)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneRef {
    pub book: String,
    pub chapter: u16,
    pub verse: Option<u16>,
    pub lang: String,
    pub slot: String,
    pub day: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Church {
    pub name: String,
    pub service: Option<u16>,
    pub url: String,
}

impl Church {
    pub fn is_empty(&self) -> bool {
        self.name.trim().is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub mode: StudyMode,
    pub body_size: f64,
    pub panes: Vec<PaneRef>,
    pub active: usize,
    pub slots: BTreeMap<String, PaneRef>,
    pub bible_reads: i64,
    pub bible_reads_credited: bool,
    pub verse_per_line: bool,
    pub page_turn: bool,
    pub continuous_scroll: bool,
    pub rows: Vec<String>,
    pub greek_size: u32,
    pub roman_size: u32,
    pub hide_top_bar: Option<bool>,
    pub canon_strip: Option<bool>,
    pub verse_numbers_sunday: bool,
    pub service_detection_off: bool,
    pub glow_themes: BTreeMap<String, bool>,
    pub glow_tagged: bool,
    pub glow_notes_off: bool,
    pub glow_memorized_off: bool,
    pub glow_strength: String,
    pub glow_colors: BTreeMap<String, String>,
    pub weave_dots_off: bool,
    pub verse_numbers: bool,
    pub added_italics: bool,
    pub theme: ThemeChoice,
    pub text_font: Font,
    pub chrome_font: Font,
    pub copy_style: String,
    pub side_margin: f64,
    pub line_spacing: f64,
    pub history: Vec<PaneRef>,
    pub church: Church,
    pub sunday_service: Option<u32>,
    pub akjv_overlay: bool,
    pub memorize_per_day: u32,
    pub prayers_per_day: u32,
    pub reading_words_per_minute: u32,
    pub language: String,
    pub concept_study: String,
    pub gospel_thread: String,
    pub share_presets: Vec<SharePreset>,
    pub share_origin: String,
    pub spotlight: Option<Spotlight>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Spotlight {
    pub week: String,
    pub id: String,
    #[serde(default)]
    pub done: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub count: Option<u32>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub last: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SharePreset {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub thread: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub devotional: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub at: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lang: String,
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub church: bool,
}

fn yes() -> bool {
    true
}

fn is_yes(b: &bool) -> bool {
    *b
}

pub const PRESET_NAME_MAX: usize = 40;

pub const PRESET_CAP: usize = 24;

impl SharePreset {
    pub fn clean(&self) -> SharePreset {
        let cut = |v: &str, max: usize| v.trim().chars().take(max).collect::<String>();
        SharePreset {
            name: cut(&self.name, PRESET_NAME_MAX),
            thread: cut(&self.thread, crate::church::TARGET_MAX),
            devotional: cut(&self.devotional, crate::church::TARGET_MAX),
            at: cut(&self.at, crate::church::TARGET_MAX),
            lang: cut(&self.lang, 16),
            church: self.church,
        }
    }
}

pub fn clean_presets(list: &[SharePreset]) -> Vec<SharePreset> {
    let mut out: Vec<SharePreset> = Vec::new();
    for p in list {
        let c = p.clean();
        if c.name.is_empty() || out.iter().any(|q| q.name == c.name) {
            continue;
        }
        out.push(c);
        if out.len() == PRESET_CAP {
            break;
        }
    }
    out
}

pub fn clean_rows(rows: &[String]) -> Vec<String> {
    let set = crate::rows::RowSet::from_tokens(rows);
    if set.is_plain() {
        Vec::new()
    } else {
        set.tokens().into_iter().map(str::to_string).collect()
    }
}

pub const COPY_STYLES: [&str; 3] = ["verse", "verseRef", "verseMarkdown"];

pub const HISTORY_CAP: usize = 50;

pub const SEATING_HISTORY_CAP: usize = 12;

pub fn named_slot(token: &str) -> String {
    match crate::session_slot::SessionSlot::parse(token) {
        Some(s) if s != crate::session_slot::SessionSlot::Other => s.token().to_string(),
        _ => String::new(),
    }
}

pub fn kept_day(day: &str) -> String {
    if day.len() == 10 && crate::civil::date_to_days(day).is_some() {
        day.to_string()
    } else {
        String::new()
    }
}

pub fn cap_history(history: Vec<PaneRef>) -> Vec<PaneRef> {
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    history
        .into_iter()
        .filter(|p| {
            let n = seen.entry(p.slot.clone()).or_default();
            *n += 1;
            *n <= if p.slot.is_empty() { HISTORY_CAP } else { SEATING_HISTORY_CAP }
        })
        .collect()
}

impl Default for Config {
    fn default() -> Config {
        Config {
            mode: StudyMode::Simple,
            body_size: 20.0,
            panes: Vec::new(),
            active: 0,
            slots: BTreeMap::new(),
            bible_reads: -1,
            bible_reads_credited: false,
            verse_per_line: false,
            page_turn: false,
            continuous_scroll: false,
            rows: Vec::new(),
            greek_size: 0,
            roman_size: 0,
            hide_top_bar: None,
            canon_strip: None,
            verse_numbers_sunday: false,
            service_detection_off: false,
            glow_themes: BTreeMap::new(),
            glow_tagged: false,
            glow_notes_off: false,
            glow_memorized_off: false,
            glow_strength: String::new(),
            glow_colors: BTreeMap::new(),
            weave_dots_off: false,
            verse_numbers: true,
            added_italics: true,
            theme: DEFAULT_THEME,
            text_font: Font::default(),
            chrome_font: Font::default(),
            copy_style: "verseRef".to_string(),
            side_margin: 28.0,
            line_spacing: 1.35,
            history: Vec::new(),
            church: Church::default(),
            sunday_service: None,
            akjv_overlay: false,
            memorize_per_day: 10,
            prayers_per_day: 0,
            reading_words_per_minute: 0,
            language: String::new(),
            concept_study: String::new(),
            gospel_thread: String::new(),
            share_presets: Vec::new(),
            share_origin: String::new(),
            spotlight: None,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
struct ConfigWire {
    #[serde(default = "default_mode_token")]
    study_mode: String,
    #[serde(default = "default_body_size")]
    body_size: f64,
    #[serde(default)]
    open_panes: Vec<PaneWire>,
    #[serde(default)]
    active_pane: usize,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    slots: BTreeMap<String, PaneWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    sunday_service: Option<u32>,
    #[serde(default = "default_bible_reads", skip_serializing_if = "is_unset_reads")]
    bible_reads: i64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    bible_reads_credited: bool,
    #[serde(default)]
    verse_per_line: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    page_turn: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    continuous_scroll: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    rows: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    greek_size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    roman_size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hide_top_bar: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    canon_strip: Option<bool>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    verse_numbers_sunday: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    service_detection_off: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    glow_themes: BTreeMap<String, bool>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    glow_tagged: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    glow_notes_off: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    glow_memorized_off: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    glow_strength: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    glow_colors: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    weave_dots_off: bool,
    #[serde(default = "default_true")]
    verse_numbers: bool,
    #[serde(default = "default_true")]
    added_italics: bool,
    #[serde(default = "default_theme_token")]
    theme: String,
    #[serde(default = "default_font_token")]
    text_font: String,
    #[serde(default = "default_font_token")]
    chrome_font: String,
    #[serde(default = "default_copy_style")]
    copy_style: String,
    #[serde(default = "default_side_margin")]
    side_margin: f64,
    #[serde(default = "default_line_spacing")]
    line_spacing: f64,
    #[serde(default)]
    history: Vec<PaneWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    church: Option<ChurchWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    akjv_overlay: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    memorize_per_day: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    prayers_per_day: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    reading_words_per_minute: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    concept_study: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    gospel_thread: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    share_presets: Vec<SharePreset>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    share_origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    spotlight: Option<Spotlight>,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
struct ChurchWire {
    #[serde(default)]
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    service: Option<u16>,
    #[serde(default)]
    url: String,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
struct PaneWire {
    book: String,
    chapter: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    verse: Option<u16>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    lang: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    slot: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    day: String,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

fn default_mode_token() -> String {
    StudyMode::default().token().to_string()
}
fn default_body_size() -> f64 {
    Config::default().body_size
}
pub const DEFAULT_THEME: ThemeChoice = ThemeChoice::System;

fn default_theme_token() -> String {
    DEFAULT_THEME.token().to_string()
}
fn default_true() -> bool {
    true
}
fn default_bible_reads() -> i64 {
    -1
}
fn is_unset_reads(n: &i64) -> bool {
    *n < 0
}
fn default_font_token() -> String {
    Font::default().token().to_string()
}
fn default_copy_style() -> String {
    Config::default().copy_style
}
fn default_side_margin() -> f64 {
    Config::default().side_margin
}
fn default_line_spacing() -> f64 {
    Config::default().line_spacing
}

fn normalize_copy_style(s: &str) -> String {
    if COPY_STYLES.contains(&s) {
        s.to_string()
    } else {
        Config::default().copy_style
    }
}
fn clamp_or(v: f64, lo: f64, hi: f64, fallback: f64) -> f64 {
    if v.is_finite() && v >= lo && v <= hi {
        v
    } else {
        fallback
    }
}

pub const GLOW_KINDS: &[&str] = &["text", "tagged", "notes", "memorized"];

pub const GLOW_STRENGTHS: &[&str] = &["high"];

pub fn glow_strength(token: &str) -> String {
    if GLOW_STRENGTHS.contains(&token) {
        token.to_string()
    } else {
        String::new()
    }
}

pub const GLOW_COLORS: &[&str] = crate::plan::COLORS;

pub fn glow_colors(colors: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    colors
        .iter()
        .filter(|(k, c)| GLOW_KINDS.contains(&k.as_str()) && GLOW_COLORS.contains(&c.as_str()))
        .map(|(k, c)| (k.clone(), c.clone()))
        .collect()
}

impl Config {
    fn from_wire(w: ConfigWire) -> Config {
        let n_panes = w.open_panes.len();
        let mode = StudyMode::parse(&w.study_mode).unwrap_or_default();
        Config {
            mode,
            body_size: if w.body_size.is_finite() && w.body_size >= 6.0 && w.body_size <= 96.0 {
                w.body_size
            } else {
                Config::default().body_size
            },
            panes: w
                .open_panes
                .into_iter()
                .map(|p| PaneRef {
                    book: p.book,
                    chapter: p.chapter.max(1),
                    verse: p.verse.filter(|v| *v >= 1),
                    lang: p.lang,
                    slot: String::new(),
                    day: String::new(),
                })
                .collect(),
            active: if n_panes == 0 { 0 } else { w.active_pane.min(n_panes - 1) },
            bible_reads: if w.bible_reads_credited && w.bible_reads > 0 { w.bible_reads - 1 } else { w.bible_reads },
            bible_reads_credited: false,
            slots: w
                .slots
                .into_iter()
                .map(|(k, p)| {
                    (
                        k,
                        PaneRef {
                            book: p.book,
                            chapter: p.chapter.max(1),
                            verse: p.verse.filter(|v| *v >= 1),
                            lang: p.lang,
                            slot: String::new(),
                            day: String::new(),
                        },
                    )
                })
                .collect(),
            verse_per_line: w.verse_per_line,
            page_turn: w.page_turn,
            continuous_scroll: w.continuous_scroll,
            rows: clean_rows(&w.rows),
            greek_size: crate::rows::stored_row_percent(w.greek_size.unwrap_or(0)),
            roman_size: crate::rows::stored_row_percent(w.roman_size.unwrap_or(0)),
            hide_top_bar: w.hide_top_bar,
            canon_strip: w.canon_strip,
            verse_numbers_sunday: w.verse_numbers_sunday,
            service_detection_off: w.service_detection_off,
            glow_themes: w.glow_themes,
            glow_tagged: w.glow_tagged,
            glow_notes_off: w.glow_notes_off,
            glow_memorized_off: w.glow_memorized_off,
            glow_strength: glow_strength(&w.glow_strength),
            glow_colors: glow_colors(&w.glow_colors),
            weave_dots_off: w.weave_dots_off,
            verse_numbers: w.verse_numbers,
            added_italics: w.added_italics,
            theme: ThemeChoice::parse(&w.theme).unwrap_or_default(),
            text_font: Font::parse(&w.text_font).unwrap_or_default(),
            chrome_font: Font::parse(&w.chrome_font).unwrap_or_default(),
            copy_style: normalize_copy_style(&w.copy_style),
            side_margin: clamp_or(w.side_margin, 0.0, 160.0, Config::default().side_margin),
            line_spacing: clamp_or(w.line_spacing, 1.0, 3.0, Config::default().line_spacing),
            history: cap_history(
                w.history
                    .into_iter()
                    .map(|p| PaneRef {
                        book: p.book,
                        chapter: p.chapter.max(1),
                        verse: None,
                        lang: String::new(),
                        slot: named_slot(&p.slot),
                        day: kept_day(&p.day),
                    })
                    .collect(),
            ),
            akjv_overlay: w.akjv_overlay.unwrap_or(false),
            memorize_per_day: w.memorize_per_day.unwrap_or(Config::default().memorize_per_day),
            prayers_per_day: w.prayers_per_day.unwrap_or(0),
            reading_words_per_minute: w.reading_words_per_minute.unwrap_or(0),
            language: match w.language.as_deref() {
                Some(code) if crate::i18n::is_choice(code) => code.to_string(),
                _ => String::new(),
            },
            concept_study: w.concept_study.map(|s| s.trim().to_string()).unwrap_or_default(),
            gospel_thread: w.gospel_thread.map(|s| s.trim().to_string()).unwrap_or_default(),
            share_presets: clean_presets(&w.share_presets),
            spotlight: w.spotlight,
            share_origin: crate::church::clean_share_origin(w.share_origin.as_deref().unwrap_or("")),
            sunday_service: w.sunday_service.filter(|m| *m < 24 * 60),
            church: w
                .church
                .map(|c| Church {
                    name: c.name.trim().to_string(),
                    service: c.service.filter(|m| *m < 24 * 60),
                    url: c.url.trim().to_string(),
                })
                .unwrap_or_default(),
        }
    }

    fn to_wire(&self) -> ConfigWire {
        ConfigWire {
            study_mode: self.mode.token().to_string(),
            body_size: self.body_size,
            open_panes: self
                .panes
                .iter()
                .map(|p| PaneWire {
                    book: p.book.clone(),
                    chapter: p.chapter,
                    verse: p.verse,
                    lang: p.lang.clone(),
                    slot: String::new(),
                    day: String::new(),
                    extra: Map::new(),
                })
                .collect(),
            active_pane: self.active,
            bible_reads: self.bible_reads,
            bible_reads_credited: self.bible_reads_credited,
            slots: self
                .slots
                .iter()
                .map(|(k, p)| {
                    (
                        k.clone(),
                        PaneWire {
                            book: p.book.clone(),
                            chapter: p.chapter,
                            verse: p.verse,
                            lang: p.lang.clone(),
                            slot: String::new(),
                            day: String::new(),
                            extra: Map::new(),
                        },
                    )
                })
                .collect(),
            verse_per_line: self.verse_per_line,
            page_turn: self.page_turn,
            continuous_scroll: self.continuous_scroll,
            rows: clean_rows(&self.rows),
            greek_size: Some(crate::rows::stored_row_percent(self.greek_size)).filter(|n| *n > 0),
            roman_size: Some(crate::rows::stored_row_percent(self.roman_size)).filter(|n| *n > 0),
            hide_top_bar: self.hide_top_bar,
            canon_strip: self.canon_strip,
            verse_numbers_sunday: self.verse_numbers_sunday,
            service_detection_off: self.service_detection_off,
            glow_themes: self.glow_themes.clone(),
            glow_tagged: self.glow_tagged,
            glow_notes_off: self.glow_notes_off,
            glow_memorized_off: self.glow_memorized_off,
            glow_strength: self.glow_strength.clone(),
            glow_colors: self.glow_colors.clone(),
            weave_dots_off: self.weave_dots_off,
            verse_numbers: self.verse_numbers,
            added_italics: self.added_italics,
            theme: self.theme.token().to_string(),
            text_font: self.text_font.token().to_string(),
            chrome_font: self.chrome_font.token().to_string(),
            copy_style: self.copy_style.clone(),
            side_margin: self.side_margin,
            line_spacing: self.line_spacing,
            history: cap_history(self.history.clone())
                .into_iter()
                .map(|p| PaneWire {
                    book: p.book,
                    chapter: p.chapter,
                    verse: None,
                    lang: String::new(),
                    slot: named_slot(&p.slot),
                    day: kept_day(&p.day),
                    extra: Map::new(),
                })
                .collect(),
            akjv_overlay: Some(self.akjv_overlay),
            memorize_per_day: Some(self.memorize_per_day),
            prayers_per_day: Some(self.prayers_per_day).filter(|n| *n > 0),
            reading_words_per_minute: Some(self.reading_words_per_minute).filter(|n| *n > 0),
            language: (!self.language.is_empty()).then(|| self.language.clone()),
            concept_study: (!self.concept_study.is_empty()).then(|| self.concept_study.clone()),
            gospel_thread: (!self.gospel_thread.is_empty()).then(|| self.gospel_thread.clone()),
            share_presets: self.share_presets.clone(),
            share_origin: (!self.share_origin.is_empty()).then(|| self.share_origin.clone()),
            spotlight: self.spotlight.clone(),
            church: (!self.church.is_empty()).then(|| ChurchWire {
                name: self.church.name.clone(),
                service: self.church.service,
                url: self.church.url.clone(),
                extra: Map::new(),
            }),
            sunday_service: self.sunday_service,
            extra: Map::new(),
        }
    }
}

fn carry_unknown(old: ConfigWire, new: &mut ConfigWire) {
    new.extra = old.extra;
    if let (Some(from), Some(to)) = (old.church, new.church.as_mut()) {
        to.extra = from.extra;
    }
    for (from, to) in [(old.open_panes, &mut new.open_panes), (old.history, &mut new.history)] {
        for (from, to) in from.into_iter().zip(to.iter_mut()) {
            if from.book == to.book && from.chapter == to.chapter {
                to.extra = from.extra;
            }
        }
    }
}

pub fn config_dir() -> Option<PathBuf> {
    let app = "plumbline";
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA").map(|base| Path::new(&base).join(app))
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|home| Path::new(&home).join("Library").join("Application Support").join(app))
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|s| !s.is_empty()) {
            Some(Path::new(&xdg).join(app))
        } else {
            std::env::var_os("HOME").map(|home| Path::new(&home).join(".config").join(app))
        }
    }
}

pub fn config_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("config.json"))
}

pub fn load_from(path: impl AsRef<Path>) -> (Config, bool) {
    let path = path.as_ref();
    match std::fs::read(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Config::default(), true),
        Err(_) => (Config::default(), false),
        Ok(bytes) => match serde_json::from_slice::<ConfigWire>(&bytes) {
            Ok(w) => (Config::from_wire(w), false),
            Err(_) => {
                crate::store::move_damaged_aside(path, &bytes);
                (Config::default(), false)
            }
        },
    }
}

pub fn save_to(path: impl AsRef<Path>, config: &Config) -> Result<(), Error> {
    let path = path.as_ref();
    let mut wire = config.to_wire();
    if let Some(old) = std::fs::read(path).ok().and_then(|b| serde_json::from_slice::<ConfigWire>(&b).ok()) {
        carry_unknown(old, &mut wire);
    }
    let json = serde_json::to_string_pretty(&wire).map(|s| s + "\n").map_err(|e| Error::Parse(e.to_string()))?;
    crate::store::write_atomic(path, &json)
}

pub fn load() -> (Config, bool) {
    match config_path() {
        Some(p) => load_from(p),
        None => (Config::default(), true),
    }
}

pub fn save(config: &Config) -> Result<(), Error> {
    match config_path() {
        Some(p) => save_to(p, config),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_is_first_run_default() {
        let path = std::env::temp_dir().join(format!("plumbline-cfg-missing-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let (cfg, first) = load_from(&path);
        assert!(first);
        assert_eq!(cfg, Config::default());
    }

    #[test]
    fn preset_cleaning_refuses_what_would_break_the_palette() {
        let named = |n: &str| SharePreset { name: n.to_string(), ..SharePreset::default() };

        assert_eq!(clean_presets(&[named(""), named("   ")]).len(), 0);

        let dupes = clean_presets(&[
            SharePreset { thread: "Kept".to_string(), ..named("One") },
            SharePreset { thread: "Dropped".to_string(), ..named("One") },
        ]);
        assert_eq!(dupes.len(), 1);
        assert_eq!(dupes[0].thread, "Kept");

        let long = clean_presets(&[named(&format!("  {}  ", "\u{1F600}".repeat(PRESET_NAME_MAX + 10)))]);
        assert_eq!(long[0].name.chars().count(), PRESET_NAME_MAX);
        assert!(!long[0].name.contains('\u{FFFD}'));

        let many: Vec<SharePreset> = (0..PRESET_CAP + 10).map(|i| named(&format!("p{i}"))).collect();
        assert_eq!(clean_presets(&many).len(), PRESET_CAP);
    }

    #[test]
    fn a_preset_missing_its_church_key_still_carries_the_church() {
        let with_key: SharePreset = serde_json::from_str(r#"{"name":"a","church":false}"#).unwrap();
        assert!(!with_key.church);
        let without: SharePreset = serde_json::from_str(r#"{"name":"a"}"#).unwrap();
        assert!(without.church, "absent must not read as false");
        let json = serde_json::to_string(&without).unwrap();
        assert!(!json.contains("church"), "{json}");
        assert!(serde_json::to_string(&with_key).unwrap().contains("\"church\":false"));
    }

    #[test]
    fn a_credited_map_pass_leaves_the_hand_count() {
        let load = |json: &str| Config::from_wire(serde_json::from_str(json).unwrap());
        let c = load(r#"{"bibleReads":11,"bibleReadsCredited":true}"#);
        assert_eq!((c.bible_reads, c.bible_reads_credited), (10, false));
        let again = load(&serde_json::to_string(&c.to_wire()).unwrap());
        assert_eq!(again.bible_reads, 10, "the conversion ran twice");
        assert_eq!(load(r#"{"bibleReads":11}"#).bible_reads, 11, "an uncredited count is the hand count as given");
        assert_eq!(load("{}").bible_reads, -1, "never said stays never said");
    }

    #[test]
    fn roundtrips_and_reload_is_not_first_run() {
        let path = std::env::temp_dir().join(format!("plumbline-cfg-rt-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let cfg = Config {
            mode: StudyMode::Full,
            body_size: 21.5,
            panes: vec![
                PaneRef {
                    book: "John".into(),
                    chapter: 3,
                    verse: Some(16),
                    lang: String::new(),
                    slot: String::new(),
                    day: String::new(),
                },
                PaneRef {
                    book: "Rom".into(),
                    chapter: 8,
                    verse: None,
                    lang: String::new(),
                    slot: String::new(),
                    day: String::new(),
                },
            ],
            active: 1,
            bible_reads: 7,
            bible_reads_credited: false,
            slots: BTreeMap::from([(
                "sunday-morning".to_string(),
                PaneRef {
                    book: "Ps".into(),
                    chapter: 23,
                    verse: Some(4),
                    lang: String::new(),
                    slot: String::new(),
                    day: String::new(),
                },
            )]),
            verse_per_line: true,
            page_turn: true,
            continuous_scroll: true,
            rows: vec!["bible".to_string(), "greek".to_string(), "roman".to_string()],
            greek_size: 85,
            roman_size: 70,
            hide_top_bar: Some(true),
            canon_strip: Some(false),
            verse_numbers_sunday: true,
            service_detection_off: true,
            glow_themes: BTreeMap::from([("nord".to_string(), true)]),
            glow_tagged: true,
            glow_notes_off: true,
            glow_memorized_off: true,
            glow_strength: "high".to_string(),
            glow_colors: BTreeMap::from([("tagged".to_string(), "teal".to_string())]),
            weave_dots_off: true,
            verse_numbers: false,
            added_italics: false,
            theme: ThemeChoice::Night,
            text_font: Font::FiraCode,
            chrome_font: Font::Inter,
            copy_style: "verseMarkdown".to_string(),
            side_margin: 40.0,
            line_spacing: 1.6,
            history: vec![
                PaneRef {
                    book: "Gen".into(),
                    chapter: 1,
                    verse: None,
                    lang: String::new(),
                    slot: String::new(),
                    day: String::new(),
                },
                PaneRef {
                    book: "Rom".into(),
                    chapter: 8,
                    verse: None,
                    lang: String::new(),
                    slot: String::new(),
                    day: String::new(),
                },
            ],
            akjv_overlay: true,
            memorize_per_day: 25,
            prayers_per_day: 5,
            reading_words_per_minute: 250,
            language: "de".to_string(),
            concept_study: "run-grace".to_string(),
            gospel_thread: "My Gospel Walk".to_string(),
            share_presets: vec![
                SharePreset {
                    name: "Romans Road · Punjabi".to_string(),
                    thread: "Romans Road".to_string(),
                    lang: "pa".to_string(),
                    church: true,
                    ..SharePreset::default()
                },
                SharePreset {
                    name: "Booklet".to_string(),
                    devotional: "new-believer-30".to_string(),
                    church: false,
                    ..SharePreset::default()
                },
            ],
            share_origin: "https://plumblinebible.ch/".to_string(),
            spotlight: Some(Spotlight {
                week: "2026-10-26".into(),
                id: "tags".into(),
                done: true,
                count: Some(5),
                last: "tags".into(),
            }),
            church: Church {
                name: "Grace Bible Church".into(),
                service: Some(10 * 60),
                url: "https://example.org".into(),
            },
            sunday_service: Some(10 * 60),
        };
        save_to(&path, &cfg).unwrap();

        let (back, first) = load_from(&path);
        assert!(!first);
        assert_eq!(back, cfg);
        let _ = std::fs::remove_file(&path);
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("plumbline-cfg-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn damaged_config_is_moved_aside_before_the_next_save() {
        let dir = scratch("rescue");
        let path = dir.join("config.json");
        let bad = dir.join("config.json.bad");
        let damaged = r#"{"studyMode":"full","history":[{"book":"Ps","chapter":11"#;
        std::fs::write(&path, damaged).unwrap();

        let (cfg, first_run) = load_from(&path);
        assert!(!first_run);
        assert_eq!(cfg, Config::default());
        assert_eq!(
            std::fs::read_to_string(&bad).ok().as_deref(),
            Some(damaged),
            "the damaged bytes must be recoverable at config.json.bad"
        );

        save_to(&path, &cfg).unwrap();
        assert_eq!(std::fs::read_to_string(&bad).unwrap(), damaged, "the save clobbered the rescue");
        let (back, first_run) = load_from(&path);
        assert!(!first_run);
        assert_eq!(back, cfg);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_existing_rescue_is_kept() {
        let dir = scratch("rescue-twice");
        let path = dir.join("config.json");
        let bad = dir.join("config.json.bad");
        let first_damage = r#"{"studyMode":"full","church":{"name":"Grace Bible Chur"#;
        std::fs::write(&bad, first_damage).unwrap();
        std::fs::write(&path, "{{{").unwrap();

        let (cfg, first_run) = load_from(&path);
        assert!(!first_run);
        assert_eq!(std::fs::read_to_string(&bad).unwrap(), first_damage, "the first rescue was lost");
        save_to(&path, &cfg).unwrap();
        assert_eq!(std::fs::read_to_string(&bad).unwrap(), first_damage);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_empty_config_does_not_spend_the_rescue_slot() {
        let dir = scratch("rescue-empty");
        let path = dir.join("config.json");
        let bad = dir.join("config.json.bad");

        std::fs::write(&path, "\n").unwrap();
        let (_, first_run) = load_from(&path);
        assert!(!first_run);
        assert!(!bad.exists(), "an empty config is not worth rescuing");

        let damaged = r#"{"bodySize":21.5,"#;
        std::fs::write(&path, damaged).unwrap();
        load_from(&path);
        assert_eq!(std::fs::read_to_string(&bad).unwrap(), damaged);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn akjv_overlay_survives_a_load_save_load() {
        let dir = scratch("akjv");
        let path = dir.join("config.json");

        std::fs::write(&path, r#"{"studyMode":"simple","akjvOverlay":true}"#).unwrap();
        let (cfg, first_run) = load_from(&path);
        assert!(!first_run);
        assert!(cfg.akjv_overlay, "the shells' akjvOverlay never reached Config");

        save_to(&path, &cfg).unwrap();
        let json = std::fs::read_to_string(&path).unwrap();
        assert!(json.contains(r#""akjvOverlay": true"#), "the save dropped akjvOverlay: {json}");
        let (back, _) = load_from(&path);
        assert!(back.akjv_overlay, "the overlay was off again after a restart");

        std::fs::write(&path, r#"{"studyMode":"simple"}"#).unwrap();
        assert!(!load_from(&path).0.akjv_overlay);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_spotlight_position_survives_a_load_save_load() {
        let dir = scratch("spotlight");
        let path = dir.join("config.json");

        std::fs::write(&path, r#"{"studyMode":"simple","spotlight":{"week":"2026-10-26","id":"tags","done":true}}"#)
            .unwrap();
        let (cfg, _) = load_from(&path);
        assert_eq!(
            cfg.spotlight,
            Some(Spotlight { week: "2026-10-26".into(), id: "tags".into(), done: true, ..Spotlight::default() })
        );

        save_to(&path, &cfg).unwrap();
        let json = std::fs::read_to_string(&path).unwrap();
        assert!(json.contains(r#""id": "tags""#), "the save dropped the spotlight: {json}");
        assert_eq!(load_from(&path).0.spotlight, cfg.spotlight);
        assert!(!json.contains("count") && !json.contains("last"), "an older record gained a key: {json}");

        std::fs::write(
            &path,
            r#"{"studyMode":"simple","spotlight":{"week":"2027-01-01","id":"wordStudy","count":5,"last":"plans"}}"#,
        )
        .unwrap();
        let (counted, _) = load_from(&path);
        save_to(&path, &counted).unwrap();
        let kept = load_from(&path).0.spotlight.unwrap();
        assert_eq!((kept.count, kept.last.as_str()), (Some(5), "plans"));

        std::fs::write(&path, r#"{"studyMode":"simple","spotlight":{"week":"2026-10-26","id":"search"}}"#).unwrap();
        assert!(!load_from(&path).0.spotlight.unwrap().done);

        std::fs::write(&path, r#"{"studyMode":"simple"}"#).unwrap();
        let (cfg, _) = load_from(&path);
        assert!(cfg.spotlight.is_none());
        save_to(&path, &cfg).unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains("spotlight"), "unset must not write the key");
    }

    #[test]
    fn concept_study_mode_survives_a_load_save_load() {
        let dir = scratch("concept-study");
        let path = dir.join("config.json");

        std::fs::write(&path, r#"{"studyMode":"simple","conceptStudy":"run-grace"}"#).unwrap();
        let (cfg, _) = load_from(&path);
        assert_eq!(cfg.concept_study, "run-grace", "the shell's conceptStudy never reached Config");

        save_to(&path, &cfg).unwrap();
        let json = std::fs::read_to_string(&path).unwrap();
        assert!(json.contains(r#""conceptStudy": "run-grace""#), "the save dropped conceptStudy: {json}");
        assert_eq!(load_from(&path).0.concept_study, "run-grace");

        std::fs::write(&path, r#"{"studyMode":"simple"}"#).unwrap();
        let (cfg, _) = load_from(&path);
        assert!(cfg.concept_study.is_empty());
        save_to(&path, &cfg).unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains("conceptStudy"), "empty must not write the key");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_config_keeps_the_keys_of_a_later_build() {
        let dir = scratch("forward");
        let path = dir.join("config.json");
        std::fs::write(
            &path,
            r#"{"studyMode":"full","bodySize":21.5,
                "openPanes":[{"book":"John","chapter":3,"verse":16,"scroll":0.4,"pinned":{"by":"reader"}}],
                "activePane":0,
                "history":[{"book":"Gen","chapter":1,"openedFrom":"search"}],
                "church":{"name":"Grace Bible Church","info":"Sundays 10am","url":"","mapUrl":"https://maps.example/g"},
                "lectionary":"acna","gestures":{"swipe":"chapter"},"pinnedBooks":["Ps","John"]}"#,
        )
        .unwrap();

        let (cfg, first_run) = load_from(&path);
        assert!(!first_run);
        save_to(&path, &cfg).unwrap();

        let back: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(back["studyMode"], "full", "the settings themselves must land");
        assert_eq!(back["bodySize"], 21.5);
        assert_eq!(back["lectionary"], "acna", "an unknown scalar was stripped");
        assert_eq!(back["gestures"], serde_json::json!({"swipe":"chapter"}), "an unknown object was stripped");
        assert_eq!(back["pinnedBooks"], serde_json::json!(["Ps", "John"]), "an unknown array was stripped");
        assert_eq!(back["church"]["mapUrl"], "https://maps.example/g", "the church's unknown key was stripped");
        assert_eq!(back["openPanes"][0]["scroll"], 0.4, "a pane's unknown scalar was stripped");
        assert_eq!(
            back["openPanes"][0]["pinnedBy"],
            Value::Null,
            "a pane's keys must not be renamed on the way through"
        );
        assert_eq!(
            back["openPanes"][0]["pinned"],
            serde_json::json!({"by":"reader"}),
            "a pane's unknown object was stripped"
        );
        assert_eq!(back["history"][0]["openedFrom"], "search", "a history entry's unknown key was stripped");

        let (cfg, _) = load_from(&path);
        save_to(&path, &cfg).unwrap();
        let back: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(back["lectionary"], "acna");
        assert_eq!(back["openPanes"][0]["scroll"], 0.4);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_pane_carries_its_own_text_language() {
        let dir = scratch("panelang");
        let path = dir.join("config.json");
        let cfg = Config {
            panes: vec![
                PaneRef {
                    book: "John".into(),
                    chapter: 3,
                    verse: None,
                    lang: String::new(),
                    slot: String::new(),
                    day: String::new(),
                },
                PaneRef {
                    book: "John".into(),
                    chapter: 3,
                    verse: None,
                    lang: "de".into(),
                    slot: String::new(),
                    day: String::new(),
                },
            ],
            ..Config::default()
        };
        save_to(&path, &cfg).unwrap();

        let written: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(written["openPanes"][0]["lang"], Value::Null);
        assert_eq!(written["openPanes"][1]["lang"], "de");

        let (back, _) = load_from(&path);
        assert_eq!(back.panes, cfg.panes);

        std::fs::write(&path, r#"{"openPanes":[{"book":"Ps","chapter":23}]}"#).unwrap();
        let (old, _) = load_from(&path);
        assert_eq!(old.panes[0].lang, "");
    }

    #[test]
    fn a_config_with_no_unknown_keys_is_written_exactly_as_before() {
        let dir = scratch("golden");
        let path = dir.join("config.json");
        save_to(&path, &Config::default()).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            r#"{
  "studyMode": "simple",
  "bodySize": 20.0,
  "openPanes": [],
  "activePane": 0,
  "versePerLine": false,
  "verseNumbers": true,
  "addedItalics": true,
  "theme": "system",
  "textFont": "eb-garamond",
  "chromeFont": "eb-garamond",
  "copyStyle": "verseRef",
  "sideMargin": 28.0,
  "lineSpacing": 1.35,
  "history": [],
  "akjvOverlay": false,
  "memorizePerDay": 10
}
"#
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn history_keeps_its_seating_and_caps_each_seating_apart() {
        let dir = scratch("history-slots");
        let path = dir.join("config.json");
        let entry = |chapter: u16, slot: &str| PaneRef {
            book: "Ps".into(),
            chapter,
            verse: None,
            lang: String::new(),
            slot: slot.into(),
            day: String::new(),
        };
        let mut history: Vec<PaneRef> = (1..=60).map(|c| entry(c, "")).collect();
        history.extend((61..=80).map(|c| entry(c, "sunday-morning")));
        history.push(entry(81, "a-later-builds-seating"));
        save_to(&path, &Config { history, ..Config::default() }).unwrap();
        let (back, _) = load_from(&path);
        let of = |slot: &str| back.history.iter().filter(|p| p.slot == slot).map(|p| p.chapter).collect::<Vec<_>>();
        assert_eq!(of("sunday-morning"), (61..=72).collect::<Vec<_>>(), "the seating's newest twelve");
        assert_eq!(of(""), (1..=50).collect::<Vec<_>>());
        assert!(
            !std::fs::read_to_string(&path).unwrap().contains("\"slot\": \"\""),
            "an everyday entry writes no slot"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn page_turn_and_sunday_service_round_trip_and_stay_off_the_default_file() {
        let dir = scratch("pageturn");
        let path = dir.join("config.json");
        let cfg = Config {
            page_turn: true,
            continuous_scroll: true,
            hide_top_bar: Some(true),
            canon_strip: Some(false),
            verse_numbers_sunday: true,
            service_detection_off: true,
            glow_themes: BTreeMap::from([("nord".to_string(), true)]),
            glow_tagged: true,
            glow_notes_off: true,
            glow_memorized_off: true,
            glow_strength: "high".to_string(),
            glow_colors: BTreeMap::from([("tagged".to_string(), "teal".to_string())]),
            weave_dots_off: true,
            sunday_service: Some(10 * 60 + 30),
            ..Config::default()
        };
        save_to(&path, &cfg).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"pageTurn\": true"));
        assert!(text.contains("\"continuousScroll\": true"));
        assert!(load_from(&path).0.continuous_scroll);
        assert!(text.contains("\"hideTopBar\": true"));
        assert_eq!(load_from(&path).0.hide_top_bar, Some(true));
        assert!(text.contains("\"canonStrip\": false"));
        assert_eq!(load_from(&path).0.canon_strip, Some(false));
        assert!(text.contains("\"verseNumbersSunday\": true"));
        assert!(load_from(&path).0.verse_numbers_sunday);
        assert!(text.contains("\"serviceDetectionOff\": true"));
        assert!(load_from(&path).0.service_detection_off);
        assert!(text.contains("\"sundayService\": 630"));
        let (back, _) = load_from(&path);
        assert!(back.page_turn);
        assert_eq!(back.sunday_service, Some(630));

        std::fs::write(&path, r#"{"sundayService": 4000}"#).unwrap();
        assert_eq!(load_from(&path).0.sunday_service, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn absurd_size_and_bad_mode_fall_back() {
        let path = std::env::temp_dir().join(format!("plumbline-cfg-bad-{}.json", std::process::id()));
        std::fs::write(&path, r#"{"studyMode":"wat","bodySize":9000}"#).unwrap();
        let (cfg, first) = load_from(&path);
        assert!(!first);
        assert_eq!(cfg.mode, StudyMode::Simple);
        assert_eq!(cfg.body_size, Config::default().body_size);
        let _ = std::fs::remove_file(&path);
    }
    #[test]
    fn language_is_a_choice_or_the_device_s_and_never_an_invented_one() {
        let dir = scratch("language");
        let path = dir.join("config.json");

        assert_eq!(Config::default().language, "");

        let picked = Config { language: "de".to_string(), ..Config::default() };
        save_to(&path, &picked).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains("\"language\": \"de\""));
        assert_eq!(load_from(&path).0.language, "de");

        std::fs::write(&path, r#"{"language":"it"}"#).unwrap();
        assert_eq!(load_from(&path).0.language, "");
        std::fs::write(&path, r#"{"language":"own:de"}"#).unwrap();
        assert_eq!(load_from(&path).0.language, "own:de");
        std::fs::write(&path, r#"{"language":"own:it"}"#).unwrap();
        assert_eq!(load_from(&path).0.language, "");
        std::fs::write(&path, "{}").unwrap();
        assert_eq!(load_from(&path).0.language, "");
    }
}

#[cfg(test)]
mod review_tests {
    use super::*;

    #[test]
    fn active_pane_is_clamped_to_the_pane_list() {
        let dir = std::env::temp_dir().join(format!("plumbline-config-clamp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");

        std::fs::write(
            &path,
            r#"{"studyMode":"full","bodySize":18.0,"openPanes":[{"book":"Gen","chapter":1},{"book":"John","chapter":3}],"activePane":9}"#,
        )
        .unwrap();
        let (cfg, first_run) = load_from(&path);
        assert!(!first_run);
        assert_eq!(cfg.active, 1);

        std::fs::write(&path, r#"{"activePane":3}"#).unwrap();
        let (cfg, _) = load_from(&path);
        assert_eq!(cfg.active, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
