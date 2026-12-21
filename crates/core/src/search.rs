use crate::canon;
use crate::corpus::{Corpus, Verse};
use crate::reference::VRef;
use std::collections::{HashMap, HashSet};

pub const HIT_CAP: usize = 200;

const NT_FIRST_ORDER: usize = 39;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SearchScope {
    #[default]
    All,
    Book(String),
    Chapter(String, u16),
    OldTestament,
    NewTestament,
    Span {
        from_book: String,
        from_chapter: u16,
        to_book: String,
        to_chapter: u16,
    },
}

impl SearchScope {
    pub fn token(&self) -> String {
        match self {
            SearchScope::All => "all".to_string(),
            SearchScope::OldTestament => "ot".to_string(),
            SearchScope::NewTestament => "nt".to_string(),
            SearchScope::Book(b) => format!("book:{b}"),
            SearchScope::Chapter(b, c) => format!("chapter:{b}:{c}"),
            SearchScope::Span { from_book, from_chapter, to_book, to_chapter } => {
                format!("span:{from_book}:{from_chapter}:{to_book}:{to_chapter}")
            }
        }
    }

    pub fn parse(t: &str) -> Option<SearchScope> {
        match t {
            "all" => return Some(SearchScope::All),
            "ot" => return Some(SearchScope::OldTestament),
            "nt" => return Some(SearchScope::NewTestament),
            _ => {}
        }
        if let Some(b) = t.strip_prefix("book:") {
            return (!b.is_empty()).then(|| SearchScope::Book(b.to_string()));
        }
        if let Some(rest) = t.strip_prefix("chapter:") {
            let (b, c) = rest.rsplit_once(':')?;
            let ch: u16 = c.parse().ok()?;
            return (!b.is_empty() && ch >= 1).then(|| SearchScope::Chapter(b.to_string(), ch));
        }
        if let Some(rest) = t.strip_prefix("span:") {
            let parts: Vec<&str> = rest.split(':').collect();
            let [b1, c1, b2, c2] = parts[..] else { return None };
            let (from_chapter, to_chapter) = (c1.parse().ok()?, c2.parse().ok()?);
            if b1.is_empty() || b2.is_empty() || from_chapter < 1 || to_chapter < 1 {
                return None;
            }
            return Some(SearchScope::Span {
                from_book: b1.to_string(),
                from_chapter,
                to_book: b2.to_string(),
                to_chapter,
            });
        }
        None
    }

    pub fn resolve(&self, corpus: &Corpus) -> Option<std::ops::Range<usize>> {
        match self {
            SearchScope::All => None,
            SearchScope::OldTestament => Some(0..nt_start(corpus)),
            SearchScope::NewTestament => Some(nt_start(corpus)..corpus.len()),
            SearchScope::Book(b) => Some(corpus.book_range(b).unwrap_or(0..0)),
            SearchScope::Chapter(b, c) => Some(corpus.chapter_range(b, *c).unwrap_or(0..0)),
            SearchScope::Span { from_book, from_chapter, to_book, to_chapter } => {
                let a = chapter_bounds(corpus, from_book, *from_chapter);
                let z = chapter_bounds(corpus, to_book, *to_chapter);
                Some(match (a, z) {
                    (Some(a), Some(z)) => {
                        if a.start <= z.start {
                            a.start..z.end
                        } else {
                            z.start..a.end
                        }
                    }
                    _ => 0..0,
                })
            }
        }
    }
}

