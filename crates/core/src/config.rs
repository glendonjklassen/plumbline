//! Application config: study mode, reader typography and session state,
//! persisted as JSON in the platform's per-user config directory.
//!
//! Paths are composed with [`Path::join`]; writes go through the atomic writer
//! in [`crate::store`].

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::font::Font;
use crate::theme::ThemeChoice;
use crate::Error;

/// How much of the app the reader sees. `Full` unlocks the study surface
/// (threads, tags, weave authoring/review); `Simple` is lookup and search only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StudyMode {
    #[default]
    Simple,
    Full,
}

impl StudyMode {
    /// Frozen on-disk token.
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

    /// Whether the study/authoring surface is available in this mode.
    pub fn is_full(self) -> bool {
        matches!(self, StudyMode::Full)
    }
}

/// One reopened reading pane. `verse` is the first visible verse so a session
/// reopens mid-chapter; `None` = top of the chapter, and history entries never
/// carry it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneRef {
    pub book: String,
    pub chapter: u16,
    pub verse: Option<u16>,
    /// The text this pane reads, as a language code; empty = the reader's own.
    /// Per-pane, not per-app: German beside English is the point.
    pub lang: String,
    /// HISTORY entries only: the named seating it was read in, as a
    /// `session_slot` token (`sunday-morning`, …). Empty for everyday reading,
    /// and always empty on a pane or a seating's own position.
    pub slot: String,
}

/// The reader's home church, carried in a shared link. Every part is optional;
/// an empty name means "not set".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Church {
    pub name: String,
    /// When they meet, in minutes since local midnight — the grain of
    /// [`Config::sunday_service`], which the share builder fills it from. Its own
    /// field because a church from someone else's link is not this reader's config.
    pub service: Option<u16>,
    pub url: String,
}

impl Church {
    /// Nothing to show or share.
    pub fn is_empty(&self) -> bool {
        self.name.trim().is_empty()
    }
}

