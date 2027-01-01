use serde::{Deserialize, Serialize};

use plumbline_core::church;
use plumbline_core::config::{Config, PaneRef, StudyMode};
use plumbline_core::corpus::{Corpus, Token, Verse};
use plumbline_core::font::Font;
use plumbline_core::hymnal;
use plumbline_core::i18n;
use plumbline_core::memory;
use plumbline_core::panel::{Block, Color, PanelLink, Run};
use plumbline_core::reading;
use plumbline_core::reference::VRef;
use plumbline_core::search::{SearchAnswer, SearchHit};
use plumbline_core::strongs::StrongsEntry;
use plumbline_core::tag::{LoadedTag, TagTarget};
use plumbline_core::theme::ThemeChoice;
use plumbline_core::thread::LoadedThread;
use plumbline_core::weave::LoadedWeave;
use plumbline_layout::{DisplayList, Hit, ItemKind, Row};

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Toc {
    pub books: Vec<TocBook>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TocBook {
    pub id: &'static str,
    pub name: String,
    pub chapters: u16,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireToken {
    pub pre: String,
    pub word: String,
    pub post: String,
    pub render: String,
    pub flags: u32,
    pub strongs: Vec<String>,
}

pub fn token_to_wire(t: &Token) -> WireToken {
    WireToken {
        pre: t.pre.clone(),
        word: t.word.clone(),
        post: t.post.clone(),
        render: t.render(),
        flags: t.flags,
        strongs: t.strongs.clone(),
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireVerse {
    pub reference: String,
    pub display: String,
    pub body: String,
    pub title: String,
    pub tokens: Vec<WireToken>,
}

pub fn verse_to_wire(v: &Verse) -> WireVerse {
    let vref = v.vref();
    WireVerse {
        reference: vref.ref_key(),
        display: vref.display(),
        body: v.body(),
        title: v.title(),
        tokens: v.tokens.iter().map(token_to_wire).collect(),
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireDisplayList {
    pub width: f32,
    pub height: f32,
    pub rtl: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub mark_scale: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub greek_scale: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub roman_scale: Option<f32>,
    pub items: Vec<WireItem>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireItem {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub text: String,
    pub kind: &'static str,
    pub verse: Option<String>,
    pub verse_display: Option<String>,
    pub token_index: Option<u32>,
    pub verse_number: Option<u16>,
    pub flags: u32,
    pub strongs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub row: Option<&'static str>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub part: Option<&'static str>,
}

fn row_to_wire(row: Row) -> Option<&'static str> {
    (row != Row::Bible).then(|| row.token())
}

pub fn display_list_to_wire(dl: &DisplayList) -> WireDisplayList {
    let items = dl
        .items
        .iter()
        .map(|it| {
            let (kind, verse, verse_display, token_index, verse_number) = match &it.kind {
                ItemKind::VerseNumber(n) => ("verseNumber", None, None, None, Some(*n)),
                ItemKind::Word { verse, token_index } => {
                    ("word", Some(verse.ref_key()), Some(verse.display()), Some(*token_index), None)
                }
                ItemKind::Mark { verse } => ("mark", Some(verse.ref_key()), None, None, None),
            };
            WireItem {
                x: it.x,
                y: it.y,
                w: it.w,
                h: it.h,
                text: it.text.clone(),
                kind,
                verse,
                verse_display,
                token_index,
                verse_number,
                flags: it.flags,
                strongs: it.strongs.clone(),
                row: row_to_wire(it.row),
                links: it.links.clone(),
                part: it.part.token(),
            }
        })
        .collect();
    WireDisplayList {
        width: dl.width,
        height: dl.height,
        rtl: dl.rtl,
        mark_scale: (dl.mark_scale > 0.0).then_some(dl.mark_scale),
        greek_scale: (dl.mark_scale > 0.0 && dl.original_scale != 1.0).then_some(dl.original_scale),
        roman_scale: (dl.mark_scale > 0.0 && dl.roman_scale != 1.0).then_some(dl.roman_scale),
        items,
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireHit {
    pub verse: String,
    pub display: String,
    pub token_index: u32,
    pub strongs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub row: Option<&'static str>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<u16>,
}

pub fn hit_to_wire(h: &Hit) -> WireHit {
    WireHit {
        verse: h.verse.ref_key(),
        display: h.verse.display(),
        token_index: h.token_index,
        strongs: h.strongs.clone(),
        row: row_to_wire(h.row),
        links: h.links.clone(),
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireStrongs {
    pub code: String,
    pub lemma: Option<String>,
    pub xlit: Option<String>,
    pub pron: Option<String>,
    pub deriv: Option<String>,
    pub def: Option<String>,
    pub kjv: Option<String>,
}

pub fn strongs_to_wire(code: &str, e: &StrongsEntry) -> WireStrongs {
    WireStrongs {
        code: code.to_string(),
        lemma: e.lemma.clone(),
        xlit: e.xlit.clone(),
        pron: e.pron.clone(),
        deriv: None,
        def: None,
        kjv: None,
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Occurrences {
    pub code: String,
    pub total: usize,
    pub capped: bool,
    pub verses: Vec<String>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireWordCode {
    pub code: String,
    pub count: usize,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireWordCodes {
    pub word: String,
    pub codes: Vec<WireWordCode>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum WireSearch {
    Goto { book: String, chapter: u16, verse: Option<u16>, display: String },
    Hits { how: String, total: usize, capped: bool, hits: Vec<WireSearchHit>, counts: WireMatchCounts },
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireMatchCounts {
    pub exact: usize,
    pub forms: usize,
    pub similar: usize,
}

impl From<plumbline_core::search::MatchCounts> for WireMatchCounts {
    fn from(c: plumbline_core::search::MatchCounts) -> Self {
        WireMatchCounts { exact: c.exact, forms: c.forms, similar: c.similar }
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireSearchPanel {
    pub blocks: Vec<WireBlock>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub counts: Option<WireMatchCounts>,
}

pub fn search_blocks_to_wire(sb: plumbline_core::panel::SearchBlocks) -> WireSearchPanel {
    WireSearchPanel { blocks: blocks_to_wire(sb.blocks).blocks, counts: sb.counts.map(Into::into) }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireSearchHit {
    pub verse: String,
    pub display: String,
    pub note: bool,
    pub why: String,
}

fn search_hit_to_wire(h: &SearchHit) -> WireSearchHit {
    WireSearchHit { verse: h.vref.ref_key(), display: h.vref.display(), note: h.note, why: h.why.clone() }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WireThreads {
    pub threads: Vec<WireThread>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireThread {
    pub name: String,
    pub notes: String,
    pub opening: String,
    pub closing: String,
    pub created: String,
    pub entries: Vec<WireThreadEntry>,
    pub lang: Option<String>,
    pub gospel_default: bool,
    pub outline: Vec<WireOutlineBlock>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireOutlineBlock {
    pub kind: &'static str,
    pub text: String,
    pub entry: Option<usize>,
}

pub fn outline_to_wire(t: &plumbline_core::thread::Thread) -> Vec<WireOutlineBlock> {
    use plumbline_core::thread::OutlineBlock;
    let mut claimed = vec![false; t.entries.len()];
    t.outline
        .iter()
        .filter_map(|b| match b {
            OutlineBlock::Heading { text } => {
                Some(WireOutlineBlock { kind: "heading", text: text.clone(), entry: None })
            }
            OutlineBlock::Point { text } => Some(WireOutlineBlock { kind: "point", text: text.clone(), entry: None }),
            OutlineBlock::Passage { ref_key, added } => {
                let i = t
                    .entries
                    .iter()
                    .enumerate()
                    .position(|(i, e)| !claimed[i] && e.added == *added && e.vref.ref_key() == *ref_key)?;
                claimed[i] = true;
                Some(WireOutlineBlock { kind: "passage", text: String::new(), entry: Some(i) })
            }
        })
        .collect()
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireThreadEntry {
    pub verse: String,
    pub display: String,
    pub span: [u16; 2],
    pub text: Vec<String>,
    pub note: Option<String>,
    pub added: String,
    pub end: Option<u16>,
}

pub fn threads_to_wire(loaded: &[LoadedThread]) -> WireThreads {
    WireThreads {
        threads: loaded
            .iter()
            .map(|lt| {
                let t = &lt.thread;
                WireThread {
                    name: t.name.clone(),
                    notes: t.notes.clone(),
                    opening: t.opening.clone(),
                    closing: t.closing.clone(),
                    created: t.created.clone(),
                    entries: t
                        .entries
                        .iter()
                        .map(|e| WireThreadEntry {
                            verse: e.vref.ref_key(),
                            display: e.vref.display(),
                            span: [e.span.0, e.span.1],
                            text: e.text.clone(),
                            note: e.note.clone(),
                            added: e.added.clone(),
                            end: e.end,
                        })
                        .collect(),
                    lang: t.lang.clone(),
                    gospel_default: t.gospel_default,
                    outline: outline_to_wire(t),
                }
            })
            .collect(),
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WireTags {
    pub tags: Vec<WireTag>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireTag {
    pub name: String,
    pub created: String,
    pub category: Option<String>,
    pub members: Vec<WireTagMember>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireTagMember {
    pub kind: &'static str,
    pub verse: Option<String>,
    pub display: Option<String>,
    pub strongs: Option<String>,
    pub note: Option<String>,
    pub added: String,
}

pub fn tags_to_wire(loaded: &[LoadedTag]) -> WireTags {
    WireTags {
        tags: loaded
            .iter()
            .map(|lt| {
                let t = &lt.tag;
                WireTag {
                    name: t.name.clone(),
                    created: t.created.clone(),
                    category: t.category.clone(),
                    members: t
                        .members
                        .iter()
                        .map(|m| {
                            let (kind, verse, display, strongs) = match &m.target {
                                TagTarget::Verse(v) => ("verse", Some(v.ref_key()), Some(v.display()), None),
                                TagTarget::Concept(c) => ("concept", None, None, Some(c.clone())),
                            };
                            WireTagMember {
                                kind,
                                verse,
                                display,
                                strongs,
                                note: m.note.clone(),
                                added: m.added.clone(),
                            }
                        })
                        .collect(),
                }
            })
            .collect(),
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireXrefs {
    pub verse: String,
    pub partners: Vec<WireXrefPartner>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireXrefPartner {
    pub verse: String,
    pub display: String,
    pub weave: String,
}

pub fn verse_xrefs_to_wire(loaded: &[LoadedWeave], vref: &VRef) -> WireXrefs {
    let mut partners = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for lw in loaded {
        for l in &lw.weave.links {
            let other = if &l.a == vref {
                Some(&l.b)
            } else if &l.b == vref {
                Some(&l.a)
            } else {
                None
            };
            if let Some(p) = other {
                if seen.insert(p.clone()) {
                    partners.push(WireXrefPartner {
                        verse: p.ref_key(),
                        display: p.display(),
                        weave: lw.weave.name.clone(),
                    });
                }
            }
        }
    }
    WireXrefs { verse: vref.ref_key(), partners }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireSuggestedWeaves {
    pub suggested: Vec<WireSuggestedWeave>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireSuggestedWeave {
    pub index: usize,
    pub name: String,
    pub kind: &'static str,
    pub notes: String,
    pub links: Vec<WireSuggestedLink>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireSuggestedLink {
    pub a: String,
    pub a_display: String,
    pub b: String,
    pub b_display: String,
    pub label: String,
}

pub fn suggested_weaves_to_wire(loaded: &[LoadedWeave]) -> WireSuggestedWeaves {
    let suggested = loaded
        .iter()
        .filter(|lw| plumbline_core::weave::is_suggested(lw))
        .enumerate()
        .map(|(index, lw)| WireSuggestedWeave {
            index,
            name: lw.weave.name.clone(),
            kind: lw.weave.kind.token(),
            notes: lw.weave.own_notes().to_string(),
            links: lw
                .weave
                .links
                .iter()
                .map(|l| WireSuggestedLink {
                    a: l.a.ref_key(),
                    a_display: l.a.display(),
                    b: l.b.ref_key(),
                    b_display: l.b.display(),
                    label: l.label.clone(),
                })
                .collect(),
        })
        .collect();
    WireSuggestedWeaves { suggested }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireVerseNotes {
    pub verse: String,
    pub notes: Vec<String>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireWeaves {
    pub weaves: Vec<WireWeave>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireWeave {
    pub index: usize,
    pub name: String,
    pub kind: &'static str,
    pub kind_label: &'static str,
    pub notes: String,
    pub notes_source: &'static str,
    pub created: String,
    pub approved: bool,
    pub suggested: bool,
    pub links: Vec<WireWeaveLink>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireWeaveLink {
    pub a: String,
    pub a_display: String,
    pub b: String,
    pub b_display: String,
    pub label: String,
    pub approved: bool,
    pub span_a: Option<[u16; 2]>,
    pub span_b: Option<[u16; 2]>,
    pub resolved: bool,
}

pub fn weaves_to_wire(loaded: &[LoadedWeave], corpus: &Corpus) -> WireWeaves {
    WireWeaves {
        weaves: loaded
            .iter()
            .enumerate()
            .map(|(index, lw)| {
                let w = &lw.weave;
                WireWeave {
                    index,
                    name: w.name.clone(),
                    kind: w.kind.token(),
                    kind_label: w.kind.label(),
                    notes: w.own_notes().to_string(),
                    notes_source: w.notes_source.token(),
                    created: w.created.clone(),
                    approved: w.approved,
                    suggested: plumbline_core::weave::is_suggested(lw),
                    links: w
                        .links
                        .iter()
                        .map(|l| WireWeaveLink {
                            a: l.a.ref_key(),
                            a_display: l.a.display(),
                            b: l.b.ref_key(),
                            b_display: l.b.display(),
                            label: l.label.clone(),
                            approved: l.approved,
                            span_a: l.span_a.map(|(lo, hi)| [lo, hi]),
                            span_b: l.span_b.map(|(lo, hi)| [lo, hi]),
                            resolved: corpus.verse(&l.a).is_some() && corpus.verse(&l.b).is_some(),
                        })
                        .collect(),
                }
            })
            .collect(),
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireLinkPairs {
    pub pairs: Vec<WireLinkPair>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireLinkPair {
    pub a: String,
    pub a_book: String,
    pub a_chapter: u16,
    pub a_verse: u16,
    pub b: String,
    pub b_book: String,
    pub b_chapter: u16,
    pub b_verse: u16,
    pub resolved: bool,
}

pub fn link_pairs_to_wire(loaded: &[LoadedWeave], corpus: &Corpus) -> WireLinkPairs {
    WireLinkPairs {
        pairs: plumbline_core::weave::link_pairs(loaded)
            .into_iter()
            .map(|(a, b)| {
                let resolved = corpus.verse(&a).is_some() && corpus.verse(&b).is_some();
                WireLinkPair {
                    a: a.ref_key(),
                    a_book: a.book,
                    a_chapter: a.chapter,
                    a_verse: a.verse,
                    b: b.ref_key(),
                    b_book: b.book,
                    b_chapter: b.chapter,
                    b_verse: b.verse,
                    resolved,
                }
            })
            .collect(),
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireCanonSegments {
    pub segments: Vec<WireCanonSegment>,
    pub ot_nt_divide: usize,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireCanonSegment {
    pub label: String,
    pub first: usize,
    pub last: usize,
}

pub fn canon_segments_to_wire() -> WireCanonSegments {
    WireCanonSegments {
        segments: plumbline_core::reference::CANON_SEGMENTS
            .iter()
            .map(|&(label, first, last)| WireCanonSegment {
                label: plumbline_core::reference::segment_label(label, plumbline_core::i18n::active()),
                first,
                last,
            })
            .collect(),
        ot_nt_divide: plumbline_core::reference::OT_NT_DIVIDE,
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireChordMap {
    pub pairs: Vec<WireChordPair>,
    pub max: u32,
    pub ot_nt_divide: usize,
    pub book_count: usize,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireChordPair {
    pub a: usize,
    pub b: usize,
    pub count: u32,
}

pub fn chord_map_to_wire(loaded: &[LoadedWeave]) -> WireChordMap {
    let (pairs, max) = plumbline_core::weave::chord_pairs(loaded);
    WireChordMap {
        pairs: pairs.into_iter().map(|(a, b, count)| WireChordPair { a, b, count }).collect(),
        max,
        ot_nt_divide: plumbline_core::reference::OT_NT_DIVIDE,
        book_count: plumbline_core::canon::BOOKS.len(),
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireConstellation {
    pub lanes: Vec<WireConstellationLane>,
    pub n_pins: usize,
    pub free_total: usize,
    pub page: usize,
    pub max_page: usize,
    pub caption: String,
    pub lane_capacity: usize,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireConstellationLane {
    pub weave_index: usize,
    pub name: String,
    pub pinned: bool,
    pub nodes: Vec<WireConstellationNode>,
    pub edges: Vec<WireConstellationEdge>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireConstellationNode {
    pub x: f32,
    pub lane_frac: f32,
    pub size: f32,
    pub ref_key: String,
    pub book: String,
    pub chapter: u16,
    pub verse: u16,
    pub display: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireConstellationEdge {
    pub a_x: f32,
    pub a_lane_frac: f32,
    pub b_x: f32,
    pub b_lane_frac: f32,
}

pub fn constellation_to_wire(
    loaded: &[LoadedWeave],
    corpus: &Corpus,
    page: usize,
    pins: &[usize],
) -> WireConstellation {
    let c = plumbline_core::weave::constellation(loaded, corpus, page, pins);
    WireConstellation {
        lanes: c
            .lanes
            .into_iter()
            .map(|l| WireConstellationLane {
                weave_index: l.weave_index,
                name: l.name,
                pinned: l.pinned,
                nodes: l
                    .nodes
                    .into_iter()
                    .map(|n| WireConstellationNode {
                        x: n.x,
                        lane_frac: n.lane_frac,
                        size: n.size,
                        ref_key: n.ref_key,
                        book: n.book,
                        chapter: n.chapter,
                        verse: n.verse,
                        display: n.display,
                    })
                    .collect(),
                edges: l
                    .edges
                    .into_iter()
                    .map(|e| WireConstellationEdge {
                        a_x: e.a_x,
                        a_lane_frac: e.a_lane_frac,
                        b_x: e.b_x,
                        b_lane_frac: e.b_lane_frac,
                    })
                    .collect(),
            })
            .collect(),
        n_pins: c.n_pins,
        free_total: c.free_total,
        page: c.page,
        max_page: c.max_page,
        caption: c.caption,
        lane_capacity: c.lane_capacity,
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WirePanel {
    pub blocks: Vec<WireBlock>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum WireBlock {
    Section {
        title: String,
        mark_glyph: Option<String>,
        mark_color: Option<&'static str>,
    },
    Para {
        runs: Vec<WireRun>,
        indent: bool,
        top_gap: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        drag: Option<String>,
    },
    Rule,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireRun {
    pub text: String,
    pub size: f32,
    pub color: &'static str,
    pub bold: bool,
    pub italic: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub uri: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub end: bool,
}

fn color_token(c: Color) -> &'static str {
    match c {
        Color::Ink => "ink",
        Color::Faded => "faded",
        Color::Gold => "gold",
        Color::Section => "section",
        Color::Mono => "mono",
        Color::Lemma => "lemma",
    }
}

fn run_to_wire(r: Run) -> WireRun {
    WireRun {
        text: r.text,
        size: r.size,
        color: color_token(r.color),
        bold: r.bold,
        italic: r.italic,
        uri: r.uri,
        end: r.end,
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "verb", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum WirePanelLink {
    Go { book: String, chapter: u32, verse: Option<u32> },
    External { url: String },
    Occurrences { code: String },
    CodeStudy { code: String, word: String },
    WordUsage { word: String, scope: String, page: u32, books: bool, all_codes: bool },
    CodeUsage { code: String, word: String, scope: String, page: u32, family: bool, books: bool, all_codes: bool },
    ThreadEditMode { index: usize, edit: bool },
    Thread { index: usize },
    Tag { index: usize },
    Weave { index: usize },
    AddTag { ref_key: String },
    AddThread { ref_key: String },
    Untag { tag: usize, ref_key: String },
    MakeWeave { tag: usize },
    Approve { index: usize },
    Reject { index: usize },
    DeleteThread { index: usize },
    DeleteTag { index: usize },
    DeleteWeave { index: usize },
    RenameTag { index: usize },
    EditThreadNotes { index: usize },
    EditThreadOpening { index: usize },
    EditThreadClosing { index: usize },
    EditWeaveNotes { index: usize },
    EditEntryNote { thread: usize, entry: usize },
    MoveEntry { thread: usize, entry: usize, delta: i32 },
    RemoveEntry { thread: usize, entry: usize },
    AddNote { ref_key: String },
    EditNote { id: String },
    Guide,
    About,
}

pub fn link_to_wire(l: PanelLink) -> WirePanelLink {
    match l {
        PanelLink::Go { book, chapter, verse } => WirePanelLink::Go { book, chapter, verse },
        PanelLink::External { url } => WirePanelLink::External { url },
        PanelLink::Occurrences { code } => WirePanelLink::Occurrences { code },
        PanelLink::CodeStudy { code, word } => WirePanelLink::CodeStudy { code, word },
        PanelLink::WordUsage { word, scope, page, books, all_codes } => {
            WirePanelLink::WordUsage { word, scope, page, books, all_codes }
        }
        PanelLink::CodeUsage { code, word, scope, page, family, books, all_codes } => {
            WirePanelLink::CodeUsage { code, word, scope, page, family, books, all_codes }
        }
        PanelLink::ThreadEditMode { index, edit } => WirePanelLink::ThreadEditMode { index, edit },
        PanelLink::Thread { index } => WirePanelLink::Thread { index },
        PanelLink::Tag { index } => WirePanelLink::Tag { index },
        PanelLink::Weave { index } => WirePanelLink::Weave { index },
        PanelLink::AddTag { refkey } => WirePanelLink::AddTag { ref_key: refkey },
        PanelLink::AddThread { refkey } => WirePanelLink::AddThread { ref_key: refkey },
        PanelLink::Untag { tag, refkey } => WirePanelLink::Untag { tag, ref_key: refkey },
        PanelLink::MakeWeave { tag } => WirePanelLink::MakeWeave { tag },
        PanelLink::Approve { index } => WirePanelLink::Approve { index },
        PanelLink::Reject { index } => WirePanelLink::Reject { index },
        PanelLink::DeleteThread { index } => WirePanelLink::DeleteThread { index },
        PanelLink::DeleteTag { index } => WirePanelLink::DeleteTag { index },
        PanelLink::DeleteWeave { index } => WirePanelLink::DeleteWeave { index },
        PanelLink::RenameTag { index } => WirePanelLink::RenameTag { index },
        PanelLink::EditThreadNotes { index } => WirePanelLink::EditThreadNotes { index },
        PanelLink::EditThreadOpening { index } => WirePanelLink::EditThreadOpening { index },
        PanelLink::EditThreadClosing { index } => WirePanelLink::EditThreadClosing { index },
        PanelLink::EditWeaveNotes { index } => WirePanelLink::EditWeaveNotes { index },
        PanelLink::EditEntryNote { thread, entry } => WirePanelLink::EditEntryNote { thread, entry },
        PanelLink::MoveEntry { thread, entry, delta } => WirePanelLink::MoveEntry { thread, entry, delta },
        PanelLink::RemoveEntry { thread, entry } => WirePanelLink::RemoveEntry { thread, entry },
        PanelLink::AddNote { refkey } => WirePanelLink::AddNote { ref_key: refkey },
        PanelLink::EditNote { id } => WirePanelLink::EditNote { id },
        PanelLink::Guide => WirePanelLink::Guide,
        PanelLink::About => WirePanelLink::About,
    }
}

pub fn blocks_to_wire(blocks: Vec<Block>) -> WirePanel {
    WirePanel {
        blocks: blocks
            .into_iter()
            .map(|b| match b {
                Block::Section { title, mark } => WireBlock::Section {
                    title,
                    mark_glyph: mark.as_ref().map(|(g, _)| g.clone()),
                    mark_color: mark.map(|(_, c)| color_token(c)),
                },
                Block::Para { runs, indent, top_gap, drag } => {
                    WireBlock::Para { runs: runs.into_iter().map(run_to_wire).collect(), indent, top_gap, drag }
                }
                Block::Rule => WireBlock::Rule,
            })
            .collect(),
    }
}

fn default_true() -> bool {
    true
}

fn minus_one() -> i64 {
    -1
}

#[derive(Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireConfigState {
    #[serde(default)]
    pub study_mode: String,
    #[serde(default)]
    pub body_size: f64,
    #[serde(default)]
    pub open_panes: Vec<WirePaneRef>,
    #[serde(default)]
    pub active_pane: usize,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub slots: std::collections::BTreeMap<String, WirePaneRef>,
    #[serde(default = "minus_one")]
    pub bible_reads: i64,
    #[serde(default)]
    pub bible_reads_credited: bool,
    #[serde(default)]
    pub verse_per_line: bool,
    #[serde(default)]
    pub page_turn: bool,
    #[serde(default)]
    pub continuous_scroll: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub greek_size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub roman_size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hide_top_bar: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canon_strip: Option<bool>,
    #[serde(default)]
    pub verse_numbers_sunday: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub service_detection_off: bool,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub glow_themes: std::collections::BTreeMap<String, bool>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub glow_tagged: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub glow_notes_off: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub glow_memorized_off: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub glow_strength: String,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub glow_colors: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub weave_dots_off: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub sunday_service: Option<u32>,
    #[serde(default = "default_true")]
    pub verse_numbers: bool,
    #[serde(default = "default_true")]
    pub added_italics: bool,
    #[serde(default)]
    pub theme: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub text_font: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub chrome_font: Option<String>,
    #[serde(default)]
    pub copy_style: String,
    #[serde(default)]
    pub side_margin: f64,
    #[serde(default)]
    pub line_spacing: f64,
    #[serde(default)]
    pub history: Vec<WirePaneRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub church: Option<WireChurch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub akjv_overlay: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub memorize_per_day: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub prayers_per_day: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub reading_words_per_minute: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub concept_study: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub gospel_thread: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub share_origin: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub share_presets: Vec<plumbline_core::config::SharePreset>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub spotlight: Option<plumbline_core::config::Spotlight>,
    #[serde(default)]
    pub first_run: bool,
}

#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WirePaneRef {
    pub book: String,
    #[serde(default)]
    pub chapter: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub verse: Option<u16>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lang: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub slot: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub day: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireChurch {
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub service: Option<u16>,
    #[serde(default)]
    pub url: String,
}

impl WireChurch {
    pub fn to_core(&self) -> plumbline_core::config::Church {
        plumbline_core::config::Church { name: self.name.clone(), service: self.service, url: self.url.clone() }
    }

    pub fn from_core(c: &plumbline_core::config::Church) -> WireChurch {
        WireChurch { name: c.name.clone(), service: c.service, url: c.url.clone() }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WireShareRequest {
    #[serde(default)]
    pub base: Option<String>,
    #[serde(default)]
    pub church: Option<WireChurch>,
    #[serde(default)]
    pub at: Option<String>,
    #[serde(default)]
    pub lang: Option<String>,
    #[serde(default)]
    pub thread: Option<String>,
    #[serde(default)]
    pub devotional: Option<String>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireShare {
    pub url: String,
    pub base: String,
    pub church: WireChurch,
    pub has_church: bool,
    pub title: String,
    pub site_url: Option<String>,
}

pub fn config_to_wire(cfg: &Config, first_run: bool) -> WireConfigState {
    WireConfigState {
        study_mode: cfg.mode.token().to_string(),
        body_size: cfg.body_size,
        open_panes: cfg
            .panes
            .iter()
            .map(|p| WirePaneRef {
                book: p.book.clone(),
                chapter: p.chapter,
                verse: p.verse,
                lang: p.lang.clone(),
                slot: String::new(),
                day: String::new(),
            })
            .collect(),
        active_pane: cfg.active,
        bible_reads: cfg.bible_reads,
        bible_reads_credited: cfg.bible_reads_credited,
        slots: cfg
            .slots
            .iter()
            .map(|(k, p)| {
                (
                    k.clone(),
                    WirePaneRef {
                        book: p.book.clone(),
                        chapter: p.chapter,
                        verse: p.verse,
                        lang: p.lang.clone(),
                        slot: String::new(),
                        day: String::new(),
                    },
                )
            })
            .collect(),
        verse_per_line: cfg.verse_per_line,
        page_turn: cfg.page_turn,
        continuous_scroll: cfg.continuous_scroll,
        rows: cfg.rows.clone(),
        greek_size: Some(cfg.greek_size).filter(|n| *n > 0),
        roman_size: Some(cfg.roman_size).filter(|n| *n > 0),
        hide_top_bar: cfg.hide_top_bar,
        canon_strip: cfg.canon_strip,
        verse_numbers_sunday: cfg.verse_numbers_sunday,
        service_detection_off: cfg.service_detection_off,
        glow_themes: cfg.glow_themes.clone(),
        glow_tagged: cfg.glow_tagged,
        glow_notes_off: cfg.glow_notes_off,
        glow_memorized_off: cfg.glow_memorized_off,
        glow_strength: cfg.glow_strength.clone(),
        glow_colors: cfg.glow_colors.clone(),
        weave_dots_off: cfg.weave_dots_off,
        sunday_service: cfg.sunday_service,
        verse_numbers: cfg.verse_numbers,
        added_italics: cfg.added_italics,
        theme: cfg.theme.token().to_string(),
        text_font: Some(cfg.text_font.token().to_string()),
        chrome_font: Some(cfg.chrome_font.token().to_string()),
        copy_style: cfg.copy_style.clone(),
        side_margin: cfg.side_margin,
        line_spacing: cfg.line_spacing,
        history: cfg
            .history
            .iter()
            .map(|p| WirePaneRef {
                book: p.book.clone(),
                chapter: p.chapter,
                verse: None,
                lang: String::new(),
                slot: p.slot.clone(),
                day: p.day.clone(),
            })
            .collect(),
        akjv_overlay: Some(cfg.akjv_overlay),
        memorize_per_day: Some(cfg.memorize_per_day),
        prayers_per_day: Some(cfg.prayers_per_day).filter(|n| *n > 0),
        reading_words_per_minute: Some(cfg.reading_words_per_minute).filter(|n| *n > 0),
        language: (!cfg.language.is_empty()).then(|| cfg.language.clone()),
        concept_study: (!cfg.concept_study.is_empty()).then(|| cfg.concept_study.clone()),
        gospel_thread: (!cfg.gospel_thread.is_empty()).then(|| cfg.gospel_thread.clone()),
        share_origin: (!cfg.share_origin.is_empty()).then(|| cfg.share_origin.clone()),
        share_presets: cfg.share_presets.clone(),
        church: (!cfg.church.is_empty()).then(|| WireChurch {
            name: cfg.church.name.clone(),
            service: cfg.church.service,
            url: cfg.church.url.clone(),
        }),
        spotlight: cfg.spotlight.clone(),
        first_run,
    }
}

pub fn config_from_wire(w: &WireConfigState) -> Config {
    let mode = StudyMode::parse(&w.study_mode).unwrap_or(StudyMode::Simple);
    Config {
        mode,
        body_size: if w.body_size.is_finite() && w.body_size > 0.0 { w.body_size } else { Config::default().body_size },
        panes: w
            .open_panes
            .iter()
            .map(|p| PaneRef {
                book: p.book.clone(),
                chapter: p.chapter.max(1),
                verse: p.verse.filter(|v| *v >= 1),
                lang: p.lang.clone(),
                slot: String::new(),
                day: String::new(),
            })
            .collect(),
        active: w.active_pane,
        bible_reads: w.bible_reads,
        bible_reads_credited: w.bible_reads_credited,
        slots: w
            .slots
            .iter()
            .map(|(k, p)| {
                (
                    k.clone(),
                    PaneRef {
                        book: p.book.clone(),
                        chapter: p.chapter.max(1),
                        verse: p.verse.filter(|v| *v >= 1),
                        lang: p.lang.clone(),
                        slot: String::new(),
                        day: String::new(),
                    },
                )
            })
            .collect(),
        verse_per_line: w.verse_per_line,
        page_turn: w.page_turn,
        continuous_scroll: w.continuous_scroll,
        rows: plumbline_core::config::clean_rows(&w.rows),
        greek_size: plumbline_core::rows::stored_row_percent(w.greek_size.unwrap_or(0)),
        roman_size: plumbline_core::rows::stored_row_percent(w.roman_size.unwrap_or(0)),
        hide_top_bar: w.hide_top_bar,
        canon_strip: w.canon_strip,
        verse_numbers_sunday: w.verse_numbers_sunday,
        service_detection_off: w.service_detection_off,
        glow_themes: w.glow_themes.clone(),
        glow_tagged: w.glow_tagged,
        glow_notes_off: w.glow_notes_off,
        glow_memorized_off: w.glow_memorized_off,
        glow_strength: plumbline_core::config::glow_strength(&w.glow_strength),
        glow_colors: plumbline_core::config::glow_colors(&w.glow_colors),
        weave_dots_off: w.weave_dots_off,
        sunday_service: w.sunday_service.filter(|m| *m < 24 * 60),
        verse_numbers: w.verse_numbers,
        added_italics: w.added_italics,
        theme: ThemeChoice::parse(&w.theme).unwrap_or_default(),
        text_font: w.text_font.as_deref().and_then(Font::parse).unwrap_or_default(),
        chrome_font: w.chrome_font.as_deref().and_then(Font::parse).unwrap_or_default(),
        copy_style: match w.copy_style.as_str() {
            "verse" | "verseRef" | "verseMarkdown" => w.copy_style.clone(),
            _ => Config::default().copy_style,
        },
        side_margin: if w.side_margin.is_finite() && (0.0..=160.0).contains(&w.side_margin) {
            w.side_margin
        } else {
            Config::default().side_margin
        },
        line_spacing: if w.line_spacing.is_finite() && (1.0..=3.0).contains(&w.line_spacing) {
            w.line_spacing
        } else {
            Config::default().line_spacing
        },
        history: w
            .history
            .iter()
            .map(|p| PaneRef {
                book: p.book.clone(),
                chapter: p.chapter.max(1),
                verse: None,
                lang: String::new(),
                slot: plumbline_core::config::named_slot(&p.slot),
                day: plumbline_core::config::kept_day(&p.day),
            })
            .collect(),
        akjv_overlay: w.akjv_overlay.unwrap_or(false),
        memorize_per_day: w.memorize_per_day.unwrap_or(Config::default().memorize_per_day),
        prayers_per_day: w.prayers_per_day.unwrap_or(0),
        reading_words_per_minute: w.reading_words_per_minute.unwrap_or(0),
        language: match w.language.as_deref() {
            Some(code) if i18n::is_choice(code) => code.to_string(),
            _ => String::new(),
        },
        concept_study: w.concept_study.as_deref().map(|s| s.trim().to_string()).unwrap_or_default(),
        gospel_thread: w.gospel_thread.as_deref().map(|s| s.trim().to_string()).unwrap_or_default(),
        share_origin: plumbline_core::church::clean_share_origin(w.share_origin.as_deref().unwrap_or("")),
        share_presets: plumbline_core::config::clean_presets(&w.share_presets),
        church: w.church.as_ref().map(|c| church::clean(&c.to_core())).unwrap_or_default(),
        spotlight: w.spotlight.as_ref().map(|sp| plumbline_core::config::Spotlight {
            week: sp.week.trim().to_string(),
            id: sp.id.trim().to_string(),
            done: sp.done,
            count: sp.count,
            last: sp.last.trim().to_string(),
        }),
    }
}

pub fn search_to_wire(a: &SearchAnswer) -> WireSearch {
    match a {
        SearchAnswer::GoTo { book, chapter, verse } => {
            let display = match verse {
                Some(v) => plumbline_core::VRef::new(book.clone(), *chapter, *v).display(),
                None => plumbline_core::VRef::new(book.clone(), *chapter, 1)
                    .chapter_display_in(plumbline_core::i18n::active()),
            };
            WireSearch::Goto { book: book.clone(), chapter: *chapter, verse: *verse, display }
        }
        SearchAnswer::Hits { how, total, hits, counts } => WireSearch::Hits {
            how: how.clone(),
            total: *total,
            capped: *total > hits.len(),
            hits: hits.iter().map(search_hit_to_wire).collect(),
            counts: (*counts).into(),
        },
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireUserNote {
    pub id: String,
    pub verse: String,
    pub display: String,
    pub text: String,
    pub created: String,
    pub updated: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireUserNotes {
    pub notes: Vec<WireUserNote>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireMemoryCard {
    #[serde(rename = "ref")]
    pub reference: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub through: Option<String>,
    pub ease: f32,
    pub interval_days: u32,
    pub reps: u32,
    pub lapses: u32,
    pub due: String,
    pub mastery: memory::Mastery,
    pub reviews: Vec<memory::Review>,
}

pub fn memory_card_to_wire(c: &memory::Card) -> WireMemoryCard {
    WireMemoryCard {
        reference: c.verse.ref_key(),
        label: c.label(),
        through: c.through.as_ref().map(plumbline_core::VRef::ref_key),
        ease: c.ease,
        interval_days: c.interval_days,
        reps: c.reps,
        lapses: c.lapses,
        due: c.due.clone(),
        mastery: memory::mastery(c),
        reviews: c.reviews.clone(),
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WireMemoryDue {
    pub refs: Vec<String>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WireReadingBooks {
    pub books: Vec<reading::BookHeat>,
    pub since: String,
    pub spec: reading::Spec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub forecast: Option<reading::Forecast>,
    pub sections: Vec<reading::SectionReads>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub pace: Option<reading::Pace>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WireReadingChapters {
    pub book: String,
    pub chapters: Vec<reading::ChapterHeat>,
    pub since: String,
    pub spec: reading::Spec,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WireReadingRecorded {
    #[serde(flatten)]
    pub recorded: reading::Recorded,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WireMemoryCoverage {
    pub verses: Vec<memory::VerseCoverage>,
    pub cards: Vec<WireMemoryRow>,
    pub sections: Vec<memory::SectionCoverage>,
    pub log: Vec<memory::LogRow>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WireMemoryRow {
    #[serde(flatten)]
    pub card: memory::CardSummary,
    pub opening: String,
}

pub const MEMORY_OPENING_WORDS: usize = 8;
pub const MEMORY_OPENING_CHARS: usize = 60;

pub fn opening_words(text: &str) -> String {
    let mut words = text.split_whitespace();
    let head: Vec<&str> = words.by_ref().take(MEMORY_OPENING_WORDS).collect();
    let mut out = head.join(" ");
    let long = out.char_indices().nth(MEMORY_OPENING_CHARS).map(|(i, _)| i);
    if let Some(at) = long {
        out.truncate(at);
    }
    if long.is_some() || words.next().is_some() {
        out.truncate(out.trim_end_matches(|c: char| c.is_ascii_punctuation()).len());
        out.push('\u{2026}');
    }
    out
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WireMemoryActivity {
    pub days: Vec<memory::DayActivity>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireMemoryDrill {
    #[serde(rename = "ref")]
    pub reference: String,
    pub label: String,
    pub verses: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub passage: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub lead_in: Option<WireMemoryLeadIn>,
    pub text: String,
    pub first_letters: String,
    pub blanked: String,
    pub level: u8,
    pub max_level: u8,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WireMemoryLeadIn {
    #[serde(rename = "ref")]
    pub reference: String,
    pub text: String,
}

#[derive(serde::Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AkjvTokenWire {
    pub akjv: String,
    pub kjv: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WireHymnal {
    pub hymns: Vec<WireHymnalEntry>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireHymnalEntry {
    pub id: String,
    pub number: u32,
    pub texts: Vec<WireHymnalText>,
    pub tune: String,
    pub meter: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireHymnalText {
    pub lang: String,
    pub title: String,
    pub first_line: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireHymn {
    pub id: String,
    pub number: u32,
    pub tune: String,
    pub meter: String,
    pub key: String,
    pub transpose: i32,
    pub transposed_key: String,
    pub texts: Vec<WireHymnText>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireHymnText {
    pub lang: String,
    pub title: String,
    pub author: String,
    pub translator: Option<String>,
    pub year: Option<u32>,
    pub stanzas: Vec<WireHymnStanza>,
    pub chorus: Option<WireHymnStanza>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WireHymnStanza {
    pub lines: Vec<WireHymnLine>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WireHymnLine {
    pub parts: Vec<WireHymnPart>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WireHymnPart {
    pub chord: Option<String>,
    pub text: String,
}

fn first_line_plain(stanza: &str) -> String {
    let line = stanza.split('\n').next().unwrap_or("");
    hymnal::parse_line(line).into_iter().map(|s| s.text).collect()
}

pub fn hymnal_to_wire(book: &hymnal::Hymnal) -> WireHymnal {
    WireHymnal {
        hymns: book
            .hymns
            .iter()
            .map(|h| WireHymnalEntry {
                id: h.id.clone(),
                number: h.number,
                texts: h
                    .texts
                    .iter()
                    .map(|t| WireHymnalText {
                        lang: t.lang.clone(),
                        title: t.title.clone(),
                        first_line: t.stanzas.first().map(|s| first_line_plain(s)).unwrap_or_default(),
                    })
                    .collect(),
                tune: h.tune.clone(),
                meter: h.meter.clone(),
            })
            .collect(),
    }
}

fn stanza_to_wire(stanza: &str, semis: i32, flats: bool) -> WireHymnStanza {
    WireHymnStanza {
        lines: hymnal::stanza_lines(stanza, semis, flats)
            .into_iter()
            .map(|segs| WireHymnLine {
                parts: segs.into_iter().map(|s| WireHymnPart { chord: s.chord, text: s.text }).collect(),
            })
            .collect(),
    }
}

pub fn hymn_to_wire(h: &hymnal::Hymn, semis: i32) -> WireHymn {
    let transposed_key = hymnal::transpose_key(&h.key, semis);
    let flats = hymnal::key_uses_flats(&transposed_key);
    WireHymn {
        id: h.id.clone(),
        number: h.number,
        tune: h.tune.clone(),
        meter: h.meter.clone(),
        key: h.key.clone(),
        transpose: semis,
        transposed_key,
        texts: h
            .texts
            .iter()
            .map(|t| WireHymnText {
                lang: t.lang.clone(),
                title: t.title.clone(),
                author: t.author.clone(),
                translator: t.translator.clone(),
                year: t.year,
                stanzas: t.stanzas.iter().map(|s| stanza_to_wire(s, semis, flats)).collect(),
                chorus: t.chorus.as_ref().map(|c| stanza_to_wire(c, semis, flats)),
            })
            .collect(),
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireCatalog {
    pub lang: String,
    pub strings: std::collections::BTreeMap<String, String>,
    pub languages: Vec<WireLanguage>,
    pub originals: Vec<WireOriginal>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireOriginal {
    pub code: String,
    pub label: String,
    pub books: Vec<String>,
    pub rtl: bool,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WireLanguage {
    pub code: String,
    pub endonym: String,
    pub name: String,
    pub bible: String,
    pub rtl: bool,
    pub script: String,
    pub corpus_role: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub preview: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub menus_only: bool,
}

pub fn catalog_to_wire(lang: i18n::Lang) -> WireCatalog {
    let mut all: Vec<i18n::Lang> = i18n::Lang::ALL.to_vec();
    all.sort_by_key(|l| l.code());
    WireCatalog {
        lang: lang.code().to_string(),
        strings: i18n::resolved(lang),
        languages: all.into_iter().map(language_to_wire).collect(),
        originals: plumbline_core::original::ORIGINALS
            .iter()
            .map(|o| WireOriginal {
                code: o.code.to_string(),
                label: o.corpus.label.to_string(),
                books: o.book_ids().into_iter().map(str::to_string).collect(),
                rtl: o.rtl,
            })
            .collect(),
    }
}

pub(crate) fn language_to_wire(l: i18n::Lang) -> WireLanguage {
    WireLanguage {
        code: l.code().to_string(),
        endonym: l.endonym().to_string(),
        name: l.exonym().to_string(),
        bible: l.corpus().label.to_string(),
        rtl: l.is_rtl(),
        script: l.script().token().to_string(),
        corpus_role: l.corpus_role(),
        preview: l.is_preview(),
        menus_only: l.is_menus_only(),
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WirePassageQuery {
    pub verse: Option<String>,
    pub display: String,
    pub end: Option<u16>,
}
