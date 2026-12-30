use crate::reference::VRef;
use crate::{i18n, versification};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    Ink,
    Faded,
    Gold,
    Section,
    Mono,
    Lemma,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub text: String,
    pub size: f32,
    pub color: Color,
    pub bold: bool,
    pub italic: bool,
    pub uri: Option<String>,
    pub end: bool,
}

impl Run {
    pub fn new(text: impl Into<String>, size: f32, color: Color) -> Run {
        Run { text: text.into(), size, color, bold: false, italic: false, uri: None, end: false }
    }
    pub fn bold(mut self) -> Run {
        self.bold = true;
        self
    }
    pub fn italic(mut self) -> Run {
        self.italic = true;
        self
    }
    pub fn link(mut self, uri: impl Into<String>) -> Run {
        self.uri = Some(uri.into());
        self
    }
    pub fn end(mut self) -> Run {
        self.end = true;
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Section { title: String, mark: Option<(String, Color)> },
    Para { runs: Vec<Run>, indent: bool, top_gap: bool, drag: Option<String> },
    Rule,
}

fn s(id: &str) -> String {
    crate::i18n::t(crate::i18n::active(), id, &[])
}

fn sa(id: &str, args: &[(&str, &str)]) -> String {
    crate::i18n::t(crate::i18n::active(), id, args)
}

fn sn(id: &str, n: usize) -> String {
    crate::i18n::t(crate::i18n::active(), id, &[("n", &n.to_string())])
}

fn sp(id: &str, n: usize) -> String {
    crate::i18n::plural(crate::i18n::active(), &format!("{id}.one"), &format!("{id}.other"), n as u64, &[])
}

impl Block {
    fn para(runs: Vec<Run>) -> Block {
        Block::Para { runs, indent: false, top_gap: false, drag: None }
    }
    fn section(title: impl Into<String>) -> Block {
        Block::Section { title: title.into(), mark: None }
    }
}

mod sz {
    pub const WORD: f32 = 26.0;
    pub const LEMMA: f32 = 22.0;
    pub const TITLE: f32 = 18.0;
    pub const SEARCH_GOTO: f32 = 17.0;
    pub const SUGGEST_HEAD: f32 = 15.0;
    pub const LABEL: f32 = 14.5;
    pub const BODY: f32 = 14.0;
    pub const LIST: f32 = 13.5;
    pub const SMALL: f32 = 13.0;
    pub const NOTE: f32 = 12.5;
    pub const CAPTION: f32 = 12.0;
    pub const FINE: f32 = 11.5;
}

#[derive(Debug, Clone, Default)]
pub struct StrongsView {
    pub lemma: Option<String>,
    pub xlit: Option<String>,
    pub pron: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ChipView {
    pub code: String,
    pub gloss: Option<String>,
    pub lemma: Option<String>,
    pub xlit: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct OccurrencesView {
    pub total: u32,
    pub verses: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default)]
pub struct WordUsageView {
    pub word: String,
    pub total: u32,
    pub in_scope: u32,
    pub ot: u32,
    pub nt: u32,
    pub books: Vec<(String, String, u32)>,
    pub lines: Vec<WordLineView>,
    pub page: u32,
    pub pages: u32,
}

#[derive(Debug, Clone)]
pub struct WordLineView {
    pub refkey: String,
    pub display: String,
    pub segs: Vec<(String, bool)>,
}

#[derive(Debug, Clone)]
pub struct XrefView {
    pub verse: String,
    pub display: String,
    pub weave: String,
    pub weave_index: Option<usize>,
}

#[derive(Debug, Clone, Default)]
pub struct ThreadView {
    pub name: String,
    pub notes: String,
    pub opening: String,
    pub closing: String,
    pub entries: Vec<ThreadEntryView>,
    pub outline: Vec<OutlineView>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutlineView {
    Heading(String),
    Point(String),
    Passage(usize),
}

#[derive(Debug, Clone)]
pub struct ThreadEntryView {
    pub verse: String,
    pub display: String,
    pub text: Vec<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct TagView {
    pub name: String,
    pub category: Option<String>,
    pub members: Vec<TagMemberView>,
}

#[derive(Debug, Clone)]
pub struct TagMemberView {
    pub kind: String,
    pub verse: Option<String>,
    pub display: Option<String>,
    pub strongs: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct WeaveView {
    pub index: usize,
    pub name: String,
    pub kind_label: String,
    pub notes: String,
    pub suggested: bool,
    pub links: Vec<WeaveLinkView>,
}

#[derive(Debug, Clone)]
pub struct WeaveLinkView {
    pub a: String,
    pub a_display: String,
    pub b: String,
    pub b_display: String,
    pub label: String,
    pub span_a: Option<[u16; 2]>,
    pub span_b: Option<[u16; 2]>,
}

#[derive(Debug, Clone, Default)]
pub struct SuggestedView {
    pub index: usize,
    pub name: String,
    pub kind: String,
    pub notes: String,
    pub lib_index: Option<usize>,
    pub links: Vec<SuggestedLinkView>,
}

#[derive(Debug, Clone)]
pub struct SuggestedLinkView {
    pub a: String,
    pub a_display: String,
    pub b: String,
    pub b_display: String,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct TokenView {
    pub render: String,
    pub added: bool,
}

#[derive(Debug, Clone, Default)]
pub struct VerseTokensView {
    pub tokens: Vec<TokenView>,
}

#[derive(Debug, Clone)]
pub enum SearchView {
    Goto {
        book: String,
        chapter: u32,
        verse: Option<u32>,
        display: String,
    },
    Hits {
        how: String,
        total: usize,
        capped: bool,
        hits: Vec<SearchHitView>,
        counts: crate::search::MatchCounts,
        book: Option<(String, String)>,
    },
}

#[derive(Debug, Clone)]
pub struct SearchHitView {
    pub verse: String,
    pub display: String,
    pub note: bool,
    pub why: String,
}

pub trait PanelSource {
    fn token_word(&self, verse: &str, token: u32) -> Option<String>;
    fn is_kjv_text(&self) -> bool {
        true
    }
    fn verse_display(&self, refkey: &str) -> Option<String>;
    fn numbering_note(&self, refkey: &str) -> Option<String> {
        VRef::parse_ref_key(refkey).and_then(|v| versification::printed_note(i18n::active(), &v))
    }

    fn occurrence_count(&self, code: &str) -> usize;
    fn strongs(&self, code: &str) -> Option<StrongsView>;
    fn gloss(&self, code: &str) -> Option<String>;
    fn chip(&self, code: &str) -> ChipView;

    fn word_codes(&self, word: &str) -> Vec<String>;

    fn occurrences(&self, code: &str) -> OccurrencesView;

    fn word_usage(&self, _word: &str, _scope: &str, _page: u32) -> Option<WordUsageView> {
        None
    }

    fn code_usage(&self, _code: &str, _scope: &str, _page: u32, _family: bool) -> Option<WordUsageView> {
        None
    }

    fn code_family(&self, code: &str) -> Vec<String> {
        vec![code.to_string()]
    }

    fn verse_xrefs(&self, verse: &str) -> Vec<XrefView>;
    fn verse_tags(&self, verse: &str) -> Vec<(usize, String)>;
    fn verse_notes(&self, verse: &str) -> Vec<String>;
    fn user_notes(&self, verse: &str) -> Vec<(String, String)>;