/// The persisted settings. New fields must be additive (default on absence) so
/// an older file keeps loading.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub mode: StudyMode,
    pub body_size: f64,
    /// The reading panes from the last session; empty → the default passage.
    pub panes: Vec<PaneRef>,
    /// Which pane was active last session.
    pub active: usize,
    /// Where the reader was, per seating ([`crate::session_slot`]), keyed by slot
    /// token. [`Config::panes`] is the fallback for a slot never used.
    pub slots: BTreeMap<String, PaneRef>,
    /// Times through the whole Bible BEFORE the reading map's own count, given
    /// once by hand; `-1` = never said (0 is a legitimate answer). A shell shows
    /// this plus `reading::sections`' count, and adds it to every section alike.
    pub bible_reads: i64,
    /// Retired: the old build's "this full map is already counted" flag. Read
    /// only to convert (`from_wire`) and never set again.
    pub bible_reads_credited: bool,
    /// Verse-per-line reading mode.
    pub verse_per_line: bool,
    /// Page-turn mode: a tap margin either side of the text scrolls most of a
    /// screen, so a page-turner remote can drive the page.
    pub page_turn: bool,
    /// With [`verse_numbers`](Config::verse_numbers) off, show them anyway
    /// during the Sunday-morning seating — for a reader whose church reads
    /// another translation and follows along by number.
    pub verse_numbers_sunday: bool,
    /// Turn service detection off: no seating but the everyday one, so no
    /// separate place per service, no Sunday verse numbers and no mark in the
    /// top bar ([`crate::session_slot`]). The shell enforces it by not asking.
    /// Stored as the opt-out, so detection is on for every home that never
    /// said otherwise and the default file is unchanged.
    pub service_detection_off: bool,
    /// Themes whose glow the reader has switched, by theme token: `true`
    /// lights one that does not glow by itself, `false` puts Revelation's out.
    /// Only the reader's own choices are here; a theme not named keeps its
    /// palette's `glow`. The shell draws it and offers it on dark themes.
    pub glow_themes: BTreeMap<String, bool>,
    /// Draw a halo round the text of every verse that is in a tag.
    pub glow_tagged: bool,
    /// Do NOT draw a halo round the text of every verse that has a note. The
    /// halo is drawn unless this says otherwise (2026-12-20; until then it was
    /// `glowNotes`, off unless set, and a file that still carries that key has
    /// what it asked for).
    pub glow_notes_off: bool,
    /// Do NOT draw a halo round the text of every verse that is being
    /// memorized: one with a card, or inside a passage that has one. Drawn
    /// unless this says otherwise, like [`Config::glow_notes_off`].
    pub glow_memorized_off: bool,
    /// How strong every glow is: one of [`GLOW_STRENGTHS`], or empty for the
    /// ordinary strength.
    pub glow_strength: String,
    /// The colour of each kind of glow the reader has chosen one for: a
    /// kind from [`GLOW_KINDS`] to a colour from [`GLOW_COLORS`], each a role
    /// of the theme on screen. A kind not named glows in the text's own
    /// colour.
    pub glow_colors: BTreeMap<String, String>,
    /// Leave out the gutter dot beside a verse that has weave links. Stored
    /// as the opt-out, so the dots are there for every home that never said
    /// otherwise.
    pub weave_dots_off: bool,
    /// Paint the small leading verse numbers. A layout input, not a paint flag:
    /// see `plumbline_layout::LayoutConfig`.
    pub verse_numbers: bool,
    /// Italicize the words the KJV translators supplied (`FLAG_ADDED`). When off
    /// they stay distinguishable by the palette's `added` tone, the same fallback
    /// a face with no italic uses ([`crate::font::Font::has_italic`]).
    pub added_italics: bool,
    /// The reader's colour theme. `System` follows the OS. A home that has
    /// never chosen one is [`DEFAULT_THEME`].
    pub theme: ThemeChoice,
    /// The face scripture is painted in; independent of the other two axes.
    pub text_font: Font,
    /// The face the app's own chrome is painted in. See [`crate::font`].
    pub chrome_font: Font,
    /// Default one-tap copy shape, a verse `CopyKind` token: see [`COPY_STYLES`].
    pub copy_style: String,
    /// Reader horizontal margin in px (default 28).
    pub side_margin: f64,
    /// Reader line-height as a multiple of the text height (default 1.35).
    pub line_spacing: f64,
    /// Reading history, most-recent-first, deduped by (book, chapter, seating)
    /// and capped by [`cap_history`].
    pub history: Vec<PaneRef>,
    /// The reader's home church, attached to the links this reader shares.
    pub church: Church,
    /// Sunday service start, minutes since local midnight. Set, the
    /// `sunday-morning` seating is this time until 3 hours after
    /// ([`crate::session_slot::slot_for_at`]); unset keeps the before-noon rule.
    pub sunday_service: Option<u32>,
    /// The plain-English overlay (the AKJV delta) on the reader. Reader-only:
    /// memorize, Present, copy and share stay KJV (see [`crate::akjv`]).
    pub akjv_overlay: bool,
    /// How many memory cards the plans surface schedules a day
    /// ([`crate::memory::today_queue`]); `0` is no limit. The hub's own
    /// "Review due" ignores it: the cap paces the tile, not the reader.
    pub memorize_per_day: u32,
    /// How many prayers the prayer list shows a day
    /// ([`crate::prayer::today`]); `0` is no limit, and the default.
    pub prayers_per_day: u32,
    /// The reader's language ([`crate::i18n::Lang::code`]). Empty = follow the
    /// device, not English: storing "en" on the first resolve would freeze a
    /// German reader into English. Only an explicit choice is written.
    pub language: String,
    /// The id of the running [`crate::plan::Kind::ConceptStudy`] plan, empty in
    /// normal reading mode. Here so it survives a relaunch and every pane agrees
    /// what a tap means; the shell suspends its reading tracker while it is set.
    pub concept_study: String,
    /// Which thread "share the gospel" opens. Empty = the default (the stock
    /// Romans Road), not "none": storing the choice would freeze the name of a
    /// thread the reader can rename or delete. An unmatched name falls back too.
    pub gospel_thread: String,
    /// Opt out of this language's own Strong's dictionary (`strongs-de.json`,
    /// `strongs-es.json`) in favour of the English definitions. Applied when the
    /// engine opens, like the language.
    pub localized_lexicon_off: bool,
    /// The reader's saved share-link presets, in the order they were made. See
    /// [`SharePreset`]; normalized by [`clean_presets`] on the way in.
    pub share_presets: Vec<SharePreset>,
    /// Which of the app's addresses ([`crate::church::MIRRORS`]) the reader's
    /// share links name. Empty = the first, not stored as such: a reader who
    /// never chose keeps following the default if it ever moves.
    pub share_origin: String,
    /// Where the weekly feature tile is in its cycle (the shell's
    /// `shell/spotlight.ts`): the local Monday it was picked for, the feature's
    /// id, and whether the reader has dealt with it. `None` until the first pick.
    /// In the config so it rides in the backup and a restore does not start the
    /// cycle over. The core only carries it; the shell owns the cycle.
    pub spotlight: Option<Spotlight>,
}

/// The weekly feature tile's position — see [`Config::spotlight`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Spotlight {
    /// The local Monday of the week, `YYYY-MM-DD`.
    pub week: String,
    /// The shell's feature id (`wordStudy`, `tags`, …); an id a build does not
    /// know is simply skipped past on the next pick.
    pub id: String,
    /// Done, or opened: the chip stands down until the next week.
    #[serde(default)]
    pub done: bool,
}