fn chapter_bounds(corpus: &Corpus, book: &str, chapter: u16) -> Option<std::ops::Range<usize>> {
    let last = corpus.chapter_count(book);
    corpus.chapter_range(book, chapter.clamp(1, last.max(1)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum SearchMatch {
    Exact,
    #[default]
    Forms,
    Similar,
}

impl SearchMatch {
    pub fn token(self) -> &'static str {
        match self {
            SearchMatch::Exact => "exact",
            SearchMatch::Forms => "forms",
            SearchMatch::Similar => "similar",
        }
    }

    pub fn parse(t: &str) -> Option<SearchMatch> {
        match t {
            "exact" => Some(SearchMatch::Exact),
            "forms" => Some(SearchMatch::Forms),
            "similar" => Some(SearchMatch::Similar),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MatchCounts {
    pub exact: usize,
    pub forms: usize,
    pub similar: usize,
}

impl MatchCounts {
    pub fn at(&self, m: SearchMatch) -> usize {
        match m {
            SearchMatch::Exact => self.exact,
            SearchMatch::Forms => self.forms,
            SearchMatch::Similar => self.similar,
        }
    }

    fn flat(n: usize) -> Self {
        MatchCounts { exact: n, forms: n, similar: n }
    }
}

fn nt_start(corpus: &Corpus) -> usize {
    canon::book_ids()
        .skip(NT_FIRST_ORDER)
        .find_map(|b| corpus.book_range(b).map(|r| r.start))
        .unwrap_or_else(|| corpus.len())
}

#[derive(Debug, Clone, Default)]
pub struct SearchIx {
    word: HashMap<String, Vec<usize>>,
    stems: HashMap<String, Vec<String>>,
    word_lem: HashMap<String, Vec<String>>,
    lemma_ix: HashMap<String, Vec<usize>>,
    notes_lc: Option<Vec<(usize, String)>>,
}

#[derive(Debug, Default)]
pub struct SearchIxBuilder {
    word: HashMap<String, Vec<usize>>,
    lemma_ix: HashMap<String, Vec<usize>>,
    word_lem: HashMap<String, HashSet<String>>,
    next: usize,
}

impl SearchIxBuilder {
    pub fn feed(&mut self, corpus: &Corpus, n: usize) -> bool {
        let end = (self.next + n).min(corpus.len());
        for i in self.next..end {
            let Some(v) = corpus.verse_at(i) else { continue };
            self.fold(i, v);
        }
        self.next = end;
        end < corpus.len()
    }

    pub fn finish(self) -> SearchIx {
        SearchIx::finalize(self.word, self.lemma_ix, self.word_lem)
    }
}

impl SearchIx {
    pub fn build(corpus: &Corpus) -> Self {
        let mut b = SearchIxBuilder::default();
        while b.feed(corpus, 4096) {}
        b.finish()
    }
}

impl SearchIxBuilder {
    fn fold(&mut self, i: usize, v: &Verse) {
        let mut lemmas_here: HashSet<&str> = HashSet::new();
        for t in &v.tokens {
            let w = fold_word(&t.word);
            match self.word.get_mut(&w) {
                Some(idxs) => idxs.push(i),
                None => {
                    self.word.insert(w.clone(), vec![i]);
                }
            }
            if !t.strongs.is_empty() {
                let lems = match self.word_lem.get_mut(&w) {
                    Some(lems) => lems,
                    None => self.word_lem.entry(w.clone()).or_default(),
                };
                for s in &t.strongs {
                    lemmas_here.insert(s.as_str());
                    if !lems.contains(s.as_str()) {
                        lems.insert(s.clone());
                    }
                }
            }
        }
        for s in lemmas_here {
            self.lemma_ix.entry(s.to_string()).or_default().push(i);
        }
    }
}

impl SearchIx {
    fn finalize(
        mut word: HashMap<String, Vec<usize>>,
        mut lemma_ix: HashMap<String, Vec<usize>>,
        word_lem: HashMap<String, HashSet<String>>,
    ) -> Self {
        for v in word.values_mut() {
            v.dedup();
        }
        for v in lemma_ix.values_mut() {
            v.dedup();
        }

        let mut stems: HashMap<String, Vec<String>> = HashMap::new();
        for w in word.keys() {
            stems.entry(stem_word(w)).or_default().push(w.clone());
        }

        let word_lem = word_lem
            .into_iter()
            .map(|(k, set)| {
                let mut v: Vec<String> = set.into_iter().collect();
                v.sort();
                (k, v)
            })
            .collect();

        SearchIx { word, stems, word_lem, lemma_ix, notes_lc: None }
    }

    pub fn attach_notes(&mut self, corpus: &Corpus, notes: &Notes) {
        let mut lc: Vec<(usize, String)> =
            notes.iter().filter_map(|(r, ns)| corpus.index_of(r).map(|i| (i, ns.join("\n").to_lowercase()))).collect();
        lc.sort_unstable_by_key(|(i, _)| *i);
        self.notes_lc = Some(lc);
    }

    pub fn distinct_words(&self) -> usize {
        self.word.len()
    }

    pub fn word_verses(&self, folded: &str) -> &[usize] {
        self.word_idxs(folded)
    }

    pub fn lemma_verses(&self, code: &str) -> &[usize] {
        self.lemma_idxs(code)
    }

    pub fn stem_group(&self, folded: &str) -> &[String] {
        self.stems.get(&stem_word(folded)).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn stem_verses(&self, folded: &str) -> Vec<usize> {
        let group = self.stem_group(folded);
        if group.len() <= 1 {
            return self.word_idxs(folded).to_vec();
        }
        let mut out: Vec<usize> = Vec::new();
        for w in group {
            out.extend_from_slice(self.word_idxs(w));
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    fn word_idxs(&self, w: &str) -> &[usize] {
        self.word.get(w).map(Vec::as_slice).unwrap_or(&[])
    }
    fn lemma_idxs(&self, lemma: &str) -> &[usize] {
        self.lemma_ix.get(lemma).map(Vec::as_slice).unwrap_or(&[])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub vref: VRef,
    pub note: bool,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchAnswer {
    GoTo { book: String, chapter: u16, verse: Option<u16> },
    Hits { how: String, total: usize, hits: Vec<SearchHit>, counts: MatchCounts },
}

pub type Notes = HashMap<VRef, Vec<String>>;

pub fn run_search(corpus: &Corpus, notes: &Notes, ix: &SearchIx, raw_query: &str) -> Option<SearchAnswer> {
    run_search_scoped(corpus, notes, ix, raw_query, &SearchScope::All, SearchMatch::default())
}

pub fn run_search_scoped(
    corpus: &Corpus,
    notes: &Notes,
    ix: &SearchIx,
    raw_query: &str,
    scope: &SearchScope,
    matching: SearchMatch,
) -> Option<SearchAnswer> {
    let q = raw_query.trim();
    if q.is_empty() {
        return None;
    }
    let book = book_query(q);
    if book.is_none() {
        if let Some((book, chapter, verse)) = parse_ref_query(corpus, q) {
            return Some(SearchAnswer::GoTo { book, chapter, verse });
        }
    }
    let go_to_book = |book: Option<String>| book.map(|book| SearchAnswer::GoTo { book, chapter: 1, verse: None });
    let range = scope.resolve(corpus);
    if let Some(fq) = parse_form_query(q) {
        return Some(form_search_scoped(corpus, ix, &fq, range));
    }

    let qws: Vec<String> =
        q.split_whitespace().map(normalize_word).flat_map(|w| split_han(&w)).filter(|w| !w.is_empty()).collect();
    if qws.is_empty() {
        return go_to_book(book);
    }

    let (how, rows, counts) = if qws.len() == 1 {
        single_word(corpus, notes, ix, &qws[0], range, matching)
    } else {
        multi_word(corpus, notes, ix, &qws, range, matching)
    };
    if book.is_some() && counts.at(matching) == 0 {
        return go_to_book(book);
    }

    let hits = rows
        .kept
        .into_iter()
        .filter_map(|(i, note, why)| corpus.verse_at(i).map(|v| SearchHit { vref: v.vref(), note, why: why.render() }))
        .collect();
    let how = if how.is_empty() { String::new() } else { crate::i18n::t(crate::i18n::active(), how, &[]) };
    Some(SearchAnswer::Hits { how, total: counts.at(matching), hits, counts })
}

fn note_idxs(corpus: &Corpus, notes: &Notes, ix: &SearchIx, needle: &str) -> Vec<usize> {
    if let Some(lc) = &ix.notes_lc {
        return lc.iter().filter(|(_, text)| text.contains(needle)).map(|(i, _)| *i).collect();
    }
    let mut idxs: Vec<usize> = notes
        .iter()
        .filter(|(_, ns)| ns.iter().any(|n| n.to_lowercase().contains(needle)))
        .filter_map(|(r, _)| corpus.index_of(r))
        .collect();
    idxs.sort_unstable();
    idxs
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Why<'a> {
    Plain,
    Variant,
    Also(&'a str),
    Typo,
}

impl Why<'_> {
    fn render(self) -> String {
        let lang = crate::i18n::active();
        match self {
            Why::Plain => String::new(),
            Why::Variant => crate::i18n::t(lang, "search.whyForm", &[]),
            Why::Also(lemma) => crate::i18n::t(lang, "search.whyLemma", &[("code", lemma)]),
            Why::Typo => crate::i18n::t(lang, "search.whySimilar", &[]),
        }
    }
}

struct Seen(Vec<u64>);

impl Seen {
    fn new(verses: usize) -> Self {
        Seen(vec![0u64; verses / 64 + 1])
    }
    fn insert(&mut self, i: usize) -> bool {
        let bit = 1u64 << (i % 64);
        match self.0.get_mut(i / 64) {
            Some(slot) => {
                let fresh = *slot & bit == 0;
                *slot |= bit;
                fresh
            }
            None => true,
        }
    }
}

struct Rows<'a> {
    seen: Seen,
    kept: Vec<(usize, bool, Why<'a>)>,
    total: usize,
    keeping: bool,
    scope: Option<std::ops::Range<usize>>,
}

impl<'a> Rows<'a> {
    fn new(corpus: &Corpus, scope: Option<std::ops::Range<usize>>) -> Self {
        Rows { seen: Seen::new(corpus.len()), kept: Vec::new(), total: 0, keeping: true, scope }
    }

    fn push(&mut self, i: usize, note: bool, why: Why<'a>) -> bool {
        if let Some(r) = &self.scope {
            if !r.contains(&i) {
                return false;
            }
        }
        if !self.seen.insert(i) {
            return false;
        }
        self.total += 1;
        if self.keeping && self.kept.len() < HIT_CAP {
            self.kept.push((i, note, why));
        }
        true
    }

    fn push_all(&mut self, idxs: impl IntoIterator<Item = usize>, note: bool, why: Why<'a>) -> usize {
        idxs.into_iter().filter(|&i| self.push(i, note, why)).count()
    }
}

const HOW_FORMS: &str = "search.howForms";
const HOW_SIMILAR: &str = "search.howSimilar";
const HOW_EVERY_WORD: &str = "search.howEveryWord";

fn single_word<'a>(
    corpus: &Corpus,
    notes: &Notes,
    ix: &'a SearchIx,
    w: &str,
    scope: Option<std::ops::Range<usize>>,
    m: SearchMatch,
) -> (&'static str, Rows<'a>, MatchCounts) {
    let mut rows = Rows::new(corpus, scope);
    let mut counts = MatchCounts::default();

    let exact = rows.push_all(ix.word_idxs(w).iter().copied(), false, Why::Plain);
    let note_only = rows.push_all(note_idxs(corpus, notes, ix, w), true, Why::Plain);
    counts.exact = rows.total;

    rows.keeping = m >= SearchMatch::Forms;
    let variants = rows.push_all(variant_idxs(ix, w), false, Why::Variant);
    counts.forms = rows.total;

    rows.keeping = m >= SearchMatch::Similar;
    let mut renders = 0;
    for (i, lemma) in rendering_idxs(ix, w) {
        if rows.push(i, false, Why::Also(lemma)) {
            renders += 1;
        }
    }

    let typos = if rows.kept.len() >= HIT_CAP { 0 } else { rows.push_all(fuzzy_idxs(ix, w), false, Why::Typo) };
    counts.similar = rows.total;

    let how = if exact > 0 || note_only > 0 {
        ""
    } else if m >= SearchMatch::Forms && variants > 0 {
        HOW_FORMS
    } else if m >= SearchMatch::Similar && (renders > 0 || typos > 0) {
        HOW_SIMILAR
    } else {
        ""
    };
    (how, rows, counts)
}

fn variant_idxs(ix: &SearchIx, w: &str) -> Vec<usize> {
    let mut idxs: Vec<usize> = Vec::new();
    if let Some(words) = ix.stems.get(&stem_word(w)) {
        for v in words {
            if v != w {
                idxs.extend_from_slice(ix.word_idxs(v));
            }
        }
    }
    idxs.sort_unstable();
    idxs
}

fn rendering_idxs<'a>(ix: &'a SearchIx, w: &str) -> Vec<(usize, &'a str)> {
    let mut hits: Vec<(usize, &str)> = Vec::new();
    if let Some(lemmas) = ix.word_lem.get(w) {
        for lemma in lemmas {
            for &i in ix.lemma_idxs(lemma) {
                hits.push((i, lemma.as_str()));
            }
        }
    }
    hits.sort_by_key(|(i, _)| *i);
    hits
}

fn fuzzy_idxs(ix: &SearchIx, w: &str) -> Vec<usize> {
    let mut near = near_words(ix, w);
    near.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(b.0)));

    let mut idxs = Vec::new();
    for (v, _) in near {
        idxs.extend_from_slice(ix.word_idxs(v));
    }
    idxs
}

fn near_words<'a>(ix: &'a SearchIx, w: &str) -> Vec<(&'a String, usize)> {
    let q: Vec<char> = w.chars().collect();
    let d = fuzzy_max(q.len());
    if d < 1 {
        return Vec::new();
    }
    let mut buf = Lev::default();
    let mut near = Vec::new();
    for v in ix.word.keys() {
        if v.as_str() == w {
            continue;
        }
        if let Some(dist) = levenshtein_within(&q, v, d, &mut buf) {
            if dist >= 1 {
                near.push((v, dist));
            }
        }
    }
    near
}

fn multi_word<'a>(
    corpus: &Corpus,
    notes: &Notes,
    ix: &SearchIx,
    qws: &[String],
    scope: Option<std::ops::Range<usize>>,
    m: SearchMatch,
) -> (&'static str, Rows<'a>, MatchCounts) {
    let in_scope = |i: &usize| scope.as_ref().is_none_or(|r| r.contains(i));
    let level = |groups: &[Vec<&str>], postings: &[&[usize]]| -> (Vec<usize>, Vec<usize>) {
        let every: Vec<usize> = and_idxs(postings).into_iter().filter(in_scope).collect();
        let phrase: Vec<usize> =
            every.iter().copied().filter(|&i| corpus.verse_at(i).is_some_and(|v| phrase_in_verse(groups, v))).collect();
        (phrase, every)
    };

    let exact_groups: Vec<Vec<&str>> = qws.iter().map(|w| vec![w.as_str()]).collect();
    let exact_postings: Vec<&[usize]> = qws.iter().map(|w| ix.word_idxs(w)).collect();
    let (phrase, every) = level(&exact_groups, &exact_postings);

    let mut rows = Rows::new(corpus, scope.clone());
    let mut counts = MatchCounts::default();
    rows.push_all(if phrase.is_empty() { every.iter().copied() } else { phrase.iter().copied() }, false, Why::Plain);
    let mut needle = String::new();
    for w in qws {
        if !needle.is_empty() {
            let snug = needle.chars().last().is_some_and(is_han) && w.chars().next().is_some_and(is_han);
            if !snug {
                needle.push(' ');
            }
        }
        needle.push_str(w);
    }
    rows.push_all(note_idxs(corpus, notes, ix, &needle), true, Why::Plain);
    counts.exact = rows.total;
    let mut how = if phrase.is_empty() && !every.is_empty() { HOW_EVERY_WORD } else { "" };

    rows.keeping = m >= SearchMatch::Forms;
    let forms_groups: Vec<Vec<&str>> = qws
        .iter()
        .map(|w| {
            let group = ix.stem_group(w);
            if group.is_empty() {
                vec![w.as_str()]
            } else {
                group.iter().map(String::as_str).collect()
            }
        })
        .collect();
    let widened = forms_groups.iter().zip(qws).any(|(g, w)| g.len() != 1 || g[0] != w);
    if widened {
        let forms_postings: Vec<Vec<usize>> = qws.iter().map(|w| ix.stem_verses(w)).collect();
        let forms_slices: Vec<&[usize]> = forms_postings.iter().map(Vec::as_slice).collect();
        let (phrase_f, every_f) = level(&forms_groups, &forms_slices);
        let (found, offered) = if phrase_f.is_empty() { (!every_f.is_empty(), every_f) } else { (true, phrase_f) };
        rows.push_all(offered, false, Why::Variant);
        if how.is_empty() && counts.exact == 0 && found && m >= SearchMatch::Forms {
            how = HOW_FORMS;
        }
    }
    counts.forms = rows.total;
    counts.similar = rows.total;
    (how, rows, counts)
}

fn and_idxs(postings: &[&[usize]]) -> Vec<usize> {
    let mut ordered: Vec<&[usize]> = postings.to_vec();
    ordered.sort_by_key(|p| p.len());
    let mut iter = ordered.iter();
    let mut acc: Vec<usize> = match iter.next() {
        Some(first) => first.to_vec(),
        None => return Vec::new(),
    };
    for p in iter {
        acc = intersect_asc(&acc, p);
    }
    acc
}

fn fuzzy_max(n: usize) -> usize {
    if n < 4 {
        0
    } else if n <= 6 {
        1
    } else {
        2
    }
}

fn word_eq_lower(word: &str, lower: &str) -> bool {
    word.chars().flat_map(char::to_lowercase).eq(lower.chars())
}

fn phrase_in_verse(groups: &[Vec<&str>], v: &crate::corpus::Verse) -> bool {
    let n = groups.len();
    if n == 0 || n > v.tokens.len() {
        return false;
    }
    (0..=v.tokens.len() - n).any(|start| {
        groups.iter().enumerate().all(|(k, group)| group.iter().any(|qw| word_eq_lower(&v.tokens[start + k].word, qw)))
    })
}

fn intersect_asc(xs: &[usize], ys: &[usize]) -> Vec<usize> {
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::new();
    while i < xs.len() && j < ys.len() {
        match xs[i].cmp(&ys[j]) {
            std::cmp::Ordering::Equal => {
                out.push(xs[i]);
                i += 1;
                j += 1;
            }
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    out
}

pub(crate) fn is_arabic_mark(c: char) -> bool {
    matches!(c,
        '\u{0610}'..='\u{061A}'
        | '\u{064B}'..='\u{065F}'
        | '\u{0640}'
        | '\u{0670}'
        | '\u{06D6}'..='\u{06ED}'
    )
}

pub(crate) fn is_indic_mark(c: char) -> bool {
    matches!(c,
        '\u{0900}'..='\u{0903}'
        | '\u{093A}'..='\u{094F}'
        | '\u{0951}'..='\u{0957}'
        | '\u{0962}'..='\u{0963}'
        | '\u{0A01}'..='\u{0A03}'
        | '\u{0A3C}'..='\u{0A4D}'
        | '\u{0A70}'..='\u{0A71}'
        | '\u{0A75}'
    )
}

pub(crate) fn is_combining_mark(c: char) -> bool {
    is_arabic_mark(c) || is_indic_mark(c)
}

fn is_indic_nukta(c: char) -> bool {
    matches!(c, '\u{093C}' | '\u{0A3C}')
}

fn indic_decompose(c: char) -> Option<(char, char)> {
    let base = match c {
        '\u{0929}' => '\u{0928}',
        '\u{0931}' => '\u{0930}',
        '\u{0934}' => '\u{0933}',
        '\u{0958}' => '\u{0915}',
        '\u{0959}' => '\u{0916}',
        '\u{095A}' => '\u{0917}',
        '\u{095B}' => '\u{091C}',
        '\u{095C}' => '\u{0921}',
        '\u{095D}' => '\u{0922}',
        '\u{095E}' => '\u{092B}',
        '\u{095F}' => '\u{092F}',
        '\u{0A33}' => '\u{0A32}',
        '\u{0A36}' => '\u{0A38}',
        '\u{0A59}' => '\u{0A16}',
        '\u{0A5A}' => '\u{0A17}',
        '\u{0A5B}' => '\u{0A1C}',
        '\u{0A5E}' => '\u{0A2B}',
        _ => return None,
    };
    Some((base, if c < '\u{0A00}' { '\u{093C}' } else { '\u{0A3C}' }))
}

fn nukta_is_optional(base: char) -> bool {
    matches!(
        base,
        '\u{0915}'
            | '\u{0916}'
            | '\u{0917}'
            | '\u{091C}'
            | '\u{092B}'
            | '\u{092F}'
            | '\u{0A16}'
            | '\u{0A17}'
            | '\u{0A1C}'
            | '\u{0A2B}'
    )
}

fn fold_indic(w: &str) -> String {
    let mut out = String::with_capacity(w.len());
    let mut prev: Option<char> = None;
    for c in w.chars() {
        if let Some((base, nukta)) = indic_decompose(c) {
            out.push(base);
            if !nukta_is_optional(base) {
                out.push(nukta);
            }
            prev = Some(base);
            continue;
        }
        if is_indic_nukta(c) && prev.is_some_and(nukta_is_optional) {
            continue;
        }
        out.push(c);
        prev = Some(c);
    }
    out
}

fn fold_arabic(c: char) -> char {
    match c {
        '\u{0622}' | '\u{0623}' | '\u{0625}' | '\u{0671}' => '\u{0627}',
        '\u{0649}' => '\u{064A}',
        '\u{0629}' => '\u{0647}',
        c => c,
    }
}

pub(crate) fn is_han(c: char) -> bool {
    matches!(c as u32, 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x3FFFF)
}

fn split_han(w: &str) -> Vec<String> {
    if !w.chars().any(is_han) {
        return vec![w.to_string()];
    }
    let mut out: Vec<String> = Vec::new();
    let mut run = String::new();
    for c in w.chars() {
        if is_han(c) {
            if !run.is_empty() {
                out.push(std::mem::take(&mut run));
            }
            out.push(c.to_string());
        } else {
            run.push(c);
        }
    }
    if !run.is_empty() {
        out.push(run);
    }
    out
}

pub fn fold_word(w: &str) -> String {
    let lower = w.to_lowercase();
    if lower.is_ascii() {
        return lower;
    }
    let folded: String = lower.chars().filter(|&c| !is_arabic_mark(c)).map(fold_arabic).collect();
    if folded.chars().any(|c| ('\u{0900}'..='\u{0A7F}').contains(&c)) {
        return fold_indic(&folded);
    }
    folded
}

pub fn normalize_word(w: &str) -> String {
    fold_word(w)
        .chars()
        .filter(|&c| c.is_alphanumeric() || is_indic_mark(c) || c == '\'' || c == '\u{2019}' || c == '-')
        .collect()
}

pub fn stem_word(w: &str) -> String {
    verb(&plural(&possessive(w)))
}

fn possessive(t: &str) -> String {
    for suf in ["'s", "\u{2019}s", "'", "\u{2019}"] {
        if let Some(s) = t.strip_suffix(suf) {
            return s.to_string();
        }
    }
    t.to_string()
}

fn plural(t: &str) -> String {
    if let Some(s) = t.strip_suffix("sses") {
        return format!("{s}ss");
    }
    if let Some(s) = t.strip_suffix("ies") {
        if s.chars().count() >= 2 {
            return format!("{s}y");
        }
    }
    if t.ends_with("ss") {
        return t.to_string();
    }
    if let Some(s) = t.strip_suffix('s') {
        if s.chars().count() >= 3 {
            return s.to_string();
        }
    }
    t.to_string()
}

fn verb(t: &str) -> String {
    let peeled = t.strip_suffix("ing").or_else(|| t.strip_suffix("ed")).filter(|s| keepable(s));
    match peeled {
        Some(s) => undouble(s),
        None => t.to_string(),
    }
}

fn keepable(s: &str) -> bool {
    s.chars().count() >= 3 && s.chars().any(is_vowel)
}

fn undouble(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let n = chars.len();
    if n >= 2 {
        let c = chars[n - 1];
        let d = chars[n - 2];
        if c == d && !matches!(c, 'l' | 's' | 'z') {
            return chars[..n - 1].iter().collect();
        }
    }
    s.to_string()
}

fn is_vowel(c: char) -> bool {
    matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
}

pub fn levenshtein(a: &str, b: &str) -> usize {
    let bs: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=bs.len()).collect();
    let mut cur = vec![0usize; bs.len() + 1];
    for (i, ca) in a.chars().enumerate() {
        cur[0] = i + 1;
        for (j, &cb) in bs.iter().enumerate() {
            let cost = if ca == cb { 0 } else { 1 };
            cur[j + 1] = (prev[j + 1] + 1).min(cur[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[bs.len()]
}

#[derive(Default)]
struct Lev {
    b: Vec<char>,
    prev: Vec<usize>,
    cur: Vec<usize>,
}

fn levenshtein_within(a: &[char], b: &str, max: usize, buf: &mut Lev) -> Option<usize> {
    buf.b.clear();
    for c in b.chars() {
        buf.b.push(c);
        if buf.b.len() > a.len() + max {
            return None;
        }
    }
    let n = buf.b.len();
    if n + max < a.len() {
        return None;
    }

    buf.prev.clear();
    buf.prev.extend(0..=n);
    buf.cur.clear();
    buf.cur.resize(n + 1, 0);
    for (i, &ca) in a.iter().enumerate() {
        buf.cur[0] = i + 1;
        let mut best = buf.cur[0];
        for j in 0..n {
            let cost = usize::from(ca != buf.b[j]);
            let v = (buf.prev[j + 1] + 1).min(buf.cur[j] + 1).min(buf.prev[j] + cost);
            buf.cur[j + 1] = v;
            best = best.min(v);
        }
        if best > max {
            return None;
        }
        std::mem::swap(&mut buf.prev, &mut buf.cur);
    }
    let d = buf.prev[n];
    (d <= max).then_some(d)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormQuery {
    pub strong: Option<String>,
    pub preds: Vec<(String, String)>,
}

fn form_fields(f: &str) -> Option<&'static str> {
    Some(match f {
        "pos" => "pos",
        "binyan" | "stem" => "stem",
        "aspect" | "conj" | "tense" => "conj",
        "voice" => "voice",
        "mood" => "mood",
        "case" => "case",
        "person" => "person",
        "gender" => "gender",
        "number" => "number",
        _ => return None,
    })
}

fn strongs_code(t: &str) -> Option<String> {
    let mut chars = t.chars();
    let first = chars.next()?;
    let prefix = first.to_ascii_uppercase();
    if prefix != 'H' && prefix != 'G' {
        return None;
    }
    let digits: String = chars.collect();
    if digits.is_empty() || digits.len() > 5 || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let n: u32 = digits.parse().ok()?;
    Some(format!("{prefix}{n}"))
}

pub fn parse_form_query(q: &str) -> Option<FormQuery> {
    let mut strongs: Vec<String> = Vec::new();
    let mut preds: Vec<(String, String)> = Vec::new();
    for t in q.split_whitespace() {
        if let Some(s) = strongs_code(t) {
            strongs.push(s);
        } else if let Some((f, rest)) = t.split_once(':') {
            let field = form_fields(&f.to_lowercase())?;
            let val = rest.to_lowercase();
            if val.is_empty() {
                return None;
            }
            preds.push((field.to_string(), val));
        } else {
            return None;
        }
    }
    match strongs.len() {
        0 if preds.is_empty() => None,
        0 => Some(FormQuery { strong: None, preds }),
        1 => Some(FormQuery { strong: strongs.into_iter().next(), preds }),
        _ => None,
    }
}

pub fn form_search(corpus: &Corpus, ix: &SearchIx, fq: &FormQuery) -> SearchAnswer {
    form_search_scoped(corpus, ix, fq, None)
}

fn form_search_scoped(
    corpus: &Corpus,
    ix: &SearchIx,
    fq: &FormQuery,
    scope: Option<std::ops::Range<usize>>,
) -> SearchAnswer {
    if fq.preds.is_empty() {
        if let Some(s) = &fq.strong {
            let idxs: Vec<usize> =
                ix.lemma_idxs(s).iter().copied().filter(|i| scope.as_ref().is_none_or(|r| r.contains(i))).collect();
            let hits = idxs
                .iter()
                .take(HIT_CAP)
                .filter_map(|&i| {
                    corpus.verse_at(i).map(|v| SearchHit { vref: v.vref(), note: false, why: String::new() })
                })
                .collect();
            return SearchAnswer::Hits {
                how: crate::i18n::t(crate::i18n::active(), "search.howTagged", &[("code", s)]),
                total: idxs.len(),
                hits,
                counts: MatchCounts::flat(idxs.len()),
            };
        }
    }
    SearchAnswer::Hits {
        how: crate::i18n::t(crate::i18n::active(), "search.howNeedsMorphology", &[]),
        total: 0,
        hits: Vec::new(),
        counts: MatchCounts::default(),
    }
}

pub fn parse_ref_query(corpus: &Corpus, q: &str) -> Option<(String, u16, Option<u16>)> {
    let words: Vec<&str> = q.split_whitespace().collect();
    let (last, before) = words.split_last()?;

    if let Some((c, mv)) = parse_chapter_verse(last) {
        if !before.is_empty() {
            let bid = resolve_book(&before.join(" "))?;
            return validate(corpus, bid, c, mv);
        }
    }
    let bid = resolve_book(q)?;
    Some((bid, 1, None))
}

pub fn book_query(q: &str) -> Option<String> {
    let words: Vec<&str> = q.split_whitespace().collect();
    let (last, before) = words.split_last()?;
    if !before.is_empty() && parse_chapter_verse(last).is_some() {
        return None;
    }
    resolve_book(q)
}

pub fn parse_passage_query(corpus: &Corpus, q: &str) -> Option<(crate::reference::VRef, Option<u16>)> {
    let q = q.trim();
    let (head, tail) = match q.rfind(':') {
        Some(colon) => {
            let after = &q[colon + 1..];
            match after.find(['-', '–', '—']) {
                Some(dash) => (&q[..colon + 1 + dash], Some(after[dash..].trim_start_matches(['-', '–', '—']).trim())),
                None => (q, None),
            }
        }
        None => (q, None),
    };
    let (book, chapter, verse) = parse_ref_query(corpus, head)?;
    let last = corpus.chapter_verses(&book, chapter).last().map(|v| v.vref().verse).unwrap_or(0);
    match (verse, tail) {
        (Some(v), None) => Some((crate::reference::VRef::new(book, chapter, v), None)),
        (Some(v), Some(t)) => {
            let end: u16 = t.parse().ok()?;
            if end <= v || end > last {
                return None;
            }
            Some((crate::reference::VRef::new(book, chapter, v), Some(end)))
        }
        (None, None) if last > 0 => {
            Some((crate::reference::VRef::new(book, chapter, 1), if last > 1 { Some(last) } else { None }))
        }
        _ => None,
    }
}

fn validate(corpus: &Corpus, bid: String, c: u16, mv: Option<u16>) -> Option<(String, u16, Option<u16>)> {
    let nc = corpus.chapter_count(&bid);
    if c < 1 || c > nc {
        return None;
    }
    match mv {
        None => Some((bid, c, None)),
        Some(v) => {
            let nv = corpus.chapter_verses(&bid, c).last().map(|v| v.verse).unwrap_or(0);
            if v >= 1 && v <= nv {
                Some((bid, c, Some(v)))
            } else {
                None
            }
        }
    }
}

fn parse_chapter_verse(t: &str) -> Option<(u16, Option<u16>)> {
    match t.split_once(':') {
        None => t.parse::<u16>().ok().map(|c| (c, None)),
        Some((c, v)) => {
            let c = c.parse::<u16>().ok()?;
            let v = v.parse::<u16>().ok()?;
            Some((c, Some(v)))
        }
    }
}

fn resolve_book(t: &str) -> Option<String> {
    let needle = t.trim().to_lowercase();
    if needle.is_empty() {
        return None;
    }
    if let Some(b) = canon::BOOKS.iter().find(|b| b.id.to_lowercase() == needle || b.name.to_lowercase() == needle) {
        return Some(b.id.to_string());
    }
    let prefixed: Vec<&str> =
        canon::BOOKS.iter().filter(|b| b.name.to_lowercase().starts_with(&needle)).map(|b| b.id).collect();
    if prefixed.len() == 1 {
        Some(prefixed[0].to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus;

    pub(super) const SAMPLE: &str = concat!(
        r#"{"format":"x","tokenization":"kjv1769-tok2","verses":5}"#,
        "\n",
        r#"{"b":"Gen","c":1,"t":[["","In","",[],0],["","the","",[],0],["","beginning","",["H7225"],0],["","God","",["H430"],0],["","created","",["H1254"],0]],"v":1}"#,
        "\n",
        r#"{"b":"Gen","c":1,"t":[["","And","",[],0],["","God","",["H430"],0],["","blessed","",["H1288"],0],["","them",".",[],0]],"v":2}"#,
        "\n",
        r#"{"b":"Gen","c":1,"t":[["","God","",["H430"],0],["","blessing","",["H1288"],0]],"v":3}"#,
        "\n",
        r#"{"b":"Ps","c":23,"t":[["","The","",[],4],["","LORD","",["H3068"],2],["","is","",[],0],["","my","",[],0],["","shepherd",".",["H7462"],0]],"v":1}"#,
        "\n",
        r#"{"b":"John","c":3,"t":[["","For","",[],0],["","God","",["H2316"],0],["","so","",[],0],["","loved","",[],0]],"v":16}"#,
    );

    pub(super) fn ix_of(c: &corpus::Corpus) -> SearchIx {
        SearchIx::build(c)
    }

    #[test]
    fn normalize_and_stem() {
        assert_eq!(normalize_word("God's,"), "god's");
        assert_eq!(stem_word("stars"), "star");
        assert_eq!(stem_word("blessed"), "bless");
        assert_eq!(stem_word("blessing"), "bless");
        assert_eq!(stem_word("running"), "run");
        assert_eq!(stem_word("bless"), "bless");
        assert_eq!(levenshtein("beginning", "begining"), 1);
    }

    #[test]
    fn word_verses_exposes_the_exact_postings() {
        let c = corpus::from_str(SAMPLE).unwrap();
        let ix = ix_of(&c);
        assert_eq!(ix.word_verses("god"), &[0, 1, 2, 4]);
        assert_eq!(ix.word_verses("nonesuch"), &[] as &[usize]);
    }

    #[test]
    fn arabic_folds_to_what_a_reader_can_type() {
        assert_eq!(normalize_word("ٱلْبَدْءِ"), "البدء");
        for spelling in ["إبراهيم", "أبراهيم", "آبراهيم", "ٱبراهيم"] {
            assert_eq!(normalize_word(spelling), "ابراهيم", "{spelling}");
        }
        assert_eq!(normalize_word("موسى"), "موسي");
        assert_eq!(normalize_word("كلمة"), "كلمه");
        assert_eq!(normalize_word("رحـــمة"), "رحمه");
        assert_eq!(fold_word("ٱلْبَدْءِ"), "البدء");
    }

    #[test]
    fn folding_leaves_latin_keys_exactly_as_lowercasing_did() {
        for lang in crate::i18n::Lang::ALL {
            if lang.script() != crate::i18n::Script::Latin {
                continue;
            }
            for value in crate::i18n::resolved(lang).values() {
                for word in value.split_whitespace() {
                    assert_eq!(fold_word(word), word.to_lowercase(), "{lang:?} {word:?}");
                }
            }
        }
    }

    #[test]
    fn indic_keeps_its_letters_and_forgives_only_the_optional_dot() {
        assert_eq!(normalize_word("परमेश्वर"), "परमेश्वर");
        assert_eq!(normalize_word("अर्थात्"), "अर्थात्", "a word may END in a virama");
        assert_ne!(normalize_word("अन्त"), normalize_word("अनत"), "a virama tells two words apart");

        assert_eq!(normalize_word("ਪਰਮੇਸ਼ੁਰ"), "ਪਰਮੇਸ਼ੁਰ");
        assert_ne!(fold_word("ਵਿਸ਼ਵਾਸ"), fold_word("ਵਿਸਵਾਸ"));
        assert_ne!(fold_word("बड़ा"), fold_word("बडा"));

        assert_eq!(fold_word("ज़रूर"), fold_word("जरूर"));
        assert_eq!(normalize_word("ਫ਼ਿਲਿਪੁੱਸ"), normalize_word("ਫਿਲਿਪੁੱਸ"));

        assert_eq!(fold_word("\u{0A36}ਬਦ"), fold_word("\u{0A38}\u{0A3C}ਬਦ"), "precomposed ਸ਼");
        assert_eq!(fold_word("ब\u{095C}ा"), fold_word("ब\u{0921}\u{093C}ा"), "precomposed ड़");
        assert_eq!(fold_word("\u{095B}रूर"), fold_word("जरूर"), "precomposed ज़ still folds");

        assert_eq!(normalize_word("चलते-चलते"), "चलते-चलते");
        assert_eq!(normalize_word("क\u{200D}ख"), "कख");
    }

    #[test]
    fn unkeepable_verb_stems_leave_the_word_whole() {
        for w in ["king", "ring", "thing", "bed", "red", "seed"] {
            assert_eq!(stem_word(w), w, "{w} was peeled to a stub");
        }
    }

    #[test]
    fn a_scope_narrows_the_hits_and_the_total() {
        let c = corpus::from_str(SAMPLE).unwrap();
        let ix = ix_of(&c);
        let notes = Notes::new();
        let refs = |scope: SearchScope| match run_search_scoped(&c, &notes, &ix, "God", &scope, SearchMatch::Forms) {
            Some(SearchAnswer::Hits { total, hits, .. }) => {
                let r: Vec<String> = hits.iter().map(|h| h.vref.ref_key()).collect();
                assert_eq!(total, r.len(), "total disagrees with the rows for {}", scope.token());
                r
            }
            _ => panic!("expected hits"),
        };

        assert_eq!(refs(SearchScope::All).len(), 4);
        assert_eq!(refs(SearchScope::Book("Gen".into())), ["Gen 1:1", "Gen 1:2", "Gen 1:3"]);
        assert_eq!(refs(SearchScope::Book("John".into())), ["John 3:16"]);
        assert_eq!(refs(SearchScope::Chapter("Gen".into(), 1)).len(), 3);
        assert_eq!(refs(SearchScope::NewTestament), ["John 3:16"]);
        assert_eq!(refs(SearchScope::OldTestament).len(), 3);
        assert!(refs(SearchScope::Chapter("Gen".into(), 99)).is_empty());
        assert!(refs(SearchScope::Book("Nope".into())).is_empty());
    }

    #[test]
    fn a_scope_filters_every_tier_and_the_label_follows() {
        let c = corpus::from_str(SAMPLE).unwrap();
        let ix = ix_of(&c);
        let notes = Notes::new();
        let ask = |q: &str, scope: SearchScope| match run_search_scoped(&c, &notes, &ix, q, &scope, SearchMatch::Forms)
        {
            Some(SearchAnswer::Hits { how, total, hits, .. }) => {
                (how, total, hits.iter().map(|h| h.vref.ref_key()).collect::<Vec<_>>())
            }
            _ => panic!("expected hits"),
        };

        let (how, _, refs) = ask("blessing", SearchScope::All);
        assert_eq!(how, "");
        assert_eq!(refs, ["Gen 1:3", "Gen 1:2"]);

        let (_, total, refs) = ask("blessing", SearchScope::Book("John".into()));
        assert_eq!((total, refs.len()), (0, 0));

        let (how, total, refs) = ask("H430", SearchScope::Chapter("Gen".into(), 1));
        assert_eq!(how, "Verses tagged H430");
        assert_eq!((total, refs.len()), (3, 3));
        let (_, total, _) = ask("H430", SearchScope::NewTestament);
        assert_eq!(total, 0);
    }

    #[test]
    fn a_reference_query_ignores_the_scope() {
        let c = corpus::from_str(SAMPLE).unwrap();
        let ix = ix_of(&c);
        let notes = Notes::new();
        let ans = run_search_scoped(&c, &notes, &ix, "John 3", &SearchScope::Book("Gen".into()), SearchMatch::Forms);
        match ans {
            Some(SearchAnswer::GoTo { book, chapter, verse }) => {
                assert_eq!((book.as_str(), chapter, verse), ("John", 3, None));
            }
            other => panic!("expected a goto, got {other:?}"),
        }
    }

    #[test]
    fn a_phrase_outside_the_scope_does_not_silence_the_hits_inside_it() {
        let c = corpus::from_str(concat!(
            r#"{"format":"x","tokenization":"kjv1769-tok2","verses":2}"#,
            "\n",
            r#"{"b":"Gen","c":1,"t":[["","the","",[],0],["","word","",[],0],["","of","",[],0],["","God","",[],0]],"v":1}"#,
            "\n",
            r#"{"b":"John","c":1,"t":[["","the","",[],0],["","word","",[],0],["","which","",[],0],["","came","",[],0],["","of","",[],0],["","him","",[],0]],"v":1}"#,
        ))
        .unwrap();
        let ix = ix_of(&c);
        let notes = Notes::new();
        let ask = |scope: SearchScope| match run_search_scoped(&c, &notes, &ix, "word of", &scope, SearchMatch::Forms) {
            Some(SearchAnswer::Hits { how, total, hits, .. }) => {
                (how, total, hits.iter().map(|h| h.vref.ref_key()).collect::<Vec<_>>())
            }
            other => panic!("expected hits, got {other:?}"),
        };

        let (how, _, refs) = ask(SearchScope::All);
        assert_eq!(how, "");
        assert_eq!(refs, ["Gen 1:1"]);

        let (how, total, refs) = ask(SearchScope::Book("John".into()));
        assert_eq!(how, "No exact phrase. Showing verses with every word.");
        assert_eq!((total, refs), (1, vec!["John 1:1".to_string()]));
    }

    #[test]
    fn a_span_covers_from_one_chapter_to_another_inclusive() {
        let c = corpus::from_str(SAMPLE).unwrap();
        let ix = ix_of(&c);
        let notes = Notes::new();
        let span = |fb: &str, fc: u16, tb: &str, tc: u16| SearchScope::Span {
            from_book: fb.into(),
            from_chapter: fc,
            to_book: tb.into(),
            to_chapter: tc,
        };
        let refs = |scope: SearchScope| match run_search_scoped(&c, &notes, &ix, "God", &scope, SearchMatch::Forms) {
            Some(SearchAnswer::Hits { total, hits, .. }) => {
                let r: Vec<String> = hits.iter().map(|h| h.vref.ref_key()).collect();
                assert_eq!(total, r.len(), "total disagrees with the rows for {}", scope.token());
                r
            }
            other => panic!("expected hits, got {other:?}"),
        };

        assert_eq!(refs(span("Gen", 1, "Ps", 23)).len(), 3);
        assert_eq!(refs(span("Gen", 1, "John", 3)).len(), 4);
        assert_eq!(refs(span("Ps", 23, "John", 3)), ["John 3:16"]);

        assert_eq!(refs(span("John", 3, "Gen", 1)).len(), 4);

        assert_eq!(refs(span("Gen", 1, "Gen", 999)).len(), 3);

        assert!(refs(span("Gen", 1, "Nope", 1)).is_empty());
    }

    #[test]
    fn nt_first_order_is_matthew() {
        assert_eq!(canon::book_order("Matt"), Some(NT_FIRST_ORDER));
        assert_eq!(canon::book_ids().nth(NT_FIRST_ORDER), Some("Matt"));
    }

    #[test]
    fn scope_tokens_roundtrip() {
        for s in [
            SearchScope::All,
            SearchScope::OldTestament,
            SearchScope::NewTestament,
            SearchScope::Book("1Cor".into()),
            SearchScope::Chapter("Ps".into(), 119),
            SearchScope::Span { from_book: "Matt".into(), from_chapter: 1, to_book: "John".into(), to_chapter: 21 },
        ] {
            assert_eq!(SearchScope::parse(&s.token()), Some(s));
        }
        for junk in [
            "",
            "book:",
            "chapter:Gen",
            "chapter:Gen:0",
            "chapter:Gen:x",
            "nonsense",
            "span:Gen",
            "span:Gen:1:John",
            "span:Gen:1:John:x",
            "span:Gen:0:John:3",
            "span::1:John:3",
        ] {
            assert_eq!(SearchScope::parse(junk), None, "{junk} parsed");
        }
    }

    #[test]
    fn exact_word_search() {
        let c = corpus::from_str(SAMPLE).unwrap();
        let ix = ix_of(&c);
        let notes = Notes::new();
        let ans = run_search(&c, &notes, &ix, "God").unwrap();
        match ans {
            SearchAnswer::Hits { how, hits, .. } => {
                assert_eq!(how, "");
                let refs: Vec<_> = hits.iter().map(|h| h.vref.ref_key()).collect();
                assert!(refs.contains(&"Gen 1:1".to_string()));
                assert!(refs.contains(&"John 3:16".to_string()));
            }
            _ => panic!("expected hits"),
        }
    }

    #[test]
    fn the_stem_group_gathers_every_form_from_any_of_them() {
        let c = corpus::from_str(SAMPLE).unwrap();
        let ix = ix_of(&c);

        for form in ["blessed", "blessing"] {
            let mut group: Vec<&str> = ix.stem_group(form).iter().map(String::as_str).collect();
            group.sort_unstable();
            assert_eq!(group, ["blessed", "blessing"], "from {form}");
            let verses = ix.stem_verses(form);
            assert_eq!(verses.len(), 2, "from {form}: {verses:?}");
            assert!(verses.windows(2).all(|w| w[0] < w[1]), "ascending and deduped: {verses:?}");
            for v in ix.word_verses(form) {
                assert!(verses.contains(v), "{form}: exact posting {v} lost");
            }
        }

        assert_eq!(ix.stem_group("shepherd"), ["shepherd"]);
        assert_eq!(ix.stem_verses("shepherd"), ix.word_verses("shepherd").to_vec());

        assert!(ix.stem_group("aardvark").is_empty());
        assert!(ix.stem_verses("aardvark").is_empty());
    }

    #[test]
    fn variant_tier_finds_stems() {
        let c = corpus::from_str(SAMPLE).unwrap();
        let ix = ix_of(&c);
        let notes = Notes::new();
        let ans = run_search(&c, &notes, &ix, "bless").unwrap();
        match ans {
            SearchAnswer::Hits { how, hits, .. } => {
                assert_eq!(how, "No exact match. Showing other forms of the word.");
                assert!(hits.iter().all(|h| h.why == "word form"));
                assert_eq!(hits.len(), 2);
            }
            _ => panic!("expected hits"),
        }
    }

    #[test]
    fn phrase_search() {
        let c = corpus::from_str(SAMPLE).unwrap();
        let ix = ix_of(&c);
        let notes = Notes::new();
        let ans = run_search(&c, &notes, &ix, "God created").unwrap();
        match ans {
            SearchAnswer::Hits { how, hits, .. } => {
                assert_eq!(how, "");
                assert_eq!(hits.len(), 1);
                assert_eq!(hits[0].vref.ref_key(), "Gen 1:1");
            }
            _ => panic!("expected phrase hit"),
        }
    }

    #[test]
    fn a_passage_query_reads_ranges_and_whole_chapters() {
        let c = corpus::from_str(SAMPLE).unwrap();
        let v = |b: &str, ch: u16, vs: u16| crate::reference::VRef::new(b, ch, vs);
        assert_eq!(parse_passage_query(&c, "Gen 1:2"), Some((v("Gen", 1, 2), None)));
        assert_eq!(parse_passage_query(&c, "Genesis 1:1-3"), Some((v("Gen", 1, 1), Some(3))));
        assert_eq!(parse_passage_query(&c, "Gen 1:1–3"), Some((v("Gen", 1, 1), Some(3))));
        assert_eq!(parse_passage_query(&c, "gen 1:2 - 3"), Some((v("Gen", 1, 2), Some(3))));
        assert_eq!(parse_passage_query(&c, "Gen 1"), Some((v("Gen", 1, 1), Some(3))));
        assert_eq!(parse_passage_query(&c, "John 3:16"), Some((v("John", 3, 16), None)));
        assert_eq!(parse_passage_query(&c, "Gen 1:3-2"), None);
        assert_eq!(parse_passage_query(&c, "Gen 1:2-9"), None);
        assert_eq!(parse_passage_query(&c, "Gen 1:2-"), None);
        assert_eq!(parse_passage_query(&c, "Nope 1:1"), None);
        assert_eq!(parse_passage_query(&c, ""), None);
    }

    #[test]
    fn reference_jump() {
        let c = corpus::from_str(SAMPLE).unwrap();
        let ix = ix_of(&c);
        let notes = Notes::new();
        assert_eq!(
            run_search(&c, &notes, &ix, "Gen 1:2"),
            Some(SearchAnswer::GoTo { book: "Gen".into(), chapter: 1, verse: Some(2) })
        );
        assert_eq!(
            run_search(&c, &notes, &ix, "psalms"),
            Some(SearchAnswer::GoTo { book: "Ps".into(), chapter: 1, verse: None })
        );
        assert_eq!(book_query("so"), Some("Song".into()));
        assert_eq!(book_query("song 2"), None);
        match run_search(&c, &notes, &ix, "so") {
            Some(SearchAnswer::Hits { total, .. }) => assert_eq!(total, 1),
            other => panic!("expected hits for a word that is also a book, got {other:?}"),
        }
        match run_search(&c, &notes, &ix, "Gen 1:999").unwrap() {
            SearchAnswer::Hits { .. } => {}
            _ => panic!("expected fallthrough to text search"),
        }
    }

    #[test]
    fn bare_strongs_code() {
        let c = corpus::from_str(SAMPLE).unwrap();
        let ix = ix_of(&c);
        let notes = Notes::new();
        let ans = run_search(&c, &notes, &ix, "H430").unwrap();
        match ans {
            SearchAnswer::Hits { how, total, .. } => {
                assert_eq!(how, "Verses tagged H430");
                assert_eq!(total, 3);
            }
            _ => panic!("expected strongs hits"),
        }
        assert_eq!(strongs_code("H0430"), Some("H430".to_string()));
    }

    #[test]
    fn notes_are_searched() {
        let c = corpus::from_str(SAMPLE).unwrap();
        let ix = ix_of(&c);
        let mut notes = Notes::new();
        notes.insert(VRef::new("Gen", 1, 2), vec!["Heb. expansion of firmament".into()]);
        let ans = run_search(&c, &notes, &ix, "firmament").unwrap();
        match ans {
            SearchAnswer::Hits { hits, .. } => {
                assert!(hits.iter().any(|h| h.note && h.vref.ref_key() == "Gen 1:2"));
            }
            _ => panic!("expected note hit"),
        }
    }
}

#[cfg(test)]
mod review_tests {
    use super::tests::{ix_of, SAMPLE};
    use super::*;
    use crate::corpus;

    fn tiny() -> Corpus {
        corpus::from_str(concat!(
            r#"{"format":"x","tokenization":"kjv1769-tok2","verses":3}"#,
            "\n",
            r#"{"b":"Gen","c":1,"t":[["","paste","",[],0],["","sat","",[],0]],"v":1}"#,
            "\n",
            r#"{"b":"Gen","c":1,"t":[["","caste","",[],0],["","flew","",[],0]],"v":2}"#,
            "\n",
            r#"{"b":"Gen","c":1,"t":[["","the","",[],0],["","paste","",[],0],["","sat","",[],0]],"v":3}"#,
        ))
        .unwrap()
    }

    #[test]
    fn fuzzy_tier_breaks_distance_ties_deterministically() {
        let c = tiny();
        let ix = SearchIx::build(&c);
        let order = fuzzy_idxs(&ix, "haste");
        assert_eq!(order, vec![1, 0, 2]);
    }

    #[test]
    fn phrase_and_fallback_survive_the_intersection_rework() {
        let c = tiny();
        let ix = SearchIx::build(&c);
        let notes = Notes::new();

        let Some(SearchAnswer::Hits { how, total, .. }) = run_search(&c, &notes, &ix, "paste sat") else {
            panic!("expected hits");
        };
        assert_eq!(how, "");
        assert_eq!(total, 2);

        let Some(SearchAnswer::Hits { how, total, .. }) = run_search(&c, &notes, &ix, "sat the") else {
            panic!("expected hits");
        };
        assert_eq!(how, "No exact phrase. Showing verses with every word.");
        assert_eq!(total, 1);
    }

    fn tiered() -> Corpus {
        corpus::from_str(concat!(
            r#"{"format":"x","tokenization":"kjv1769-tok2","verses":6}"#,
            "\n",
            r#"{"b":"Gen","c":1,"t":[["","alpha","",["H1"],0]],"v":1}"#,
            "\n",
            r#"{"b":"Gen","c":1,"t":[["","alpha","",[],0]],"v":2}"#,
            "\n",
            r#"{"b":"Gen","c":1,"t":[["","alphas","",[],0]],"v":3}"#,
            "\n",
            r#"{"b":"Gen","c":1,"t":[["","bravo","",["H1"],0]],"v":4}"#,
            "\n",
            r#"{"b":"Gen","c":1,"t":[["","alpna","",[],0]],"v":5}"#,
            "\n",
            r#"{"b":"Gen","c":1,"t":[["","delta","",[],0]],"v":6}"#,
        ))
        .unwrap()
    }

    #[test]
    fn every_tier_keeps_its_place_and_its_reason() {
        let c = tiered();
        let mut ix = SearchIx::build(&c);
        let mut notes = Notes::new();
        notes.insert(VRef::new("Gen", 1, 6), vec!["Heb. alpha".to_string()]);
        ix.attach_notes(&c, &notes);

        let Some(SearchAnswer::Hits { how, total, hits, counts }) =
            run_search_scoped(&c, &notes, &ix, "alpha", &SearchScope::All, SearchMatch::Similar)
        else {
            panic!("expected hits");
        };
        assert_eq!(how, "");
        assert_eq!(total, 6, "every tier's verse is counted once");
        assert_eq!(counts, MatchCounts { exact: 3, forms: 4, similar: 6 });
        let got: Vec<(String, bool, String)> = hits.iter().map(|h| (h.vref.ref_key(), h.note, h.why.clone())).collect();
        assert_eq!(
            got,
            vec![
                ("Gen 1:1".to_string(), false, String::new()),
                ("Gen 1:2".to_string(), false, String::new()),
                ("Gen 1:6".to_string(), true, String::new()),
                ("Gen 1:3".to_string(), false, "word form".to_string()),
                ("Gen 1:4".to_string(), false, "same original word (H1)".to_string()),
                ("Gen 1:5".to_string(), false, "near spelling".to_string()),
            ]
        );
    }

    #[test]
    fn a_prefix_query_still_gets_its_near_spellings() {
        let c = tiered();
        let ix = SearchIx::build(&c);
        let notes = Notes::new();
        let Some(SearchAnswer::Hits { how, hits, .. }) =
            run_search_scoped(&c, &notes, &ix, "alph", &SearchScope::All, SearchMatch::Similar)
        else {
            panic!("expected hits");
        };
        assert_eq!(how, "No exact match. Showing similar words.");
        assert!(hits.iter().all(|h| h.why == "near spelling"));
        let refs: Vec<String> = hits.iter().map(|h| h.vref.ref_key()).collect();
        assert_eq!(refs, vec!["Gen 1:1", "Gen 1:2"], "\"alph\" is one edit from the indexed \"alpha\"");

        let Some(SearchAnswer::Hits { how, total, hits, counts }) = run_search(&c, &notes, &ix, "alph") else {
            panic!("expected hits");
        };
        assert_eq!((how.as_str(), total, hits.len()), ("", 0, 0));
        assert_eq!(counts, MatchCounts { exact: 0, forms: 0, similar: 2 });
    }

    #[test]
    fn the_match_setting_gates_the_rows_and_counts_every_setting() {
        let c = tiered();
        let mut ix = SearchIx::build(&c);
        let mut notes = Notes::new();
        notes.insert(VRef::new("Gen", 1, 6), vec!["Heb. alpha".to_string()]);
        ix.attach_notes(&c, &notes);
        let ask = |m: SearchMatch| match run_search_scoped(&c, &notes, &ix, "alpha", &SearchScope::All, m) {
            Some(SearchAnswer::Hits { how, total, hits, counts }) => {
                (how, total, hits.iter().map(|h| h.vref.ref_key()).collect::<Vec<_>>(), counts)
            }
            other => panic!("expected hits, got {other:?}"),
        };
        let all = MatchCounts { exact: 3, forms: 4, similar: 6 };

        let (how, total, refs, counts) = ask(SearchMatch::Exact);
        assert_eq!((how.as_str(), total), ("", 3));
        assert_eq!(refs, ["Gen 1:1", "Gen 1:2", "Gen 1:6"]);
        assert_eq!(counts, all, "the setting changes the rows, never the counts");

        let (how, total, refs, counts) = ask(SearchMatch::Forms);
        assert_eq!((how.as_str(), total), ("", 4));
        assert_eq!(refs, ["Gen 1:1", "Gen 1:2", "Gen 1:6", "Gen 1:3"]);
        assert_eq!(counts, all);

        let (_, total, refs, counts) = ask(SearchMatch::Similar);
        assert_eq!((total, refs.len()), (6, 6));
        assert_eq!(counts, all);

        let c = corpus::from_str(SAMPLE).unwrap();
        let ix = ix_of(&c);
        let notes = Notes::new();
        let Some(SearchAnswer::Hits { how, total, counts, .. }) =
            run_search_scoped(&c, &notes, &ix, "bless", &SearchScope::All, SearchMatch::Exact)
        else {
            panic!("expected hits");
        };
        assert_eq!((how.as_str(), total), ("", 0));
        assert_eq!(counts, MatchCounts { exact: 0, forms: 2, similar: 2 });
        let Some(SearchAnswer::Hits { how, total, .. }) = run_search(&c, &notes, &ix, "bless") else {
            panic!("expected hits");
        };
        assert_eq!((how.as_str(), total), ("No exact match. Showing other forms of the word.", 2));
    }

    #[test]
    fn a_phrase_reaches_the_other_forms_of_its_words() {
        let c = corpus::from_str(SAMPLE).unwrap();
        let ix = ix_of(&c);
        let notes = Notes::new();
        let ask = |q: &str, m: SearchMatch| match run_search_scoped(&c, &notes, &ix, q, &SearchScope::All, m) {
            Some(SearchAnswer::Hits { how, total, hits, counts }) => {
                (how, total, hits.iter().map(|h| (h.vref.ref_key(), h.why.clone())).collect::<Vec<_>>(), counts)
            }
            other => panic!("expected hits, got {other:?}"),
        };

        let (how, total, rows, counts) = ask("God blessing", SearchMatch::Exact);
        assert_eq!((how.as_str(), total), ("", 1));
        assert_eq!(rows, [("Gen 1:3".to_string(), String::new())]);
        assert_eq!(counts, MatchCounts { exact: 1, forms: 2, similar: 2 });

        let (how, total, rows, _) = ask("God blessing", SearchMatch::Forms);
        assert_eq!((how.as_str(), total), ("", 2));
        assert_eq!(rows, [("Gen 1:3".to_string(), String::new()), ("Gen 1:2".to_string(), "word form".to_string())]);

        let (how, total, rows, counts) = ask("God bless", SearchMatch::Forms);
        assert_eq!((how.as_str(), total), ("No exact match. Showing other forms of the word.", 2));
        assert!(rows.iter().all(|(_, why)| why == "word form"), "{rows:?}");
        assert_eq!(counts, MatchCounts { exact: 0, forms: 2, similar: 2 });
        let (_, total, rows, _) = ask("God bless", SearchMatch::Exact);
        assert_eq!((total, rows.len()), (0, 0));
    }

    #[test]
    fn the_cap_truncates_the_rows_and_not_the_total() {
        let mut lines = vec![r#"{"format":"x","tokenization":"kjv1769-tok2","verses":265}"#.to_string()];
        for v in 1..=260 {
            lines.push(format!(r#"{{"b":"Gen","c":1,"t":[["","omega","",[],0]],"v":{v}}}"#));
        }
        for v in 261..=265 {
            lines.push(format!(r#"{{"b":"Gen","c":1,"t":[["","omegas","",[],0]],"v":{v}}}"#));
        }
        let c = corpus::from_str(&lines.join("\n")).unwrap();
        let ix = SearchIx::build(&c);
        let notes = Notes::new();

        let Some(SearchAnswer::Hits { total, hits, .. }) = run_search(&c, &notes, &ix, "omega") else {
            panic!("expected hits");
        };
        assert_eq!(total, 265, "260 exact plus 5 variants, all counted");
        assert_eq!(hits.len(), HIT_CAP);
        assert_eq!(hits[0].vref.ref_key(), "Gen 1:1");
        assert_eq!(hits[HIT_CAP - 1].vref.ref_key(), format!("Gen 1:{HIT_CAP}"));
    }

    #[test]
    fn the_budgeted_edit_distance_agrees_with_the_plain_one() {
        let mut words: Vec<String> = vec![String::new()];
        for _ in 0..4 {
            let grown: Vec<String> = words
                .iter()
                .filter(|w| w.chars().count() < 4)
                .flat_map(|w| "abc".chars().map(move |ch| format!("{w}{ch}")))
                .collect();
            words.extend(grown);
        }
        words.sort();
        words.dedup();
        assert_eq!(words.len(), 121, "the empty string plus 3 + 9 + 27 + 81");

        let mut buf = Lev::default();
        let mut checked = 0usize;
        for a in &words {
            let ac: Vec<char> = a.chars().collect();
            for b in &words {
                let plain = levenshtein(a, b);
                for max in 0..=3 {
                    let want = (plain <= max).then_some(plain);
                    assert_eq!(levenshtein_within(&ac, b, max, &mut buf), want, "{a:?} vs {b:?} within {max}");
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 121 * 121 * 4);
    }

    #[test]
    #[ignore]
    fn search_query_profile() {
        use std::time::Instant;
        let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let Ok(c) = crate::corpus::load_corpus(repo.join("data/kjv.jsonl")) else {
            println!("no data pack; skipping");
            return;
        };
        let notes = crate::notes::load_notes(repo.join("data/kjv-notes.jsonl")).unwrap_or_default();
        let t = Instant::now();
        let mut ix = SearchIx::build(&c);
        let built = t.elapsed().as_millis();
        ix.attach_notes(&c, &notes);
        println!("index: {} verses, {} words, built {built}ms", c.len(), ix.distinct_words());

        let queries: &[(&str, &str)] = &[
            ("god", "3 chars, common, no fuzzy tier at all"),
            ("thes", "4 chars, one edit from the commonest words"),
            ("begi", "4 chars, a prefix mid-typing"),
            ("shephe", "6 chars, a prefix mid-typing"),
            ("beginnig", "8 chars, a real misspelling"),
            ("lovingkindnes", "13 chars, a long misspelling"),
            ("in the beginning", "4-word phrase"),
        ];
        for (q, shape) in queries {
            let mut runs: Vec<u128> = (0..3)
                .map(|_| {
                    let t = Instant::now();
                    let a = run_search(&c, &notes, &ix, q);
                    let e = t.elapsed().as_micros();
                    std::hint::black_box(a);
                    e
                })
                .collect();
            runs.sort_unstable();
            let total = match run_search(&c, &notes, &ix, q) {
                Some(SearchAnswer::Hits { total, .. }) => total,
                _ => 0,
            };
            let qw = normalize_word(q);
            let fz = if q.split_whitespace().count() == 1 {
                let t = Instant::now();
                let nv = variant_idxs(&ix, &qw).len();
                let tv = t.elapsed().as_micros();
                let t = Instant::now();
                let nl = rendering_idxs(&ix, &qw).len();
                let tl = t.elapsed().as_micros();
                let t = Instant::now();
                let nf = fuzzy_idxs(&ix, &qw).len();
                let tf = t.elapsed().as_micros();
                format!(
                    "variant {:.1}ms/{nv} lemma {:.1}ms/{nl} fuzzy {:.1}ms/{nf}",
                    tv as f64 / 1000.0,
                    tl as f64 / 1000.0,
                    tf as f64 / 1000.0
                )
            } else {
                "one tier only (phrase)".to_string()
            };
            println!("  {q:<17} {:>7.1}ms  total {total:<7} {fz}", runs[1] as f64 / 1000.0);
            println!("  {:<17}   {shape}", "");
        }
    }

    #[test]
    fn attached_notes_match_the_fallback_path() {
        let c = tiny();
        let mut ix = SearchIx::build(&c);
        let mut notes = Notes::new();
        notes.insert(crate::VRef::new("Gen", 1, 2), vec!["Heb. Winged Mouse".to_string()]);

        let slow = note_idxs(&c, &notes, &SearchIx::build(&c), "winged");
        ix.attach_notes(&c, &notes);
        let fast = note_idxs(&c, &notes, &ix, "winged");
        assert_eq!(slow, fast);
        assert_eq!(fast, vec![1]);
    }
}