    fn threads(&self) -> Vec<ThreadView>;
    fn tags(&self) -> Vec<TagView>;
    fn weaves(&self) -> Vec<WeaveView>;
    fn suggested(&self) -> Vec<SuggestedView>;
    fn verse_tokens(&self, refkey: &str) -> Option<VerseTokensView>;
    fn verse_body(&self, refkey: &str) -> Option<String>;
    fn search(&self, query: &str) -> SearchView;
    fn search_scoped(&self, query: &str, _scope: &str, _matching: &str) -> SearchView {
        self.search(query)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanelLink {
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
    AddTag { refkey: String },
    AddThread { refkey: String },
    Untag { tag: usize, refkey: String },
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
    AddNote { refkey: String },
    EditNote { id: String },
    Guide,
    About,
}

pub fn parse_link(uri: &str) -> Option<PanelLink> {
    let (verb, rest) = uri.split_once(':').unwrap_or((uri, ""));
    Some(match verb {
        "go" => {
            let segs: Vec<&str> = rest.splitn(3, ':').collect();
            match segs.as_slice() {
                [book, ch] => PanelLink::Go { book: (*book).to_string(), chapter: ch.parse().ok()?, verse: None },
                [book, ch, v] => {
                    PanelLink::Go { book: (*book).to_string(), chapter: ch.parse().ok()?, verse: Some(v.parse().ok()?) }
                }
                _ => return None,
            }
        }
        "ext" => {
            if !rest.starts_with("https://") {
                return None;
            }
            PanelLink::External { url: rest.to_string() }
        }
        "occ" => PanelLink::Occurrences { code: rest.to_string() },
        "code" => {
            let (code, word) = rest.split_once(':').unwrap_or((rest, ""));
            PanelLink::CodeStudy { code: code.to_string(), word: word.to_string() }
        }
        "wusage" => {
            let (page, rest) = rest.split_once(':')?;
            let (page, books, all_codes) = usage_page(page)?;
            let (word, scope) = rest.split_once(':').unwrap_or((rest, "all"));
            if word.is_empty() {
                return None;
            }
            PanelLink::WordUsage { word: word.to_string(), scope: scope.to_string(), page, books, all_codes }
        }
        "lusage" => {
            let (page, rest) = rest.split_once(':')?;
            let (page, books, all_codes) = usage_page(page)?;
            let (code, rest) = rest.split_once(':')?;
            let (word, scope) = rest.split_once(':').unwrap_or((rest, "all"));
            let (code, family) = match code.strip_suffix('+') {
                Some(c) => (c, true),
                None => (code, false),
            };
            if code.is_empty() {
                return None;
            }
            PanelLink::CodeUsage {
                code: code.to_string(),
                word: word.to_string(),
                scope: scope.to_string(),
                page,
                family,
                books,
                all_codes,
            }
        }
        "threadedit" => {
            let (i, mode) = rest.split_once(':')?;
            let edit = match mode {
                "0" => false,
                "1" => true,
                _ => return None,
            };
            PanelLink::ThreadEditMode { index: i.parse().ok()?, edit }
        }
        "thread" => PanelLink::Thread { index: rest.parse().ok()? },
        "tag" => PanelLink::Tag { index: rest.parse().ok()? },
        "weave" => PanelLink::Weave { index: rest.parse().ok()? },
        "addtag" => PanelLink::AddTag { refkey: rest.to_string() },
        "addthread" => PanelLink::AddThread { refkey: rest.to_string() },
        "untag" => {
            let (i, refkey) = rest.split_once(':')?;
            PanelLink::Untag { tag: i.parse().ok()?, refkey: refkey.to_string() }
        }
        "makeweave" => PanelLink::MakeWeave { tag: rest.parse().ok()? },
        "approve" => PanelLink::Approve { index: rest.parse().ok()? },
        "reject" => PanelLink::Reject { index: rest.parse().ok()? },
        "deletethread" => PanelLink::DeleteThread { index: rest.parse().ok()? },
        "deletetag" => PanelLink::DeleteTag { index: rest.parse().ok()? },
        "renametag" => PanelLink::RenameTag { index: rest.parse().ok()? },
        "deleteweave" => PanelLink::DeleteWeave { index: rest.parse().ok()? },
        "editthreadnotes" => PanelLink::EditThreadNotes { index: rest.parse().ok()? },
        "editthreadopening" => PanelLink::EditThreadOpening { index: rest.parse().ok()? },
        "editthreadclosing" => PanelLink::EditThreadClosing { index: rest.parse().ok()? },
        "editweavenotes" => PanelLink::EditWeaveNotes { index: rest.parse().ok()? },
        "editentrynote" => {
            let (t, e) = rest.split_once(':')?;
            PanelLink::EditEntryNote { thread: t.parse().ok()?, entry: e.parse().ok()? }
        }
        "moveentry" => {
            let (t, rest) = rest.split_once(':')?;
            let (e, d) = rest.split_once(':')?;
            PanelLink::MoveEntry { thread: t.parse().ok()?, entry: e.parse().ok()?, delta: d.parse().ok()? }
        }
        "removeentry" => {
            let (t, e) = rest.split_once(':')?;
            PanelLink::RemoveEntry { thread: t.parse().ok()?, entry: e.parse().ok()? }
        }
        "addnote" => PanelLink::AddNote { refkey: rest.to_string() },
        "editnote" => PanelLink::EditNote { id: rest.to_string() },
        "guide" => PanelLink::Guide,
        "about" => PanelLink::About,
        _ => return None,
    })
}

pub fn go_uri(refkey: &str) -> String {
    match refkey.rfind(' ') {
        Some(sp) => format!("go:{}:{}", &refkey[..sp], &refkey[sp + 1..]),
        None => format!("go:{refkey}"),
    }
}

fn go(refkey: &str, display: &str, size: f32) -> Run {
    Run::new(display, size, Color::Gold).link(go_uri(refkey))
}

fn lemma_line(e: &StrongsView, out: &mut Vec<Block>) {
    let mut runs = Vec::new();
    if let Some(l) = &e.lemma {
        runs.push(Run::new(l, sz::LEMMA, Color::Ink));
    }
    if let Some(x) = &e.xlit {
        if !runs.is_empty() {
            runs.push(Run::new("  ", sz::SMALL, Color::Ink));
        }
        runs.push(Run::new(x, sz::SMALL, Color::Ink).italic());
    }
    if !runs.is_empty() {
        out.push(Block::para(runs));
    }
}

fn same_root_row(src: &dyn PanelSource, code: &str, out: &mut Vec<Block>) {
    let family = src.code_family(code);
    let others: Vec<&String> = family.iter().filter(|c| c.as_str() != code).collect();
    if others.is_empty() {
        return;
    }
    let mut runs = vec![Run::new(s("panel.sameRoot"), sz::SMALL, Color::Faded)];
    for (i, o) in others.iter().enumerate() {
        runs.push(Run::new(if i == 0 { "  " } else { "  ·  " }, sz::SMALL, Color::Faded));
        let e = src.strongs(o);
        let lemma = e.as_ref().and_then(|e| e.lemma.clone()).unwrap_or_else(|| o.to_string());
        runs.push(Run::new(lemma, sz::SMALL, Color::Gold).link(format!("code:{o}")));
        if let Some(x) = e.and_then(|e| e.xlit) {
            runs.push(Run::new(format!(" {x}"), sz::SMALL, Color::Faded).italic());
        }
    }
    out.push(Block::para(runs));
}

pub fn word_study(src: &dyn PanelSource, verse: &str, token: u32, codes: &[String]) -> Vec<Block> {
    let mut out = Vec::new();
    let display = src.verse_display(verse).unwrap_or_else(|| verse.to_string());
    let word = src.token_word(verse, token).unwrap_or_default();

    let mut head = vec![Run::new(&display, sz::BODY, Color::Ink).bold()];
    if let Some(printed) = src.numbering_note(verse) {
        head.push(Run::new("  ", sz::BODY, Color::Ink));
        head.push(Run::new(printed, sz::FINE, Color::Faded));
    }
    out.push(Block::para(head));
    if !word.is_empty() {
        out.push(Block::para(vec![Run::new(&word, sz::WORD, Color::Ink)]));
    }
    user_note_block(src, verse, &mut out);

    if codes.is_empty() {
        out.push(Block::para(vec![Run::new(
            crate::i18n::t(crate::i18n::active(), "study.noStrongs", &[]),
            sz::BODY,
            Color::Faded,
        )
        .italic()]));
    } else {
        for code in codes {
            code_study(src, code, &mut out);
        }
    }
    verse_extras(src, verse, &mut out);
    out
}

fn code_study(src: &dyn PanelSource, code: &str, out: &mut Vec<Block>) {
    out.push(Block::Rule);

    let n = src.occurrence_count(code);
    out.push(Block::para(vec![
        Run::new(code, sz::BODY, Color::Ink).bold(),
        Run::new("   ", sz::BODY, Color::Ink),
        Run::new(sp("panel.occurrences", n), sz::BODY, Color::Gold).link(format!("occ:{code}")),
    ]));

    match src.strongs(code) {
        Some(e) => {
            lemma_line(&e, out);
            if let Some(p) = &e.pron {
                out.push(Block::para(vec![Run::new(format!("/{p}/"), sz::SMALL, Color::Mono)]));
            }
        }
        None => out.push(Block::para(vec![Run::new(s("panel.notInDictionary"), sz::BODY, Color::Faded).italic()])),
    }
}

fn verse_extras(src: &dyn PanelSource, verse: &str, out: &mut Vec<Block>) {
    let xrefs = src.verse_xrefs(verse);
    verse_own(src, verse, &xrefs, false, out);
    verse_refs(src, verse, &xrefs, out);
}

fn verse_own(src: &dyn PanelSource, verse: &str, xrefs: &[XrefView], notes: bool, out: &mut Vec<Block>) {
    let mut runs = Vec::new();
    if notes {
        runs.push(Run::new(s("panel.addNoteVerse"), sz::LIST, Color::Gold).link(format!("addnote:{verse}")));
        runs.push(Run::new("     ", sz::LIST, Color::Ink));
    }
    runs.push(Run::new(s("panel.tagVerse"), sz::LIST, Color::Gold).link(format!("addtag:{verse}")));
    runs.push(Run::new("     ", sz::LIST, Color::Ink));
    runs.push(Run::new(s("panel.addToThread"), sz::LIST, Color::Gold).link(format!("addthread:{verse}")));
    out.push(Block::Para { runs, indent: false, top_gap: true, drag: None });
    if notes && src.user_notes(verse).iter().any(|(_, text)| !text.is_empty()) {
        out.push(Block::Para {
            runs: vec![Run::new(s("panel.notesHeader"), sz::LABEL, Color::Ink).bold()],
            indent: false,
            top_gap: true,
            drag: None,
        });
        note_rows(src, verse, out);
    }

    let mut in_weaves: Vec<(&str, Option<usize>)> = Vec::new();
    for x in xrefs {
        if !in_weaves.iter().any(|(name, _)| *name == x.weave) {
            in_weaves.push((&x.weave, x.weave_index));
        }
    }
    if !in_weaves.is_empty() {
        out.push(Block::para(vec![Run::new(sp("panel.inWeaves", in_weaves.len()), sz::LABEL, Color::Ink).bold()]));
        for (name, index) in &in_weaves {
            let run = Run::new(*name, sz::LIST, Color::Gold);
            out.push(Block::para(vec![match index {
                Some(i) => run.link(format!("weave:{i}")),
                None => run,
            }]));
        }
    }

    let tags = src.verse_tags(verse);
    if !tags.is_empty() {
        out.push(Block::para(vec![Run::new(s("panel.tags"), sz::LABEL, Color::Ink).bold()]));
        for (i, name) in &tags {
            out.push(Block::para(vec![
                Run::new(name, sz::LIST, Color::Gold).link(format!("tag:{i}")),
                Run::new("  ", sz::LIST, Color::Ink),
                Run::new("✕", sz::LIST, Color::Faded).link(format!("untag:{i}:{verse}")),
            ]));
        }
    }
}

fn verse_refs(src: &dyn PanelSource, verse: &str, xrefs: &[XrefView], out: &mut Vec<Block>) {
    if !xrefs.is_empty() {
        out.push(Block::para(vec![Run::new(sn("panel.xrefs", xrefs.len()), sz::LABEL, Color::Ink).bold()]));
        for p in xrefs.iter().take(40) {
            let weave = match p.weave_index {
                Some(wi) => Run::new(&p.weave, sz::CAPTION, Color::Faded).link(format!("weave:{wi}")),
                None => Run::new(&p.weave, sz::CAPTION, Color::Faded),
            };
            out.push(Block::para(vec![
                go(&p.verse, &p.display, sz::LIST),
                Run::new("   ", sz::LIST, Color::Ink),
                weave,
            ]));
        }
    }

    let notes = src.verse_notes(verse);
    if !notes.is_empty() {
        out.push(Block::para(vec![Run::new(s("panel.marginNotes"), sz::LABEL, Color::Ink).bold()]));
        for n in &notes {
            out.push(Block::para(vec![Run::new(n, sz::NOTE, Color::Faded)]));
        }
    }
}

fn user_note_block(src: &dyn PanelSource, verse: &str, out: &mut Vec<Block>) {
    out.push(Block::Para {
        runs: vec![
            Run::new(s("panel.yourNote"), sz::LABEL, Color::Ink).bold(),
            Run::new("   ", sz::LABEL, Color::Ink),
            Run::new(s("panel.addNote"), sz::CAPTION, Color::Gold).link(format!("addnote:{verse}")),
        ],
        indent: false,
        top_gap: true,
        drag: None,
    });
    note_rows(src, verse, out);
}

fn note_rows(src: &dyn PanelSource, verse: &str, out: &mut Vec<Block>) {
    for (id, text) in src.user_notes(verse) {
        if text.is_empty() {
            continue;
        }
        out.push(Block::para(vec![
            Run::new(text, sz::NOTE, Color::Ink),
            Run::new("   ", sz::CAPTION, Color::Ink),
            Run::new(s("panel.editNote"), sz::CAPTION, Color::Gold).link(format!("editnote:{id}")),
        ]));
    }
}

pub fn code_study_card(src: &dyn PanelSource, code: &str) -> Vec<Block> {
    let mut out = Vec::new();
    code_study(src, code, &mut out);
    out
}

pub const USAGE_PAGE_LINES: usize = 8;

pub const USAGE_LENS_CAP: usize = 6;

pub const USAGE_BOOKS_INLINE: usize = 12;

fn usage_page(seg: &str) -> Option<(u32, bool, bool)> {
    let digits = seg.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let letters = &seg[digits.len()..];
    if letters.chars().any(|c| c != 'b' && c != 'c') {
        return None;
    }
    Some((digits.parse().ok()?, letters.contains('b'), letters.contains('c')))
}

fn page_seg(page: u32, books: bool, all_codes: bool) -> String {
    format!("{page}{}{}", if books { "b" } else { "" }, if all_codes { "c" } else { "" })
}

fn wusage_uri(word: &str, scope: &str, page: u32, books: bool, all_codes: bool) -> String {
    format!("wusage:{}:{word}:{scope}", page_seg(page, books, all_codes))
}

fn lusage_uri(code: &str, word: &str, scope: &str, page: u32, family: bool, books: bool, all_codes: bool) -> String {
    let plus = if family { "+" } else { "" };
    format!("lusage:{}:{code}{plus}:{word}:{scope}", page_seg(page, books, all_codes))
}

pub struct UsageQuery<'a> {
    pub word: &'a str,
    pub lens: Option<&'a str>,
    pub family: bool,
    pub books: bool,
    pub all_codes: bool,
    pub scope: &'a str,
    pub page: u32,
    pub origin: Option<(&'a str, u32)>,
    pub codes: &'a [String],
}

pub fn word_usage_card(src: &dyn PanelSource, q: &UsageQuery) -> Vec<Block> {
    let mut out = Vec::new();
    let scope = if q.scope.is_empty() { "all" } else { q.scope };
    let xrefs = q.origin.map(|(verse, _)| src.verse_xrefs(verse)).unwrap_or_default();

    if let Some((verse, _)) = q.origin {
        let display = src.verse_display(verse).unwrap_or_else(|| verse.to_string());
        let mut head = vec![Run::new(&display, sz::BODY, Color::Ink).bold()];
        if let Some(printed) = src.numbering_note(verse) {
            head.push(Run::new("  ", sz::BODY, Color::Ink));
            head.push(Run::new(printed, sz::FINE, Color::Faded));
        }
        out.push(Block::para(head));
    }
    if !q.word.is_empty() {
        out.push(Block::para(vec![Run::new(q.word, sz::WORD, Color::Ink)]));
    }

    let codes = lens_codes(q);
    if !codes.is_empty() {
        let mut runs = Vec::new();
        runs.push(if q.lens.is_none() {
            Run::new(q.word, sz::LABEL, Color::Ink).bold()
        } else {
            Run::new(q.word, sz::LABEL, Color::Gold).link(wusage_uri(q.word, scope, 0, q.books, q.all_codes))
        });
        for code in &codes {
            let e = src.strongs(code);
            let lemma = e.as_ref().and_then(|e| e.lemma.clone()).unwrap_or_else(|| (*code).clone());
            runs.push(Run::new("  ·  ", sz::LABEL, Color::Faded));
            runs.push(if q.lens == Some(code.as_str()) {
                Run::new(lemma, sz::LABEL, Color::Ink).bold()
            } else {
                Run::new(lemma, sz::LABEL, Color::Gold).link(lusage_uri(
                    code,
                    q.word,
                    scope,
                    0,
                    false,
                    q.books,
                    q.all_codes,
                ))
            });
            if let Some(x) = e.and_then(|e| e.xlit) {
                runs.push(Run::new(format!(" {x}"), sz::SMALL, Color::Faded).italic());
            }
        }
        if q.codes.len() > codes.len() {
            runs.push(Run::new("   ", sz::SMALL, Color::Faded));
            runs.push(
                Run::new(sn("panel.more", q.codes.len() - codes.len()), sz::SMALL, Color::Gold)
                    .link(usage_uri_with(q, scope, q.page, q.books, true)),
            );
        } else if q.all_codes && q.codes.len() > USAGE_LENS_CAP {
            runs.push(Run::new("   ", sz::SMALL, Color::Faded));
            runs.push(
                Run::new(s("panel.showFewer"), sz::SMALL, Color::Gold)
                    .link(usage_uri_with(q, scope, q.page, q.books, false)),
            );
        }
        out.push(Block::para(runs));
        if let Some(code) = q.lens {
            if let Some(e) = src.strongs(code) {
                lemma_line(&e, &mut out);
            }
            same_root_row(src, code, &mut out);
            family_toggle_row(src, q, scope, &mut out);
        }
    }

    if let Some((verse, _)) = q.origin {
        verse_own(src, verse, &xrefs, true, &mut out);
    }

    let view = match q.lens {
        None => src.word_usage(q.word, scope, q.page),
        Some(code) => src.code_usage(code, scope, q.page, q.family),
    };
    match view {
        None => out.push(Block::para(vec![Run::new(s("panel.loading"), sz::BODY, Color::Faded).italic()])),
        Some(u) => usage_body(&u, q, scope, &mut out),
    }

    if !codes.is_empty() {
        out.push(Block::Rule);
        let mut runs = vec![Run::new(s("panel.strongs"), sz::CAPTION, Color::Faded)];
        for code in &codes {
            runs.push(Run::new("   ", sz::CAPTION, Color::Ink));
            runs.push(Run::new(*code, sz::CAPTION, Color::Gold).link(format!("code:{code}:{}", q.word)));
        }
        out.push(Block::para(runs));
    }
    if let Some((verse, _)) = q.origin {
        verse_refs(src, verse, &xrefs, &mut out);
    }
    out
}

fn lens_codes<'a>(q: &'a UsageQuery) -> Vec<&'a String> {
    if q.all_codes {
        return q.codes.iter().collect();
    }
    let mut shown: Vec<&String> = q.codes.iter().take(USAGE_LENS_CAP).collect();
    if let Some(code) = q.lens {
        if !shown.iter().any(|c| c.as_str() == code) {
            if let Some(own) = q.codes.iter().find(|c| c.as_str() == code) {
                shown.push(own);
            }
        }
    }
    shown
}

fn usage_uri(q: &UsageQuery, scope: &str, page: u32) -> String {
    usage_uri_with(q, scope, page, q.books, q.all_codes)
}

fn usage_uri_with(q: &UsageQuery, scope: &str, page: u32, books: bool, all_codes: bool) -> String {
    match q.lens {
        Some(code) => lusage_uri(code, q.word, scope, page, q.family, books, all_codes),
        None => wusage_uri(q.word, scope, page, books, all_codes),
    }
}

fn family_toggle_row(src: &dyn PanelSource, q: &UsageQuery, scope: &str, out: &mut Vec<Block>) {
    let Some(code) = q.lens else { return };
    if src.code_family(code).len() < 2 {
        return;
    }
    let chip = |label: String, on: bool, family: bool| {
        if on {
            Run::new(label, sz::SMALL, Color::Ink).bold()
        } else {
            Run::new(label, sz::SMALL, Color::Gold).link(lusage_uri(
                code,
                q.word,
                scope,
                0,
                family,
                q.books,
                q.all_codes,
            ))
        }
    };
    out.push(Block::para(vec![
        chip(s("panel.familyOff"), !q.family, false),
        Run::new("  ·  ", sz::SMALL, Color::Faded),
        chip(s("panel.familyOn"), q.family, true),
    ]));
}

fn usage_body(u: &WordUsageView, q: &UsageQuery, scope: &str, out: &mut Vec<Block>) {
    out.push(Block::para(vec![Run::new(sp("panel.usageOccurrences", u.total as usize), sz::SMALL, Color::Gold)]));

    let mut chips: Vec<(String, String)> = vec![
        (s("search.scopeAll"), "all".to_string()),
        (s("search.scopeOT"), "ot".to_string()),
        (s("search.scopeNT"), "nt".to_string()),
    ];
    if let Some(id) = scope.strip_prefix("book:") {
        let label =
            u.books.iter().find(|(b, _, _)| b == id).map(|(_, l, _)| l.clone()).unwrap_or_else(|| id.to_string());
        chips.push((label, scope.to_string()));
    }
    let mut runs = Vec::new();
    for (i, (label, tok)) in chips.iter().enumerate() {
        if i > 0 {
            runs.push(Run::new("  ·  ", sz::SMALL, Color::Faded));
        }
        runs.push(if tok == scope {
            Run::new(label, sz::SMALL, Color::Ink).bold()
        } else {
            Run::new(label, sz::SMALL, Color::Gold).link(usage_uri(q, tok, 0))
        });
    }
    out.push(Block::para(runs));

    out.push(Block::Rule);
    if u.lines.is_empty() {
        out.push(Block::para(vec![Run::new(s("panel.usageEmpty"), sz::BODY, Color::Faded).italic()]));
    }
    for line in &u.lines {
        out.push(Block::para(vec![go(&line.refkey, &line.display, sz::LIST)]));
        let mut runs = Vec::with_capacity(line.segs.len());
        for (text, hit) in &line.segs {
            let r = Run::new(text, sz::LIST, Color::Ink);
            runs.push(if *hit { r.bold() } else { r });
        }
        out.push(Block::Para { runs, indent: true, top_gap: false, drag: None });
    }
    if u.pages > 1 {
        let mut runs = Vec::new();
        if u.page > 0 {
            runs.push(Run::new("‹", sz::BODY, Color::Gold).link(usage_uri(q, scope, u.page - 1)));
            runs.push(Run::new("   ", sz::BODY, Color::Ink));
        }
        runs.push(Run::new(format!("{} / {}", u.page + 1, u.pages), sz::SMALL, Color::Faded));
        if u.page + 1 < u.pages {
            runs.push(Run::new("   ", sz::BODY, Color::Ink));
            runs.push(Run::new("›", sz::BODY, Color::Gold).link(usage_uri(q, scope, u.page + 1)));
        }
        out.push(Block::Para { runs, indent: false, top_gap: true, drag: None });
    }

    if u.books.len() > 1 {
        let long = u.books.len() > USAGE_BOOKS_INLINE;
        let shown = q.books || !long;
        let mut head = vec![Run::new(s("panel.byBook"), sz::CAPTION, Color::Faded)];
        if long {
            let (label, to) = if shown { ("panel.hideByBook", false) } else { ("panel.showByBook", true) };
            head.push(Run::new("   ", sz::CAPTION, Color::Faded));
            head.push(Run::new(s(label), sz::SMALL, Color::Gold).link(usage_uri_with(
                q,
                scope,
                u.page,
                to,
                q.all_codes,
            )));
        }
        out.push(Block::Para { runs: head, indent: false, top_gap: true, drag: None });
        if shown {
            let mut runs = Vec::new();
            for (i, (id, label, n)) in u.books.iter().enumerate() {
                if i > 0 {
                    runs.push(Run::new("  ·  ", sz::LIST, Color::Faded));
                }
                runs.push(Run::new(label, sz::LIST, Color::Gold).link(usage_uri(q, &format!("book:{id}"), 0)));
                runs.push(Run::new(format!(" {n}"), sz::LIST, Color::Faded));
            }
            out.push(Block::para(runs));
        }
        if u.ot > 0 && u.nt > 0 {
            out.push(Block::para(vec![Run::new(
                format!("{} {} · {} {}", s("search.scopeOT"), u.ot, s("search.scopeNT"), u.nt),
                sz::SMALL,
                Color::Faded,
            )]));
        }
    }
}

pub fn concordance(src: &dyn PanelSource, code: &str) -> Vec<Block> {
    let mut out = Vec::new();
    let occ = src.occurrences(code);
    if occ.total == 0 && occ.verses.is_empty() {
        return vec![Block::para(vec![Run::new(
            crate::i18n::t(crate::i18n::active(), "panel.noOccurrences", &[("code", code)]),
            sz::BODY,
            Color::Faded,
        )
        .italic()])];
    }
    let entry = src.strongs(code);
    let mut head = vec![Run::new(code, sz::TITLE, Color::Ink).bold()];
    if let Some(l) = entry.as_ref().and_then(|e| e.lemma.as_deref()) {
        head.push(Run::new(format!("  {l}"), sz::TITLE, Color::Ink));
        if let Some(x) = entry.as_ref().and_then(|e| e.xlit.as_deref()) {
            head.push(Run::new(format!("  {x}"), sz::SMALL, Color::Faded).italic());
        }
    }
    out.push(Block::para(head));
    out.push(Block::para(vec![Run::new(
        format!("{} occurrence{}", occ.total, if occ.total == 1 { "" } else { "s" }),
        sz::SMALL,
        Color::Gold,
    )]));
    for (refkey, display) in &occ.verses {
        out.push(Block::para(vec![go(refkey, display, sz::LIST)]));
    }
    let shown = occ.verses.len() as u32;
    if occ.total > shown {
        out.push(Block::para(vec![Run::new(
            sn("panel.more", (occ.total - shown) as usize),
            sz::CAPTION,
            Color::Faded,
        )
        .italic()]));
    }
    out
}

const LIST_CAP: usize = 40;

pub fn threads_list(src: &dyn PanelSource) -> Vec<Block> {
    let threads = src.threads();
    let mut out = vec![Block::para(vec![Run::new(sn("panel.threads", threads.len()), sz::TITLE, Color::Ink).bold()])];
    if threads.is_empty() {
        out.push(Block::para(vec![Run::new(
            "No threads yet — open a word study and “＋ add to thread”.",
            sz::SMALL,
            Color::Faded,
        )
        .italic()]));
    }
    for (i, t) in threads.iter().enumerate() {
        out.push(Block::para(vec![
            Run::new(&t.name, sz::BODY, Color::Gold).link(format!("thread:{i}")),
            Run::new(format!("   {}", sp("panel.passages", t.entries.len())), sz::CAPTION, Color::Faded),
        ]));
    }
    out
}

pub fn thread_detail(src: &dyn PanelSource, index: usize, edit: bool) -> Vec<Block> {
    let threads = src.threads();
    let Some(t) = threads.get(index) else { return threads_list(src) };
    let pencil = if edit {
        Run::new("✎", sz::TITLE, Color::Gold).bold().link(format!("threadedit:{index}:0")).end()
    } else {
        Run::new("✎", sz::TITLE, Color::Faded).link(format!("threadedit:{index}:1")).end()
    };
    let mut out = vec![Block::para(vec![Run::new(&t.name, sz::TITLE, Color::Ink).bold(), pencil])];
    let mut stats = vec![Run::new(sp("panel.passages", t.entries.len()), sz::SMALL, Color::Faded)];
    if edit {
        stats.push(Run::new("🗑", sz::TITLE, Color::Faded).link(format!("deletethread:{index}")).end());
    }
    out.push(Block::para(stats));
    let doc = |label: &'static str, verb: String, text: &str| {
        let mut blocks = Vec::new();
        if edit {
            blocks.push(Block::para(vec![
                Run::new(s(label), sz::LABEL, Color::Ink).bold(),
                Run::new("＋", sz::LABEL, Color::Gold).link(verb).end(),
            ]));
        }
        if !text.is_empty() {
            blocks.push(Block::para(vec![Run::new(text, sz::NOTE, Color::Faded)]));
        }
        blocks
    };
    out.extend(doc("panel.notesHeader", format!("editthreadnotes:{index}"), &t.notes));
    out.extend(doc("panel.openingHeader", format!("editthreadopening:{index}"), &t.opening));
    let last = t.entries.len().saturating_sub(1);
    let walk: Vec<OutlineView> = if edit || t.outline.is_empty() {
        (0..t.entries.len()).map(OutlineView::Passage).collect()
    } else {
        t.outline.clone()
    };
    for item in walk {
        let e = match item {
            OutlineView::Heading(text) => {
                out.push(Block::Rule);
                out.push(Block::para(vec![Run::new(text, sz::LABEL, Color::Ink).bold()]));
                continue;
            }
            OutlineView::Point(text) => {
                out.push(Block::para(vec![Run::new(text, sz::BODY, Color::Ink)]));
                continue;
            }
            OutlineView::Passage(e) => e,
        };
        let Some(en) = t.entries.get(e) else { continue };
        out.push(Block::Rule);
        let mut row = vec![go(&en.verse, &en.display, sz::LIST)];
        if edit {
            if e > 0 {
                row.push(Run::new("↑", sz::LEMMA, Color::Gold).link(format!("moveentry:{index}:{e}:-1")).end());
            }
            if e < last {
                row.push(Run::new("↓", sz::LEMMA, Color::Gold).link(format!("moveentry:{index}:{e}:1")).end());
            }
            row.push(Run::new("＋", sz::LEMMA, Color::Gold).link(format!("editentrynote:{index}:{e}")).end());
            row.push(Run::new("✕", sz::LEMMA, Color::Faded).link(format!("removeentry:{index}:{e}")).end());
        }
        out.push(Block::para(row));
        let joined = en.text.join(" ");
        let snap = if joined.chars().count() > 70 {
            format!("{}…", joined.chars().take(70).collect::<String>().trim_end())
        } else {
            joined
        };
        if !snap.is_empty() {
            out.push(Block::para(vec![Run::new(format!("“{snap}”"), sz::NOTE, Color::Faded).italic()]));
        }
        if let Some(note) = &en.note {
            if !note.is_empty() {
                out.push(Block::para(vec![Run::new(format!("— {note}"), sz::NOTE, Color::Mono)]));
            }
        }
    }
    let tail = doc("panel.closingHeader", format!("editthreadclosing:{index}"), &t.closing);
    if !tail.is_empty() {
        out.push(Block::Rule);
        out.extend(tail);
    }
    out
}

pub fn tags_list(src: &dyn PanelSource) -> Vec<Block> {
    let tags = src.tags();
    let mut out = vec![Block::para(vec![Run::new(sn("panel.tagsCount", tags.len()), sz::TITLE, Color::Ink).bold()])];
    if tags.is_empty() {
        out.push(Block::para(vec![Run::new(
            "No tags yet — open a word study and “＋ tag verse”.",
            sz::SMALL,
            Color::Faded,
        )
        .italic()]));
    }
    let row = |i: usize, t: &TagView| {
        Block::para(vec![
            Run::new(&t.name, sz::BODY, Color::Gold).link(format!("tag:{i}")),
            Run::new(format!("   {}", sp("panel.members", t.members.len())), sz::CAPTION, Color::Faded),
        ])
    };
    if tags.iter().all(|t| t.category.is_none()) {
        for (i, t) in tags.iter().enumerate() {
            out.push(row(i, t));
        }
        return out;
    }
    let mut headings: Vec<&str> = tags.iter().filter_map(|t| t.category.as_deref()).collect();
    headings.sort_by_key(|h| h.to_lowercase());
    headings.dedup();
    for h in headings {
        out.push(Block::para(vec![Run::new(h, sz::LABEL, Color::Ink).bold()]));
        for (i, t) in tags.iter().enumerate().filter(|(_, t)| t.category.as_deref() == Some(h)) {
            out.push(row(i, t));
        }
    }
    if tags.iter().any(|t| t.category.is_none()) {
        out.push(Block::para(vec![Run::new(s("tags.uncategorized"), sz::LABEL, Color::Ink).bold()]));
        for (i, t) in tags.iter().enumerate().filter(|(_, t)| t.category.is_none()) {
            out.push(row(i, t));
        }
    }
    out
}

pub fn tag_detail(src: &dyn PanelSource, index: usize) -> Vec<Block> {
    let tags = src.tags();
    let Some(t) = tags.get(index) else { return tags_list(src) };
    let mut out = vec![
        Block::para(vec![Run::new(&t.name, sz::TITLE, Color::Ink).bold()]),
        Block::para(vec![
            Run::new(sp("panel.members", t.members.len()), sz::SMALL, Color::Faded),
            Run::new("   ", sz::SMALL, Color::Ink),
            Run::new(s("panel.renameTag"), sz::CAPTION, Color::Faded).link(format!("renametag:{index}")),
            Run::new("   ", sz::SMALL, Color::Ink),
            Run::new(s("panel.deleteTag"), sz::CAPTION, Color::Faded).link(format!("deletetag:{index}")),
        ]),
    ];
    let verse_members = t.members.iter().filter(|m| m.kind == "verse").count();
    if verse_members >= 2 {
        out.push(Block::para(vec![
            Run::new(s("panel.makeWeave"), sz::LIST, Color::Gold).link(format!("makeweave:{index}")),
            Run::new(format!("   {}", s("panel.makeWeaveHint")), sz::CAPTION, Color::Faded),
        ]));
    }
    for m in &t.members {
        let mut runs = if let Some(v) = m.verse.as_deref().filter(|_| m.kind == "verse") {
            vec![go(v, m.display.as_deref().unwrap_or(v), sz::LIST)]
        } else {
            let s = m.strongs.clone().unwrap_or_default();
            vec![Run::new(format!("≈ {s}"), sz::LIST, Color::Gold).link(format!("occ:{s}"))]
        };
        if let Some(note) = &m.note {
            if !note.is_empty() {
                runs.push(Run::new(format!("   {note}"), sz::CAPTION, Color::Mono));
            }
        }
        out.push(Block::para(runs));
    }
    out
}

pub fn weaves_list(src: &dyn PanelSource) -> Vec<Block> {
    let mut ws = src.weaves();
    ws.sort_by_key(|w| std::cmp::Reverse(w.links.len()));
    let mut out = vec![Block::para(vec![Run::new(sn("panel.weaves", ws.len()), sz::TITLE, Color::Ink).bold()])];
    if ws.is_empty() {
        out.push(Block::para(vec![Run::new(s("panel.noWeaves"), sz::SMALL, Color::Faded).italic()]));
    }
    for w in &ws {
        let suffix = if w.suggested { " · suggested" } else { "" };
        out.push(Block::para(vec![
            Run::new(&w.name, sz::BODY, Color::Gold).link(format!("weave:{}", w.index)),
            Run::new(
                format!("   {} · {}{suffix}", w.kind_label, sp("panel.links", w.links.len())),
                sz::CAPTION,
                Color::Faded,
            ),
        ]));
    }
    out
}

pub fn suggested(src: &dyn PanelSource) -> Vec<Block> {
    let items = src.suggested();
    let mut out =
        vec![Block::para(vec![Run::new(sn("panel.suggestedWeaves", items.len()), sz::TITLE, Color::Ink).bold()])];
    if items.is_empty() {
        out.push(Block::para(vec![Run::new(s("panel.emptyQueue"), sz::SMALL, Color::Faded).italic()]));
    }
    for w in &items {
        out.push(Block::Rule);
        out.push(Block::para(vec![
            Run::new(&w.name, sz::SUGGEST_HEAD, Color::Ink).bold(),
            Run::new(format!("   {}", w.kind), sz::CAPTION, Color::Mono),
        ]));
        if !w.notes.is_empty() {
            out.push(Block::para(vec![Run::new(&w.notes, sz::NOTE, Color::Faded)]));
        }
        for l in w.links.iter().take(LIST_CAP) {
            let mut runs = vec![
                go(&l.a, &l.a_display, sz::LIST),
                Run::new("  ↔  ", sz::LIST, Color::Ink),
                go(&l.b, &l.b_display, sz::LIST),
            ];
            if !l.label.is_empty() {
                runs.push(Run::new(format!("   {}", l.label), sz::CAPTION, Color::Faded));
            }
            out.push(Block::para(runs));
        }
        if w.links.len() > LIST_CAP {
            out.push(Block::para(vec![Run::new(
                sn("panel.more", w.links.len() - LIST_CAP),
                sz::CAPTION,
                Color::Faded,
            )
            .italic()]));
        }
        let mut actions = Vec::new();
        if let Some(li) = w.lib_index {
            actions.push(Run::new(s("panel.compare"), sz::LIST, Color::Gold).link(format!("weave:{li}")));
            actions.push(Run::new("   ", sz::LIST, Color::Ink));
        }
        actions.push(Run::new(s("panel.approve"), sz::LIST, Color::Gold).link(format!("approve:{}", w.index)));
        actions.push(Run::new("   ", sz::LIST, Color::Ink));
        actions.push(Run::new(s("panel.reject"), sz::LIST, Color::Gold).link(format!("reject:{}", w.index)));
        if let Some(li) = w.lib_index {
            actions.push(Run::new("   ", sz::LIST, Color::Ink));
            actions.push(Run::new(s("panel.note"), sz::CAPTION, Color::Faded).link(format!("editweavenotes:{li}")));
        }
        out.push(Block::para(actions));
    }
    out
}

pub fn compare_card(src: &dyn PanelSource, index: usize) -> Vec<Block> {
    let weaves = src.weaves();
    let Some(w) = weaves.get(index) else { return Vec::new() };
    let suffix = if w.suggested { "  (suggested)" } else { "" };
    let mut out = vec![Block::para(vec![
        Run::new(&w.name, sz::TITLE, Color::Ink).bold(),
        Run::new(format!("   {}{suffix}", w.kind_label), sz::CAPTION, Color::Mono),
    ])];
    let mut head = vec![Run::new(sp("panel.links", w.links.len()), sz::SMALL, Color::Faded)];
    head.push(Run::new("   ", sz::SMALL, Color::Ink));
    head.push(Run::new(s("panel.note"), sz::CAPTION, Color::Faded).link(format!("editweavenotes:{index}")));
    if !w.suggested {
        head.push(Run::new("   ", sz::SMALL, Color::Ink));
        head.push(Run::new(s("panel.deleteWeave"), sz::CAPTION, Color::Faded).link(format!("deleteweave:{index}")));
    }
    out.push(Block::para(head));
    if !w.notes.is_empty() {
        out.push(Block::para(vec![Run::new(&w.notes, sz::NOTE, Color::Faded)]));
    }
    for l in w.links.iter().take(LIST_CAP) {
        out.push(Block::Rule);
        if !l.label.is_empty() {
            out.push(Block::para(vec![Run::new(format!("“{}”", l.label), sz::NOTE, Color::Gold)]));
        }
        compare_side(src, &l.a, &l.a_display, l.span_a, &mut out);
        compare_side(src, &l.b, &l.b_display, l.span_b, &mut out);
    }
    if w.links.len() > LIST_CAP {
        out.push(Block::para(vec![
            Run::new(sn("panel.more", w.links.len() - LIST_CAP), sz::CAPTION, Color::Faded).italic()
        ]));
    }
    out
}

fn compare_side(src: &dyn PanelSource, refkey: &str, display: &str, span: Option<[u16; 2]>, out: &mut Vec<Block>) {
    out.push(Block::para(vec![go(refkey, display, sz::LIST)]));
    let Some(vt) = src.verse_tokens(refkey) else { return };
    let mut runs = Vec::new();
    for (ti, t) in vt.tokens.iter().enumerate() {
        let in_span = span.is_some_and(|[lo, hi]| ti as u16 >= lo && ti as u16 <= hi);
        let mut r = Run::new(format!("{} ", t.render), sz::NOTE, if t.added { Color::Faded } else { Color::Ink });
        r.bold = in_span;
        r.italic = t.added;
        runs.push(r);
    }
    out.push(Block::Para { runs, indent: true, top_gap: false, drag: None });
}

pub fn search(src: &dyn PanelSource, query: &str) -> Vec<Block> {
    search_in(src, query, "all", crate::search::SearchMatch::default().token()).blocks
}

#[derive(Debug, Clone, Default)]
pub struct SearchBlocks {
    pub blocks: Vec<Block>,
    pub counts: Option<crate::search::MatchCounts>,
}

pub fn search_in(src: &dyn PanelSource, query: &str, scope: &str, matching: &str) -> SearchBlocks {
    match src.search_scoped(query, scope, matching) {
        SearchView::Goto { book, chapter, verse, display } => {
            let uri = match verse {
                Some(v) => format!("go:{book}:{chapter}:{v}"),
                None => format!("go:{book}:{chapter}"),
            };
            SearchBlocks {
                blocks: vec![Block::para(vec![Run::new(
                    crate::i18n::t(crate::i18n::active(), "panel.goTo", &[("passage", &display)]),
                    sz::SEARCH_GOTO,
                    Color::Gold,
                )
                .link(uri)])],
                counts: None,
            }
        }
        SearchView::Hits { how, total, capped, hits, counts, book } => {
            let mut out = Vec::new();
            if let Some((book, display)) = &book {
                out.push(Block::para(vec![Run::new(
                    crate::i18n::t(crate::i18n::active(), "panel.goTo", &[("passage", display)]),
                    sz::LIST,
                    Color::Gold,
                )
                .link(format!("go:{book}:1"))]));
            }
            out.push(Block::para(vec![Run::new(sp("panel.results", total), sz::SUGGEST_HEAD, Color::Ink).bold()]));
            if !how.is_empty() {
                out.push(Block::para(vec![Run::new(how, sz::CAPTION, Color::Faded).italic()]));
            }
            if total == 0 {
                out.push(Block::para(vec![Run::new(s("search.noMatch"), sz::SMALL, Color::Faded).italic()]));
            }
            for h in &hits {
                let mut runs = vec![go(&h.verse, &h.display, sz::LIST)];
                if !h.why.is_empty() {
                    runs.push(Run::new(format!("   {}", h.why), sz::CAPTION, Color::Mono));
                }
                if h.note {
                    runs.push(Run::new(format!("   {}", s("panel.hasNote")), sz::CAPTION, Color::Gold));
                }
                out.push(Block::para(runs));
                if let Some(snip) = snippet(src, &h.verse, query) {
                    out.push(snip);
                }
            }
            if capped {
                out.push(Block::para(vec![Run::new(
                    format!("… {}", sa("search.more", &[("n", &total.saturating_sub(hits.len()).to_string())])),
                    sz::CAPTION,
                    Color::Faded,
                )
                .italic()]));
            }
            SearchBlocks { blocks: out, counts: Some(counts) }
        }
    }
}

fn snippet(src: &dyn PanelSource, refkey: &str, query: &str) -> Option<Block> {
    let body = src.verse_body(refkey)?;
    let chars: Vec<char> = body.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let needle: Vec<char> = query.split_whitespace().next().unwrap_or("").chars().collect();
    let at = find_ci(&chars, &needle);

    const WINDOW: usize = 46;
    let (mut start, mut end) = match at {
        None => (0usize, chars.len().min(2 * WINDOW)),
        Some(a) => (a.saturating_sub(WINDOW), (a + needle.len() + WINDOW).min(chars.len())),
    };
    while start > 0 && chars[start - 1] != ' ' {
        start -= 1;
    }
    while end < chars.len() && chars[end] != ' ' {
        end += 1;
    }
    let slice = |lo: usize, hi: usize| chars[lo..hi].iter().collect::<String>();

    let mut runs = Vec::new();
    if start > 0 {
        runs.push(Run::new("…", sz::CAPTION, Color::Faded));
    }
    match at {
        Some(a) if a >= start => {
            runs.push(Run::new(slice(start, a), sz::CAPTION, Color::Faded));
            runs.push(Run::new(slice(a, a + needle.len()), sz::CAPTION, Color::Ink).bold());
            runs.push(Run::new(slice(a + needle.len(), end), sz::CAPTION, Color::Faded));
        }
        _ => runs.push(Run::new(slice(start, end), sz::CAPTION, Color::Faded)),
    }
    if end < chars.len() {
        runs.push(Run::new("…", sz::CAPTION, Color::Faded));
    }
    Some(Block::Para { runs, indent: true, top_gap: false, drag: None })
}

fn guide_section(out: &mut Vec<Block>, lang: i18n::Lang, title: &str, paras: &[&str]) {
    out.push(Block::section(i18n::t(lang, title, &[])));
    for p in paras {
        out.push(Block::para(vec![Run::new(i18n::t(lang, p, &[]), sz::BODY, Color::Ink)]));
    }
}

const GUIDE_LABELS: [(&str, &str); 54] = [
    ("addThread", "menu.addThread"),
    ("again", "plans.again"),
    ("answered", "prayer.markAnswered"),
    ("appearance", "settings.pageAppearance"),
    ("backup", "shell.backup"),
    ("bibleMap", "settings.canonStrip"),
    ("blankOut", "memorize.modeBlank"),
    ("browseWeaves", "weaves.browse"),
    ("classic", "settings.wordingClassic"),
    ("conceptStudy", "explore.conceptStudy"),
    ("continuousScroll", "settings.continuousScroll"),
    ("favourite", "hymnal.favourite"),
    ("favourites", "hymnal.favourites"),
    ("firstLetters", "memorize.modeFirst"),
    ("goTo", "booknav.goTo"),
    ("hideTopBar", "settings.hideTopBar"),
    ("history", "shell.history"),
    ("includeChurch", "share.includeChurch"),
    ("language", "settings.language"),
    ("linkOptions", "share.options"),
    ("markBook", "booknav.markBook"),
    ("markRead", "booknav.markRead"),
    ("memorize", "nav.memorize"),
    ("memorizePassage", "menu.memorizePassage"),
    ("memorizeVerse", "menu.memorizeVerse"),
    ("modernized", "settings.wordingModern"),
    ("ongoing", "prayer.ongoing"),
    ("otherThreads", "share.presentOther"),
    ("ownBible", "own.start"),
    ("pageTurn", "settings.pageTurn"),
    ("pin", "prayer.pin"),
    ("plans", "explore.plans"),
    ("pray", "nav.pray"),
    ("prayed", "prayer.prayed"),
    ("prayersPerDay", "settings.prayersPerDay"),
    ("present", "nav.present"),
    ("read", "pane.chapterRead"),
    ("reading", "settings.pageReading"),
    ("readingSpeed", "settings.readingSpeed"),
    ("reviewWeaves", "weaves.review"),
    ("sameRoot", "panel.familyOn"),
    ("scrollTogether", "pane.linkScroll"),
    ("settings", "shell.settings"),
    ("share", "nav.share"),
    ("shareLink", "menu.shareLink"),
    ("showOutline", "present.showOutline"),
    ("sing", "nav.sing"),
    ("study", "nav.study"),
    ("tag", "menu.tag"),
    ("theGospel", "share.presentGospel"),
    ("typeIt", "memorize.modeTyped"),
    ("versePerLine", "settings.versePerLine"),
    ("wording", "settings.wording"),
    ("yourChurch", "settings.church"),
];

fn guide_figures() -> [(&'static str, String); 6] {
    let percent = |f: f64| format!("{:.0}", f * 100.0);
    [
        ("complete", percent(f64::from(crate::reading::COMPLETE_AT))),
        ("freshDays", crate::reading::FRESH_DAYS.to_string()),
        ("hold", percent(crate::standing::HOLD)),
        ("beat", percent(crate::standing::BEAT - 1.0)),
        ("known", crate::standing::MEM_TIERS[0].to_string()),
        ("logDays", crate::memory::LOG_DAYS.to_string()),
    ]
}

struct Guide {
    lang: i18n::Lang,
    words: Vec<(&'static str, String)>,
}

impl Guide {
    fn new(lang: i18n::Lang) -> Self {
        let mut words: Vec<(&'static str, String)> =
            GUIDE_LABELS.iter().map(|(name, key)| (*name, i18n::t(lang, key, &[]))).collect();
        words.extend(guide_figures());
        Self { lang, words }
    }

    fn text(&self, key: &str) -> String {
        let args: Vec<(&str, &str)> = self.words.iter().map(|(name, word)| (*name, word.as_str())).collect();
        i18n::t(self.lang, key, &args)
    }

    fn paras(&self, out: &mut Vec<Block>, paras: &[&str]) {
        for p in paras {
            out.push(Block::para(vec![Run::new(self.text(p), sz::BODY, Color::Ink)]));
        }
    }

    fn section(&self, out: &mut Vec<Block>, title: &str, paras: &[&str]) {
        out.push(Block::section(self.text(title)));
        self.paras(out, paras);
    }

    fn step(&self, out: &mut Vec<Block>, title: &str, paras: &[&str]) {
        out.push(Block::para(vec![Run::new(self.text(title), sz::LABEL, Color::Ink).bold()]));
        self.paras(out, paras);
    }
}

pub fn guide_blocks(rows: crate::rows::RowSet) -> Vec<Block> {
    guide_blocks_in(i18n::active(), rows)
}

fn greek_guide(g: &Guide, out: &mut Vec<Block>) {
    use crate::greek;
    g.section(out, "guide.greek.title", &["guide.greek.p1"]);
    for row in &greek::ALPHABET {
        out.push(Block::Para {
            runs: vec![
                Run::new(format!("{} {}", row.upper, row.lower), sz::BODY, Color::Ink).bold(),
                Run::new(format!("  {} · {}  ", row.name, greek::romanise(row.name)), sz::SMALL, Color::Faded),
                Run::new(g.text(row.sound), sz::BODY, Color::Ink),
            ],
            indent: false,
            top_gap: false,
            drag: None,
        });
    }
    g.paras(out, &greek::GUIDE_NOTES);
}

fn hebrew_guide(g: &Guide, out: &mut Vec<Block>) {
    use crate::hebrew;
    g.section(out, "guide.hebrew.title", &["guide.hebrew.p1"]);
    for row in &hebrew::ALPHABET {
        out.push(Block::Para {
            runs: vec![
                Run::new(row.letter.to_string(), sz::BODY, Color::Ink).bold(),
                Run::new(format!("  {}  ", row.name), sz::SMALL, Color::Faded),
                Run::new(g.text(row.sound), sz::BODY, Color::Ink),
            ],
            indent: false,
            top_gap: false,
            drag: None,
        });
    }
    g.paras(out, &hebrew::GUIDE_NOTES);
}

pub fn guide_blocks_in(lang: i18n::Lang, rows: crate::rows::RowSet) -> Vec<Block> {
    let g = Guide::new(lang);
    let mut out = vec![Block::para(vec![Run::new(g.text("guide.title"), sz::TITLE, Color::Ink).bold()])];

    g.section(
        &mut out,
        "guide.read.title",
        &["guide.read.p1", "guide.read.p2", "guide.read.p5", "guide.read.p3", "guide.read.p4"],
    );
    g.step(&mut out, "guide.options.title", &["guide.options.p1"]);
    if lang.spec().modernization.is_some() {
        g.step(&mut out, "guide.plain.title", &["guide.plain.p1"]);
    }
    g.step(
        &mut out,
        "guide.map.title",
        &["guide.map.p1", "guide.map.p2", "guide.map.p5", "guide.map.p3", "guide.map.p4"],
    );
    g.step(&mut out, "guide.languages.title", &["guide.languages.p1", "guide.languages.p2"]);
    if !rows.is_plain() {
        greek_guide(&g, &mut out);
        hebrew_guide(&g, &mut out);
    }

    g.section(&mut out, "guide.study.title", &["guide.study.p1", "guide.study.p2", "guide.study.p3"]);
    g.step(&mut out, "guide.weaves.title", &["guide.weaves.p1", "guide.weaves.p2"]);
    g.step(&mut out, "guide.tags.title", &["guide.tags.p1"]);

    g.section(&mut out, "guide.memorize.title", &["guide.memorize.p1", "guide.memorize.p2"]);

    g.section(&mut out, "guide.pray.title", &["guide.pray.p1", "guide.pray.p2", "guide.pray.p3", "guide.pray.p4"]);
    g.step(
        &mut out,
        "guide.activity.title",
        &["guide.activity.p1", "guide.activity.p2", "guide.activity.p3", "guide.activity.p4"],
    );

    g.section(&mut out, "guide.plans.title", &["guide.plans.p1", "guide.plans.p2", "guide.plans.p3"]);

    g.section(&mut out, "guide.sing.title", &["guide.sing.p1"]);

    g.section(&mut out, "guide.teach.title", &["guide.teach.p1", "guide.teach.p2"]);
    g.step(&mut out, "guide.preach.title", &["guide.preach.p1"]);

    g.section(&mut out, "guide.gospel.title", &["guide.gospel.p1"]);
    g.step(&mut out, "guide.shareThread.title", &["guide.shareThread.p1", "guide.shareThread.p2"]);
    g.step(&mut out, "guide.church.title", &["guide.church.p1"]);

    g.section(&mut out, "guide.yours.title", &["guide.yours.p1", "guide.yours.p2", "guide.yours.p3"]);

    out.push(Block::Rule);
    out.push(Block::para(vec![Run::new(i18n::t(lang, "panel.shortcutsHint", &[]), sz::SMALL, Color::Faded)]));
    out
}

pub const ABOUT_VERSES: [&str; 3] = ["2Tim 3:16", "1Tim 1:18", "Eph 6:12"];

#[derive(Debug, Clone, PartialEq)]
pub struct AboutVerse {
    pub refkey: String,
    pub display: String,
    pub body: String,
}

fn about_body(out: &mut Vec<Block>, lang: i18n::Lang, verses: &[AboutVerse]) {
    out.push(Block::para(vec![Run::new(i18n::t(lang, "about.heading", &[]), sz::TITLE, Color::Ink).bold()]));
    for v in verses {
        out.push(Block::para(vec![
            Run::new(&v.body, sz::BODY, Color::Ink),
            Run::new("  ", sz::SMALL, Color::Faded),
            Run::new(&v.display, sz::SMALL, Color::Gold).link(go_uri(&v.refkey)),
        ]));
    }
    if !verses.is_empty() {
        out.push(Block::Rule);
    }
    out.push(Block::para(vec![Run::new(i18n::t(lang, "about.lede", &[]), sz::BODY, Color::Ink)]));
    let hosts: Vec<&str> =
        crate::church::MIRRORS.iter().map(|m| m.trim_start_matches("https://").trim_end_matches('/')).collect();
    out.push(Block::para(vec![Run::new(
        i18n::t(lang, "about.addresses", &[("hosts", &hosts.join(", "))]),
        sz::SMALL,
        Color::Faded,
    )]));
    if lang.spec().modernization.is_some() {
        guide_section(out, lang, "about.text.title", &["about.text.p1", "about.text.p2"]);
    } else {
        guide_section(out, lang, "about.text.title", &["about.text.p1"]);
    }
    guide_section(out, lang, "about.covenant.title", &["about.covenant.p1"]);
}

pub fn about_blocks(verses: &[AboutVerse]) -> Vec<Block> {
    about_blocks_in(i18n::active(), verses)
}

pub fn about_blocks_in(lang: i18n::Lang, verses: &[AboutVerse]) -> Vec<Block> {
    let mut out = Vec::new();
    about_body(&mut out, lang, verses);
    out
}

fn find_ci(haystack: &[char], needle: &[char]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    let fold = |c: char| c.to_ascii_lowercase();
    'outer: for i in 0..=haystack.len() - needle.len() {
        for j in 0..needle.len() {
            if fold(haystack[i + j]) != fold(needle[j]) {
                continue 'outer;
            }
        }
        return Some(i);
    }
    None
}

#[cfg(test)]
mod tests;