/// One saved share-link preset: a name and the palette choices it restores.
///
/// The reader's CHOICES, not the finished URL. A stored link would freeze the
/// church as it read the day it was saved, so renaming a church would leave
/// every preset handing out the old name; and it would freeze availability, so a
/// preset made before a booklet was translated could never notice that it had
/// been. Rebuilding from the choices means a preset is re-checked against what
/// exists every time it is applied.
///
/// At most one of `thread` / `devotional` / `at` is set — a recipient lands on
/// one thing. All empty is the plain app link, which is a legitimate preset (a
/// language and a persona and nothing else).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharePreset {
    /// What the reader called it. Capped at [`PRESET_NAME_MAX`]; unique among
    /// this reader's presets, which is also how one is addressed for deletion.
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub thread: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub devotional: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub at: String,
    /// Empty means the link carries no language and the recipient's own device
    /// decides — a real choice, not an unset field.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lang: String,
    /// Whether the link carries the reader's church. Defaults TRUE when the key
    /// is absent, matching the palette: a hand-edited file that lost the key
    /// should keep sharing the church, not silently stop.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub church: bool,
}

fn yes() -> bool {
    true
}

fn is_yes(b: &bool) -> bool {
    *b
}

/// The longest a preset name may be — a label on a chip, not a document.
pub const PRESET_NAME_MAX: usize = 40;

/// The most presets kept. A cap because they live in the config file, which is
/// read on every boot before anything is painted.
pub const PRESET_CAP: usize = 24;

impl SharePreset {
    /// Trim and cap a preset as it arrives from a shell or a hand-edited file.
    /// Truncation counts CODE POINTS, like [`crate::church::clean`].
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

/// Clean a list of presets: drop the unnamed, dedupe by name keeping the first,
/// and cap the count. The one place a preset list is normalized, so a shell, a
/// restored backup and a hand-edited file all get the same answer.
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

/// A verse copy-shape token accepted for [`Config::copy_style`].
pub const COPY_STYLES: [&str; 3] = ["verse", "verseRef", "verseMarkdown"];

/// The most EVERYDAY reading-history entries kept (persisted + returned).
pub const HISTORY_CAP: usize = 50;

/// The most history entries kept for EACH named seating, on top of
/// [`HISTORY_CAP`]. Counted apart because a week of everyday reading is easily
/// fifty chapters, and one shared cap pushed last Sunday's passages off the
/// list before the next Sunday came — the one day they are wanted.
pub const SEATING_HISTORY_CAP: usize = 12;

/// A history entry's seating as stored: a named `session_slot` token, or empty
/// for everyday reading and for anything this build does not know.
pub fn named_slot(token: &str) -> String {
    match crate::session_slot::SessionSlot::parse(token) {
        Some(s) if s != crate::session_slot::SessionSlot::Other => s.token().to_string(),
        _ => String::new(),
    }
}

/// Trim a most-recent-first history to its caps: [`HISTORY_CAP`] everyday
/// entries and [`SEATING_HISTORY_CAP`] per named seating, order kept.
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
            localized_lexicon_off: false,
            language: String::new(),
            concept_study: String::new(),
            gospel_thread: String::new(),
            share_presets: Vec::new(),
            share_origin: String::new(),
            spotlight: None,
        }
    }
}

// On-disk form (camelCase, mode as a token). Missing fields fall back to the
// default so the file evolves additively (CLAUDE.md §Data formats).
//
// Additive cuts both ways: a key this build has never heard of must survive its
// saves too, or an older build strips it for good. Every struct here therefore
// ends in a flattened catch-all that `save_to` fills from the file it replaces.
// It cannot live on `Config`: `crates/ffi` rebuilds that value field by field
// from the shell's wire payload on every save (`wire::config_from_wire`), so an
// in-memory field would be dropped there instead. Serde matches declared fields
// first, so a key later promoted to a real field stops arriving in the catch-all
// and can never be written twice.
#[derive(Serialize, Deserialize)]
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
    /// A BTreeMap so the file is written in a stable order — a format that
    /// reshuffles itself makes every save look like a change to anything
    /// diffing it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    slots: BTreeMap<String, PaneWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sunday_service: Option<u32>,
    /// Absent → -1, "never said", not "none".
    #[serde(default = "default_bible_reads", skip_serializing_if = "is_unset_reads")]
    bible_reads: i64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    bible_reads_credited: bool,
    #[serde(default)]
    verse_per_line: bool,
    /// Absent → off, and off is not written, so a reader who never used it keeps
    /// their file unchanged.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    page_turn: bool,
    /// Absent → off, and off is not written.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    verse_numbers_sunday: bool,
    /// Absent → detection is on, and that is not written.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    service_detection_off: bool,
    /// Absent → every theme as its palette has it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    glow_themes: BTreeMap<String, bool>,
    /// Absent → off, and off is not written.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    glow_tagged: bool,
    /// Absent → the halo is drawn, and that is not written.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    glow_notes_off: bool,
    /// Absent → the halo is drawn, and that is not written.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    glow_memorized_off: bool,
    /// Absent → the ordinary strength.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    glow_strength: String,
    /// Absent → each text's own colour.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    glow_colors: BTreeMap<String, String>,
    /// Absent → the dots are drawn, and that is not written.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    weave_dots_off: bool,
    /// `default_true`, not serde's `bool` default: absent in an older file means
    /// the numbers and italics that reader has always had, not their removal.
    #[serde(default = "default_true")]
    verse_numbers: bool,
    #[serde(default = "default_true")]
    added_italics: bool,
    #[serde(default = "default_theme_token")]
    theme: String,
    /// Absent → the shipped default face, which is what that reader has been
    /// looking at.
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
    // Every `Option` below is an additive key: absent means the default given in
    // `from_wire`, and skipped rather than written null so an existing config
    // does not grow keys just because this build knows about the feature.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    church: Option<ChurchWire>,
    /// `alias`: this shipped as `strongsDeOff` when German was the only
    /// translation, and that key sits in config files on devices. Read the old
    /// spelling, write only the new one.
    #[serde(default, alias = "strongsDeOff", skip_serializing_if = "Option::is_none")]
    localized_lexicon_off: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    akjv_overlay: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    memorize_per_day: Option<u32>,
    /// Absent → no limit, and no limit is not written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    prayers_per_day: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    concept_study: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gospel_thread: Option<String>,
    /// A LIST rather than an `Option<Vec>`: absent and empty mean the same
    /// thing (no presets), and skipping it when empty keeps the key off a
    /// config that has never saved one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    share_presets: Vec<SharePreset>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    share_origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    spotlight: Option<Spotlight>,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChurchWire {
    #[serde(default)]
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    service: Option<u16>,
    #[serde(default)]
    url: String,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize)]
struct PaneWire {
    book: String,
    chapter: u16,
    /// Absent = top of the chapter, or an old writer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    verse: Option<u16>,
    /// Absent = the reader's own language.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    lang: String,
    /// A history entry's named seating; absent = everyday. See [`PaneRef::slot`].
    #[serde(default, skip_serializing_if = "String::is_empty")]
    slot: String,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

fn default_mode_token() -> String {
    StudyMode::default().token().to_string()
}
fn default_body_size() -> f64 {
    Config::default().body_size
}
/// The theme of a home that has never chosen one: Nord (maintainer,
/// 2026-11-28 — the cream-and-gold light theme "looks a little rustic").
///
/// Deliberately NOT `ThemeChoice::default()`, which stays `System`: that is
/// what a token this build cannot read falls back to (`unwrap_or_default`
/// below, and the shell's `resolvedTheme`), and an unreadable choice should
/// follow the device rather than land on a fixed dark theme. A reader whose
/// config already says `system` chose it, as far as the file can tell, and
/// keeps it.
pub const DEFAULT_THEME: ThemeChoice = ThemeChoice::Nord;

fn default_theme_token() -> String {
    DEFAULT_THEME.token().to_string()
}
/// For an on-by-default switch: an absent key must not read as "turned off".
fn default_true() -> bool {
    true
}
/// Never said, which is not the same as "none".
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

/// A copy-style token, falling back to the default on an unknown value.
fn normalize_copy_style(s: &str) -> String {
    if COPY_STYLES.contains(&s) {
        s.to_string()
    } else {
        Config::default().copy_style
    }
}
/// Clamp a finite value into `[lo, hi]`, else the fallback (guards a corrupt file).
fn clamp_or(v: f64, lo: f64, hi: f64, fallback: f64) -> f64 {
    if v.is_finite() && v >= lo && v <= hi {
        v
    } else {
        fallback
    }
}

/// The kinds of glow, each with a colour of its own: the theme's (verse
/// numbers, the divine name, psalm titles), tagged verses, verses with a
/// note, and verses being memorized.
pub const GLOW_KINDS: &[&str] = &["text", "tagged", "notes", "memorized"];

/// The strengths a glow can be set to above the ordinary one, which is the
/// empty token. A list, so a third level is a token and not a second switch.
pub const GLOW_STRENGTHS: &[&str] = &["high"];

/// `token` if it is one of [`GLOW_STRENGTHS`], else empty: a strength this
/// build does not know reads as the ordinary one.
pub fn glow_strength(token: &str) -> String {
    if GLOW_STRENGTHS.contains(&token) {
        token.to_string()
    } else {
        String::new()
    }
}

/// The colours a glow can be drawn in: the six a plan may wear
/// ([`crate::plan::COLORS`]), which every theme carries tuned to its own
/// paper.
pub const GLOW_COLORS: &[&str] = crate::plan::COLORS;

/// `colors` with only the kinds and colours this build knows: anything else
/// reads as not chosen.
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
            // Guard against a corrupt / absurd size.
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
                })
                .collect(),
            // Clamp: shells index panes with this.
            active: if n_panes == 0 { 0 } else { w.active_pane.min(n_panes - 1) },
            // `bible_reads` used to be the whole count, a finished map included
            // once credited. Now the map's pass is counted by the map, so a credited
            // pass is taken back out of the hand count, once: the flag goes with it.
            // An older build that credits again sets the flag again, and this
            // undoes that again, so the two cannot drift.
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
                        },
                    )
                })
                .collect(),
            verse_per_line: w.verse_per_line,
            page_turn: w.page_turn,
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
            // A face this build does not ship (hand-edited, or a later build's
            // face) falls back to the default rather than to nothing.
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
                    })
                    .collect(),
            ),
            localized_lexicon_off: w.localized_lexicon_off.unwrap_or(false),
            akjv_overlay: w.akjv_overlay.unwrap_or(false),
            memorize_per_day: w.memorize_per_day.unwrap_or(Config::default().memorize_per_day),
            prayers_per_day: w.prayers_per_day.unwrap_or(0),
            // A language this build does not ship reads as "follow the device",
            // not English.
            language: match w.language.as_deref() {
                Some(code) if crate::i18n::Lang::ALL.iter().any(|l| l.code() == code) => code.to_string(),
                _ => String::new(),
            },
            // An id, not a token: whether the plan still exists is answered at
            // use (a stale id reads as normal mode), so nothing validates here.
            concept_study: w.concept_study.map(|s| s.trim().to_string()).unwrap_or_default(),
            gospel_thread: w.gospel_thread.map(|s| s.trim().to_string()).unwrap_or_default(),
            // Normalized on the way IN, so a hand-edited file and a restored
            // backup get exactly what a shell's save gets.
            share_presets: clean_presets(&w.share_presets),
            spotlight: w.spotlight,
            // One of ours or nothing: a hand-edited address is not shared.
            share_origin: crate::church::clean_share_origin(w.share_origin.as_deref().unwrap_or("")),
            // A minute outside the day is corrupt; read it as "never set".
            sunday_service: w.sunday_service.filter(|m| *m < 24 * 60),
            church: w
                .church
                .map(|c| Church {
                    name: c.name.trim().to_string(),
                    // Same clamp as `sunday_service`.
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
                            extra: Map::new(),
                        },
                    )
                })
                .collect(),
            verse_per_line: self.verse_per_line,
            page_turn: self.page_turn,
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
                // History is a list of places, not of panes: no language.
                .map(|p| PaneWire {
                    book: p.book,
                    chapter: p.chapter,
                    verse: None,
                    lang: String::new(),
                    slot: named_slot(&p.slot),
                    extra: Map::new(),
                })
                .collect(),
            localized_lexicon_off: Some(self.localized_lexicon_off),
            akjv_overlay: Some(self.akjv_overlay),
            memorize_per_day: Some(self.memorize_per_day),
            prayers_per_day: Some(self.prayers_per_day).filter(|n| *n > 0),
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

/// Copy the unknown keys of the file being replaced onto the settings about to
/// be written over it — object, church and each pane (see [`ConfigWire`]).
///
/// A pane keeps its unknown keys only when the pane in the same slot is still
/// the same chapter: those lists are regenerated from the shell's state, so
/// there is no identity to match on, and anything else is dropped rather than
/// attached to a passage it was never about.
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

/// The per-user config directory for this app, per platform:
/// - Windows: `%APPDATA%\plumbline`
/// - macOS: `$HOME/Library/Application Support/plumbline`
/// - other Unix: `$XDG_CONFIG_HOME/plumbline` (else `$HOME/.config/plumbline`)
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

/// The config file path (`<config_dir>/config.json`).
pub fn config_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("config.json"))
}

/// Load the config at `path`, returning `(config, first_run)`; `first_run` is
/// true only when no file existed. An unreadable file loads as the default with
/// `first_run = false`, and an unparseable one is moved aside first so the next
/// save cannot write defaults over it (see [`crate::store::move_damaged_aside`]).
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

/// Atomically write the config to `path`, keeping any key the file already there
/// carries that this build does not understand (see [`ConfigWire`]). Unparseable
/// bytes yield nothing to keep, and [`load_from`] has already moved them aside.
pub fn save_to(path: impl AsRef<Path>, config: &Config) -> Result<(), Error> {
    let path = path.as_ref();
    let mut wire = config.to_wire();
    if let Some(old) = std::fs::read(path).ok().and_then(|b| serde_json::from_slice::<ConfigWire>(&b).ok()) {
        carry_unknown(old, &mut wire);
    }
    let json = serde_json::to_string_pretty(&wire).map(|s| s + "\n").map_err(|e| Error::Parse(e.to_string()))?;
    crate::store::write_atomic(path, &json)
}

/// Load the config from the platform config path. Falls back to the default
/// (as first-run) when no config directory can be resolved.
pub fn load() -> (Config, bool) {
    match config_path() {
        Some(p) => load_from(p),
        None => (Config::default(), true),
    }
}

/// Save the config to the platform config path. A no-op when no config
/// directory resolves.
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

    /// What [`clean_presets`] refuses, and why each one matters.
    ///
    /// The config file is the least trusted input the app reads after a query
    /// string — it survives backups, hand edits and older builds — and every rule
    /// here is one that would otherwise reach the share palette as a broken row:
    /// an unnamed preset is a chip with no label, a duplicate name is two chips
    /// that delete each other, and an unknown persona token would put a value in
    /// the link that no recipient's app can read.
    #[test]
    fn preset_cleaning_refuses_what_would_break_the_palette() {
        let named = |n: &str| SharePreset { name: n.to_string(), ..SharePreset::default() };

        // Unnamed (or whitespace-only) is dropped: the name IS the handle.
        assert_eq!(clean_presets(&[named(""), named("   ")]).len(), 0);

        // Deduped by name, first wins — the name addresses a preset for deletion,
        // so two of them would make "delete" ambiguous.
        let dupes = clean_presets(&[
            SharePreset { thread: "Kept".to_string(), ..named("One") },
            SharePreset { thread: "Dropped".to_string(), ..named("One") },
        ]);
        assert_eq!(dupes.len(), 1);
        assert_eq!(dupes[0].thread, "Kept");

        // Trimmed and capped in CODE POINTS, so a cap can never split a character
        // and leave a lone surrogate on a chip.
        let long = clean_presets(&[named(&format!("  {}  ", "\u{1F600}".repeat(PRESET_NAME_MAX + 10)))]);
        assert_eq!(long[0].name.chars().count(), PRESET_NAME_MAX);
        assert!(!long[0].name.contains('\u{FFFD}'));

        // Capped, so a config file cannot grow without bound — it is read on
        // every boot before anything is painted.
        let many: Vec<SharePreset> = (0..PRESET_CAP + 10).map(|i| named(&format!("p{i}"))).collect();
        assert_eq!(clean_presets(&many).len(), PRESET_CAP);
    }

    /// An absent `church` key reads as TRUE, matching the palette's own default.
    /// A hand-edited file that lost the key should keep sharing the church rather
    /// than silently stop, and `false` must still survive as a deliberate choice.
    #[test]
    fn a_preset_missing_its_church_key_still_carries_the_church() {
        let with_key: SharePreset = serde_json::from_str(r#"{"name":"a","church":false}"#).unwrap();
        assert!(!with_key.church);
        let without: SharePreset = serde_json::from_str(r#"{"name":"a"}"#).unwrap();
        assert!(without.church, "absent must not read as false");
        // And `true` is skipped on the way out, so the common case adds no key.
        let json = serde_json::to_string(&without).unwrap();
        assert!(!json.contains("church"), "{json}");
        assert!(serde_json::to_string(&with_key).unwrap().contains("\"church\":false"));
    }

    /// The old counter folded a finished map into the hand count and flagged it
    /// credited. The map now counts its own passes, so loading takes that one back
    /// out — once, or the reader loses a read on every launch.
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
                PaneRef { book: "John".into(), chapter: 3, verse: Some(16), lang: String::new(), slot: String::new() },
                PaneRef { book: "Rom".into(), chapter: 8, verse: None, lang: String::new(), slot: String::new() },
            ],
            active: 1,
            // Every field here is set away from its default: a default value is
            // skipped on the wire, so it would round-trip even through a key
            // that is never written or never read.
            bible_reads: 7,
            // Retired: loading converts it away, so it cannot round-trip — see
            // `a_credited_map_pass_leaves_the_hand_count`.
            bible_reads_credited: false,
            slots: BTreeMap::from([(
                "sunday-morning".to_string(),
                PaneRef { book: "Ps".into(), chapter: 23, verse: Some(4), lang: String::new(), slot: String::new() },
            )]),
            verse_per_line: true,
            page_turn: true,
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
            // Two *different* non-default faces: equal values would round-trip
            // even if one axis carried the other's.
            text_font: Font::FiraCode,
            chrome_font: Font::Inter,
            copy_style: "verseMarkdown".to_string(),
            side_margin: 40.0,
            line_spacing: 1.6,
            history: vec![
                PaneRef { book: "Gen".into(), chapter: 1, verse: None, lang: String::new(), slot: String::new() },
                PaneRef { book: "Rom".into(), chapter: 8, verse: None, lang: String::new(), slot: String::new() },
            ],
            akjv_overlay: true,
            memorize_per_day: 25,
            prayers_per_day: 5,
            language: "de".to_string(),
            concept_study: "run-grace".to_string(),
            gospel_thread: "My Gospel Walk".to_string(),
            // Two presets, not one: a list that round-trips its first element
            // and drops the rest would pass with one. Each carries a DIFFERENT
            // destination so a builder that writes the same field for all three
            // cannot pass either.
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
                    // Church OFF, which is the non-default: it must survive, or a
                    // preset made deliberately without a church grows one back.
                    church: false,
                    ..SharePreset::default()
                },
            ],
            localized_lexicon_off: true,
            // The non-default address, which is the one that must survive.
            share_origin: "https://plumblinebible.ch/".to_string(),
            spotlight: Some(Spotlight { week: "2026-10-26".into(), id: "tags".into(), done: true }),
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

    /// A scratch config dir for one test (unique per test + process).
    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("plumbline-cfg-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Fails if a damaged config is not moved aside before the next save: it
    /// loads as the default and the save overwrites it, taking the reader's
    /// history, panes and church with it.
    #[test]
    fn damaged_config_is_moved_aside_before_the_next_save() {
        let dir = scratch("rescue");
        let path = dir.join("config.json");
        let bad = dir.join("config.json.bad");
        // Truncated mid-write: valid prefix, no closing brace.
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

        // The save must now write a fresh, valid file without clobbering the rescue.
        save_to(&path, &cfg).unwrap();
        assert_eq!(std::fs::read_to_string(&bad).unwrap(), damaged, "the save clobbered the rescue");
        let (back, first_run) = load_from(&path);
        assert!(!first_run);
        assert_eq!(back, cfg);

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The rescue is the original one: a second failure is usually the same
    /// damage saved back out, and must not replace the copy that still holds
    /// the reader's data.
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

    /// An empty file has nothing in it to recover, so it must not spend the one
    /// `.bad` slot that real damage will need.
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

    /// `akjvOverlay` must survive a load/save/load: this is the key spelling the
    /// shell writes, and a save that dropped it would turn the reader's overlay
    /// back off next launch. Absent still means off.
    #[test]
    fn akjv_overlay_survives_a_load_save_load() {
        let dir = scratch("akjv");
        let path = dir.join("config.json");

        // As the shell writes it.
        std::fs::write(&path, r#"{"studyMode":"simple","akjvOverlay":true}"#).unwrap();
        let (cfg, first_run) = load_from(&path);
        assert!(!first_run);
        assert!(cfg.akjv_overlay, "the shells' akjvOverlay never reached Config");

        // Check the bytes, not just the struct: the next launch reads the file.
        save_to(&path, &cfg).unwrap();
        let json = std::fs::read_to_string(&path).unwrap();
        assert!(json.contains(r#""akjvOverlay": true"#), "the save dropped akjvOverlay: {json}");
        let (back, _) = load_from(&path);
        assert!(back.akjv_overlay, "the overlay was off again after a restart");

        // Absent → off.
        std::fs::write(&path, r#"{"studyMode":"simple"}"#).unwrap();
        assert!(!load_from(&path).0.akjv_overlay);

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The active concept study's plan id must survive a load/save/load, or a
    /// save drops the reader out of a days-long sweep on the next launch. Absent
    /// The weekly feature tile's position goes through the file as a whole and
    /// is absent until the first pick — a shell writing it through a build that
    /// did not carry it is how it got lost the first time (the spotlight spec).
    #[test]
    fn the_spotlight_position_survives_a_load_save_load() {
        let dir = scratch("spotlight");
        let path = dir.join("config.json");

        std::fs::write(&path, r#"{"studyMode":"simple","spotlight":{"week":"2026-10-26","id":"tags","done":true}}"#)
            .unwrap();
        let (cfg, _) = load_from(&path);
        assert_eq!(cfg.spotlight, Some(Spotlight { week: "2026-10-26".into(), id: "tags".into(), done: true }));

        save_to(&path, &cfg).unwrap();
        let json = std::fs::read_to_string(&path).unwrap();
        assert!(json.contains(r#""id": "tags""#), "the save dropped the spotlight: {json}");
        assert_eq!(load_from(&path).0.spotlight, cfg.spotlight);

        // `done` is optional in the file; absent means not yet.
        std::fs::write(&path, r#"{"studyMode":"simple","spotlight":{"week":"2026-10-26","id":"search"}}"#).unwrap();
        assert!(!load_from(&path).0.spotlight.unwrap().done);

        // Never picked: absent, and not written.
        std::fs::write(&path, r#"{"studyMode":"simple"}"#).unwrap();
        let (cfg, _) = load_from(&path);
        assert!(cfg.spotlight.is_none());
        save_to(&path, &cfg).unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains("spotlight"), "unset must not write the key");
    }

    /// means normal reading mode; the value is trimmed but never validated away.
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

        // Absent → normal mode, and the key is not written when empty.
        std::fs::write(&path, r#"{"studyMode":"simple"}"#).unwrap();
        let (cfg, _) = load_from(&path);
        assert!(cfg.concept_study.is_empty());
        save_to(&path, &cfg).unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains("conceptStudy"), "empty must not write the key");

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Forward compatibility: the on-disk formats evolve additively (CLAUDE.md
    /// §Data formats), so a key an older build drops is dropped for good.
    /// Settings save on nearly every interaction, so this file strips fastest.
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

        // A second load/save is still lossless — the keys are not one-shot.
        let (cfg, _) = load_from(&path);
        save_to(&path, &cfg).unwrap();
        let back: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(back["lectionary"], "acna");
        assert_eq!(back["openPanes"][0]["scroll"], 0.4);

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A pane's text language survives the file, and its absence still means
    /// "the reader's own" — the additive rule applied to the field that makes
    /// German-beside-English reopen as German beside English.
    #[test]
    fn a_pane_carries_its_own_text_language() {
        let dir = scratch("panelang");
        let path = dir.join("config.json");
        let cfg = Config {
            panes: vec![
                PaneRef { book: "John".into(), chapter: 3, verse: None, lang: String::new(), slot: String::new() },
                PaneRef { book: "John".into(), chapter: 3, verse: None, lang: "de".into(), slot: String::new() },
            ],
            ..Config::default()
        };
        save_to(&path, &cfg).unwrap();

        let written: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        // The English pane writes no key, so a file from before this feature and
        // one from a reader who never used it are the same bytes.
        assert_eq!(written["openPanes"][0]["lang"], Value::Null);
        assert_eq!(written["openPanes"][1]["lang"], "de");

        let (back, _) = load_from(&path);
        assert_eq!(back.panes, cfg.panes);

        // A file written before panes had languages reads as the reader's own.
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
  "theme": "nord",
  "textFont": "eb-garamond",
  "chromeFont": "eb-garamond",
  "copyStyle": "verseRef",
  "sideMargin": 28.0,
  "lineSpacing": 1.35,
  "history": [],
  "localizedLexiconOff": false,
  "akjvOverlay": false,
  "memorizePerDay": 10
}
"#
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A history entry keeps the seating it was read in across a save, and the
    /// seatings are capped apart from everyday reading — so a week of chapters
    /// cannot push last Sunday off the list. Fails against the defect: `slot`
    /// was not a field, so a save dropped it and every entry came back everyday.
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
        };
        // Sixty everyday chapters on top, then last Sunday's twenty beneath.
        let mut history: Vec<PaneRef> = (1..=60).map(|c| entry(c, "")).collect();
        history.extend((61..=80).map(|c| entry(c, "sunday-morning")));
        history.push(entry(81, "a-later-builds-seating"));
        save_to(&path, &Config { history, ..Config::default() }).unwrap();
        let (back, _) = load_from(&path);
        let of = |slot: &str| back.history.iter().filter(|p| p.slot == slot).map(|p| p.chapter).collect::<Vec<_>>();
        assert_eq!(of("sunday-morning"), (61..=72).collect::<Vec<_>>(), "the seating's newest twelve");
        // The unknown seating reads as everyday, and everyday is capped at fifty.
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
        assert!(text.contains("\"verseNumbersSunday\": true"));
        assert!(load_from(&path).0.verse_numbers_sunday);
        assert!(text.contains("\"serviceDetectionOff\": true"));
        assert!(load_from(&path).0.service_detection_off);
        assert!(text.contains("\"sundayService\": 630"));
        let (back, _) = load_from(&path);
        assert!(back.page_turn);
        assert_eq!(back.sunday_service, Some(630));

        // A minute outside the day reads as never-set.
        std::fs::write(&path, r#"{"sundayService": 4000}"#).unwrap();
        assert_eq!(load_from(&path).0.sunday_service, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn absurd_size_and_bad_mode_fall_back() {
        let path = std::env::temp_dir().join(format!("plumbline-cfg-bad-{}.json", std::process::id()));
        std::fs::write(&path, r#"{"studyMode":"wat","bodySize":9000}"#).unwrap();
        let (cfg, first) = load_from(&path);
        assert!(!first); // a damaged file is not a fresh first run
        assert_eq!(cfg.mode, StudyMode::Simple);
        assert_eq!(cfg.body_size, Config::default().body_size);
        let _ = std::fs::remove_file(&path);
    }
    #[test]
    fn language_is_a_choice_or_the_device_s_and_never_an_invented_one() {
        let dir = scratch("language");
        let path = dir.join("config.json");

        // Absent: follow the device, not "en" — writing that on the first locale
        // resolve would freeze a German reader into English.
        assert_eq!(Config::default().language, "");

        // A language this build ships round-trips through the file.
        let picked = Config { language: "de".to_string(), ..Config::default() };
        save_to(&path, &picked).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains("\"language\": \"de\""));
        assert_eq!(load_from(&path).0.language, "de");

        // One it does not ship reads as "follow the device".
        std::fs::write(&path, r#"{"language":"it"}"#).unwrap();
        assert_eq!(load_from(&path).0.language, "");
        std::fs::write(&path, "{}").unwrap();
        assert_eq!(load_from(&path).0.language, "");
    }
}

#[cfg(test)]
mod review_tests {
    use super::*;

    /// Shells index panes with `active`, so a corrupt/stale value must come back
    /// clamped.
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
