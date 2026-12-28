use crate::reference::VRef;
use crate::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

pub const FLAG_ADDED: u32 = 1;
pub const FLAG_DIVINE: u32 = 2;
pub const FLAG_TITLE: u32 = 4;
pub const FLAG_PARA: u32 = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub pre: String,
    pub word: String,
    pub post: String,
    pub strongs: Vec<String>,
    pub flags: u32,
}

impl Token {
    pub fn has_flag(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }

    pub fn render(&self) -> String {
        format!("{}{}{}", self.pre, self.word, self.post)
    }
}

type TokenRepr = (String, String, String, Vec<String>, u32);

impl Serialize for Token {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        (&self.pre, &self.word, &self.post, &self.strongs, &self.flags).serialize(s)
    }
}

impl<'de> Deserialize<'de> for Token {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let (pre, word, post, strongs, flags) = TokenRepr::deserialize(d)?;
        Ok(Token { pre, word, post, strongs, flags })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Verse {
    #[serde(rename = "b")]
    pub book: String,
    #[serde(rename = "c")]
    pub chapter: u16,
    #[serde(rename = "v")]
    pub verse: u16,
    #[serde(rename = "t")]
    pub tokens: Vec<Token>,
}

impl Verse {
    pub fn vref(&self) -> VRef {
        VRef::new(self.book.clone(), self.chapter, self.verse)
    }

    pub fn body(&self) -> String {
        render_tokens(self.tokens.iter().filter(|t| !t.has_flag(FLAG_TITLE)))
    }

    pub fn title(&self) -> String {
        render_tokens(self.tokens.iter().filter(|t| t.has_flag(FLAG_TITLE)))
    }
}

pub fn render_tokens<'a, I: IntoIterator<Item = &'a Token>>(tokens: I) -> String {
    let mut out = String::new();
    let mut first = true;
    for t in tokens {
        let piece = t.render();
        if !first {
            let snug = out.chars().last().is_some_and(is_cjk_snug) && piece.chars().next().is_some_and(is_cjk_snug);
            if !snug {
                out.push(' ');
            }
        }
        out.push_str(&piece);
        first = false;
    }
    out
}

fn is_cjk_snug(c: char) -> bool {
    crate::search::is_han(c) || matches!(c as u32, 0x3000..=0x303F | 0xFF00..=0xFFEF) || c == '\u{2026}'
}

#[derive(Debug, Clone)]
struct ChapterSlot {
    start_ord: usize,
    span: Option<(usize, usize)>,
    cell: OnceLock<Vec<Verse>>,
}

impl ChapterSlot {
    fn verses(&self, raw: &[u8]) -> &[Verse] {
        self.cell.get_or_init(|| match self.span {
            Some((off, len)) => bincode::deserialize(&raw[off..off + len]).unwrap_or_default(),
            None => Vec::new(),
        })
    }
}

#[derive(Debug, Clone)]
pub struct Corpus {
    raw: Vec<u8>,
    slots: Vec<ChapterSlot>,
    chapters: HashMap<String, u16>,
    chapter_ix: HashMap<String, HashMap<u16, usize>>,
    total: usize,
    tok_version: String,
}

impl Corpus {
    pub fn verses_iter(&self) -> impl Iterator<Item = &Verse> {
        self.slots.iter().flat_map(|s| s.verses(&self.raw).iter())
    }

    pub fn verse_at(&self, i: usize) -> Option<&Verse> {
        let slot = match self.slots.binary_search_by(|s| s.start_ord.cmp(&i)) {
            Ok(k) => &self.slots[k],
            Err(0) => return None,
            Err(k) => &self.slots[k - 1],
        };
        slot.verses(&self.raw).get(i - slot.start_ord)
    }

    pub fn verse_for(&self, pick: u32) -> Option<VRef> {
        if self.total == 0 {
            return None;
        }
        self.verse_at(pick as usize % self.total).map(Verse::vref)
    }

    pub fn index_of(&self, r: &VRef) -> Option<usize> {
        let slot = self.slot_of(&r.book, r.chapter)?;
        let at = slot.verses(&self.raw).iter().position(|v| v.verse == r.verse)?;
        Some(slot.start_ord + at)
    }

    pub fn verse(&self, r: &VRef) -> Option<&Verse> {
        self.slot_of(&r.book, r.chapter)?.verses(&self.raw).iter().find(|v| v.verse == r.verse)
    }

    pub fn tokenization_version(&self) -> &str {
        &self.tok_version
    }

    pub fn chapter_range(&self, book: &str, chapter: u16) -> Option<std::ops::Range<usize>> {
        let slot_ix = *self.chapter_ix.get(book)?.get(&chapter)?;
        let start = self.slots.get(slot_ix)?.start_ord;
        let end = match self.slots.get(slot_ix + 1) {
            Some(next) => next.start_ord,
            None => self.total,
        };
        Some(start..end)
    }

    pub fn book_range(&self, book: &str) -> Option<std::ops::Range<usize>> {
        let chapters = self.chapter_ix.get(book)?;
        let (mut first, mut last) = (usize::MAX, 0usize);
        for &slot in chapters.values() {
            first = first.min(slot);
            last = last.max(slot);
        }
        let start = self.slots.get(first)?.start_ord;
        let end = match self.slots.get(last + 1) {
            Some(next) => next.start_ord,
            None => self.total,
        };
        Some(start..end)
    }

    pub fn chapter_count(&self, book: &str) -> u16 {
        self.chapters.get(book).copied().unwrap_or(1)
    }

    pub fn has_book(&self, book: &str) -> bool {
        self.chapters.contains_key(book)
    }

    pub fn holds_every_book(&self) -> bool {
        crate::canon::BOOKS.iter().all(|b| self.has_book(b.id))
    }

    pub fn chapter_verses(&self, book: &str, chapter: u16) -> &[Verse] {
        match self.slot_of(book, chapter) {
            Some(slot) => slot.verses(&self.raw),
            None => &[],
        }
    }

    pub fn len(&self) -> usize {
        self.total
    }

    pub fn is_empty(&self) -> bool {
        self.total == 0
    }

    fn slot_of(&self, book: &str, chapter: u16) -> Option<&ChapterSlot> {
        let k = *self.chapter_ix.get(book)?.get(&chapter)?;
        self.slots.get(k)
    }
}

pub fn load_corpus(path: impl AsRef<Path>) -> Result<Corpus, Error> {
    let path = path.as_ref();
    let stamp = source_stamp(path);

    match stamp {
        Some((len, mtime)) => {
            if let Some(c) = load_cache(cache_path(path), Some((len, mtime))) {
                return Ok(c);
            }
        }
        None => {
            if let Some(c) = load_cache(cache_path(path), None) {
                return Ok(c);
            }
        }
    }

    let raw = std::fs::read_to_string(path).map_err(|e| Error::Io { path: path.display().to_string(), source: e })?;
    let corpus = from_str(&raw)?;
    if let Some((len, mtime)) = stamp {
        let _ = write_dir_cache(&cache_path(path), &corpus, len, mtime);
    }
    Ok(corpus)
}

pub fn load_cache(path: impl AsRef<Path>, stamp: Option<(u64, i64)>) -> Option<Corpus> {
    let bytes = std::fs::read(path.as_ref()).ok()?;
    let fresh = |src_len: u64, src_mtime: i64, tok: &str| {
        crate::canon::tokenization_is_ours(tok) && stamp.is_none_or(|(len, mtime)| src_len == len && src_mtime == mtime)
    };

    if bytes.starts_with(DIR_CACHE_MAGIC) {
        let head = DIR_CACHE_MAGIC.len();
        let dir_len = u32::from_le_bytes(bytes.get(head..head + 4)?.try_into().ok()?) as usize;
        let dir: DirCache = bincode::deserialize(bytes.get(head + 4..head + 4 + dir_len)?).ok()?;
        if !fresh(dir.src_len, dir.src_mtime, &dir.tok) {
            return None;
        }
        let payload = head + 4 + dir_len;
        let mut b = CorpusBuilder::new(dir.tok);
        for (book, chapter, count, off, len) in &dir.chapters {
            let (off, len) = (payload + *off as usize, *len as usize);
            if off + len > bytes.len() {
                return None;
            }
            b.push_lazy(book, *chapter, *count as usize, off, len);
        }
        return Some(b.finish(bytes));
    }

    let c = read_cache_v1(&bytes)?;
    fresh(c.src_len, c.src_mtime, &c.tok).then(|| mk_corpus(c.tok, c.verses))
}

fn read_cache_v1(bytes: &[u8]) -> Option<CorpusCache> {
    use std::io::Read;
    if bytes.len() >= 2 && bytes[0] == 0x1f && bytes[1] == 0x8b {
        let mut gz = flate2::read::GzDecoder::new(bytes);
        let mut raw = Vec::new();
        gz.read_to_end(&mut raw).ok()?;
        return bincode::deserialize::<CorpusCache>(&raw).ok();
    }
    bincode::deserialize::<CorpusCache>(bytes).ok()
}

fn encode_dir_cache(corpus: &Corpus, src_len: u64, src_mtime: i64) -> Result<Vec<u8>, Error> {
    let mut order: Vec<(&String, u16, usize)> = corpus
        .chapter_ix
        .iter()
        .flat_map(|(book, by_chapter)| by_chapter.iter().map(move |(&chapter, &ix)| (book, chapter, ix)))
        .collect();
    order.sort_by(|&(ba, ca, _), &(bb, cb, _)| {
        let pos = |id: &String| crate::canon::BOOKS.iter().position(|b| b.id == id.as_str()).unwrap_or(usize::MAX);
        (pos(ba), ba.as_str(), ca).cmp(&(pos(bb), bb.as_str(), cb))
    });

    let mut payload: Vec<u8> = Vec::new();
    let mut chapters = Vec::with_capacity(order.len());
    for (book, chapter, ix) in order {
        let verses = corpus.slots[ix].verses(&corpus.raw);
        let blob = bincode::serialize(verses).map_err(|e| Error::Parse(e.to_string()))?;
        chapters.push((book.clone(), chapter, verses.len() as u32, payload.len() as u32, blob.len() as u32));
        payload.extend_from_slice(&blob);
    }
    let dir = bincode::serialize(&DirCache { src_len, src_mtime, tok: corpus.tok_version.clone(), chapters })
        .map_err(|e| Error::Parse(e.to_string()))?;

    let mut out = Vec::with_capacity(DIR_CACHE_MAGIC.len() + 4 + dir.len() + payload.len());
    out.extend_from_slice(DIR_CACHE_MAGIC);
    out.extend_from_slice(&(dir.len() as u32).to_le_bytes());
    out.extend_from_slice(&dir);
    out.extend_from_slice(&payload);
    Ok(out)
}

fn write_dir_cache(path: &Path, corpus: &Corpus, src_len: u64, src_mtime: i64) -> Result<(), Error> {
    crate::store::write_atomic_bytes(path, &encode_dir_cache(corpus, src_len, src_mtime)?)
}

pub fn build_cache_stamped(src: impl AsRef<Path>, out: impl AsRef<Path>, src_mtime: i64) -> Result<(), Error> {
    let src = src.as_ref();
    let raw = std::fs::read_to_string(src).map_err(|e| Error::Io { path: src.display().to_string(), source: e })?;
    let corpus = from_str(&raw)?;
    write_dir_cache(out.as_ref(), &corpus, raw.len() as u64, src_mtime)
}

#[derive(Serialize, Deserialize)]
struct CorpusCache {
    src_len: u64,
    src_mtime: i64,
    tok: String,
    verses: Vec<Verse>,
}

const DIR_CACHE_MAGIC: &[u8; 8] = b"PLBC0001";

#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
struct DirCache {
    src_len: u64,
    src_mtime: i64,
    tok: String,
    chapters: Vec<(String, u16, u32, u32, u32)>,
}

fn source_stamp(path: &Path) -> Option<(u64, i64)> {
    let md = std::fs::metadata(path).ok()?;
    let mtime = md.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
    Some((md.len(), mtime))
}

pub fn cache_path(path: &Path) -> std::path::PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(".idxcache");
    std::path::PathBuf::from(s)
}

pub fn from_str(raw: &str) -> Result<Corpus, Error> {
    let mut lines = raw.lines();
    let header = lines.next().ok_or_else(|| Error::Corpus("corpus file is empty".into()))?;

    let hdr: serde_json::Value =
        serde_json::from_str(header).map_err(|e| Error::Corpus(format!("bad corpus header: {e}")))?;
    let obj = hdr.as_object().ok_or_else(|| Error::Corpus("corpus header is not an object".into()))?;
    let declared =
        obj.get("verses").and_then(|v| v.as_u64()).ok_or_else(|| Error::Corpus("header missing verse count".into()))?
            as usize;
    let tok_version = obj
        .get("tokenization")
        .and_then(|v| v.as_str())
        .ok_or_else(|| Error::Corpus("header missing tokenization version".into()))?
        .to_string();

    let mut verses = Vec::with_capacity(declared);
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        let v: Verse = serde_json::from_str(line).map_err(|e| {
            let snippet: String = line.chars().take(60).collect();
            Error::Corpus(format!("bad verse line: {snippet:?}: {e}"))
        })?;
        verses.push(v);
    }

    check_ascending(&verses)?;
    if verses.len() != declared {
        return Err(Error::Corpus(format!("verse count mismatch: header says {declared}, file has {}", verses.len())));
    }

    Ok(mk_corpus(tok_version, verses))
}

fn check_ascending(verses: &[Verse]) -> Result<(), Error> {
    use std::collections::HashSet;
    let mut seen: HashSet<&str> = HashSet::new();
    let mut prev: Option<(&str, u16, u16)> = None;
    for v in verses {
        let cur = (v.book.as_str(), v.chapter, v.verse);
        if let Some((pb, pc, pn)) = prev {
            let out_of_order = if cur.0 == pb { (cur.1, cur.2) <= (pc, pn) } else { seen.contains(cur.0) };
            if out_of_order {
                return Err(Error::Corpus(format!("corpus not in canonical order at {}", v.vref().ref_key())));
            }
        }
        seen.insert(v.book.as_str());
        prev = Some(cur);
    }
    Ok(())
}

fn mk_corpus(tok_version: String, verses: Vec<Verse>) -> Corpus {
    let mut b = CorpusBuilder::new(tok_version);
    let mut run: Vec<Verse> = Vec::new();
    for v in verses {
        if let Some(prev) = run.first() {
            if prev.book != v.book || prev.chapter != v.chapter {
                b.push_decoded(std::mem::take(&mut run));
            }
        }
        run.push(v);
    }
    if !run.is_empty() {
        b.push_decoded(run);
    }
    b.finish(Vec::new())
}

struct CorpusBuilder {
    slots: Vec<ChapterSlot>,
    chapters: HashMap<String, u16>,
    chapter_ix: HashMap<String, HashMap<u16, usize>>,
    total: usize,
    tok_version: String,
}

impl CorpusBuilder {
    fn new(tok_version: String) -> Self {
        Self { slots: Vec::new(), chapters: HashMap::new(), chapter_ix: HashMap::new(), total: 0, tok_version }
    }

    fn register(&mut self, book: &str, chapter: u16, count: usize) -> usize {
        match self.chapters.get_mut(book) {
            Some(hi) => *hi = (*hi).max(chapter),
            None => {
                self.chapters.insert(book.to_string(), chapter);
            }
        }
        let ix = self.slots.len();
        let book_ix = match self.chapter_ix.get_mut(book) {
            Some(m) => m,
            None => self.chapter_ix.entry(book.to_string()).or_default(),
        };
        book_ix.insert(chapter, ix);
        let start_ord = self.total;
        self.total += count;
        start_ord
    }

    fn push_decoded(&mut self, verses: Vec<Verse>) {
        let Some(first) = verses.first() else { return };
        let (book, chapter) = (first.book.clone(), first.chapter);
        let start_ord = self.register(&book, chapter, verses.len());
        let cell = OnceLock::new();
        let _ = cell.set(verses);
        self.slots.push(ChapterSlot { start_ord, span: None, cell });
    }

    fn push_lazy(&mut self, book: &str, chapter: u16, count: usize, off: usize, len: usize) {
        let start_ord = self.register(book, chapter, count);
        self.slots.push(ChapterSlot { start_ord, span: Some((off, len)), cell: OnceLock::new() });
    }

    fn finish(self, raw: Vec<u8>) -> Corpus {
        Corpus {
            raw,
            slots: self.slots,
            chapters: self.chapters,
            chapter_ix: self.chapter_ix,
            total: self.total,
            tok_version: self.tok_version,
        }
    }
}

pub fn from_verses(tok_version: &str, verses: Vec<Verse>) -> Corpus {
    mk_corpus(tok_version.to_string(), verses)
}

pub fn cache_bytes(corpus: &Corpus) -> Result<Vec<u8>, Error> {
    encode_dir_cache(corpus, 0, 0)
}

pub fn from_cache_bytes(bytes: Vec<u8>) -> Option<Corpus> {
    if !bytes.starts_with(DIR_CACHE_MAGIC) {
        return None;
    }
    let head = DIR_CACHE_MAGIC.len();
    let dir_len = u32::from_le_bytes(bytes.get(head..head + 4)?.try_into().ok()?) as usize;
    let dir: DirCache = bincode::deserialize(bytes.get(head + 4..head + 4 + dir_len)?).ok()?;
    let payload = head + 4 + dir_len;
    let mut b = CorpusBuilder::new(dir.tok);
    for (book, chapter, count, off, len) in &dir.chapters {
        let (off, len) = (payload + *off as usize, *len as usize);
        if off + len > bytes.len() {
            return None;
        }
        b.push_lazy(book, *chapter, *count as usize, off, len);
    }
    Some(b.finish(bytes))
}

pub fn corpus_header(tok_version: &str, n_verses: usize) -> serde_json::Value {
    serde_json::json!({
        "format": "overlay-kjv-canonical",
        "tokenization": tok_version,
        "source": "engKJV2006eb 14.3 (CrossWire/eBible.org, public domain)",
        "verses": n_verses,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pick_names_one_verse_and_every_verse_is_as_likely() {
        let c = from_str(SAMPLE).unwrap();
        assert_eq!(c.len(), 3);
        assert_eq!(c.verse_for(0), Some(VRef::new("Gen", 1, 1)));
        assert_eq!(c.verse_for(2), Some(VRef::new("Gen", 2, 1)));
        assert_eq!(c.verse_for(3), Some(VRef::new("Gen", 1, 1)));
        assert!(c.verse_for(u32::MAX).is_some());
        let mut seen = std::collections::HashMap::new();
        for pick in 0..3000 {
            *seen.entry(c.verse_for(pick).unwrap()).or_insert(0) += 1;
        }
        assert_eq!(seen.len(), 3);
        assert!(seen.values().all(|n| *n == 1000), "{seen:?}");
    }

    #[test]
    fn corpus_cache_roundtrips_and_invalidates() {
        let dir = std::env::temp_dir().join(format!("plumbline-corpus-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("kjv.jsonl");
        std::fs::write(&src, SAMPLE).unwrap();

        let a = load_corpus(&src).unwrap();
        assert!(cache_path(&src).exists(), "cache should be written");
        assert_eq!(a.len(), 3);

        std::fs::write(&src, b"garbage, not jsonl").unwrap();
        let (lg, mg) = source_stamp(&src).unwrap();
        write_dir_cache(&cache_path(&src), &a, lg, mg).unwrap();
        let cached = load_corpus(&src).unwrap();
        assert_eq!(cached.len(), 3, "matching cache is used despite garbage source");
        assert_eq!(cached.verse(&VRef::new("Gen", 1, 1)).unwrap().body(), "In the beginning God created");
        assert_eq!(cached.chapter_verses("Gen", 1).len(), 2);
        assert_eq!(cached.chapter_count("Gen"), 2);
        assert_eq!(cached.verse_at(2).unwrap().vref(), VRef::new("Gen", 2, 1));
        assert_eq!(cached.index_of(&VRef::new("Gen", 2, 1)), Some(2));
        assert_eq!(cached.verses_iter().count(), 3);

        write_dir_cache(&cache_path(&src), &a, lg + 999, mg).unwrap();
        assert!(load_corpus(&src).is_err(), "stale-stamp cache rejected → garbage source errors");

        let _ = std::fs::remove_dir_all(&dir);
    }

    fn many_books_jsonl() -> String {
        const FEED: [&str; 8] = ["Rev", "Ps", "Gen", "Matt", "Exod", "John", "Isa", "Lev"];
        let mut verses = 0;
        let mut body = String::new();
        for book in FEED {
            for chapter in 1..=3u16 {
                for v in 1..=2u16 {
                    body.push_str(&format!(
                        r#"{{"b":"{book}","c":{chapter},"t":[["","{book}","",[],0],["","word","",["H430"],0],["","{v}","",[],0]],"v":{v}}}"#,
                    ));
                    body.push('\n');
                    verses += 1;
                }
            }
        }
        format!(
            "{}\n{body}",
            format_args!(r#"{{"format":"overlay-kjv-canonical","tokenization":"kjv1769-tok2","verses":{verses}}}"#)
        )
    }

    fn split_cache(bytes: &[u8]) -> (DirCache, &[u8]) {
        let head = DIR_CACHE_MAGIC.len();
        let dir_len = u32::from_le_bytes(bytes[head..head + 4].try_into().unwrap()) as usize;
        let dir: DirCache = bincode::deserialize(&bytes[head + 4..head + 4 + dir_len]).unwrap();
        (dir, &bytes[head + 4 + dir_len..])
    }

    #[test]
    fn cache_payload_follows_directory_order() {
        let corpus = from_str(&many_books_jsonl()).unwrap();
        let bytes = encode_dir_cache(&corpus, 0, 0).unwrap();
        let (dir, payload) = split_cache(&bytes);
        assert_eq!(dir.chapters.len(), 24, "eight books, three chapters each");

        let mut at = 0u32;
        for (book, chapter, _verses, offset, len) in &dir.chapters {
            assert_eq!(
                *offset, at,
                "{book} {chapter}: payload offset {offset} is not where directory order puts it ({at}) \
                 — the payload was written in a different order than the directory lists",
            );
            at += len;
        }
        assert_eq!(at as usize, payload.len(), "payload has gaps or trailing slack");

        let canonical: Vec<(String, u16)> = {
            let mut v: Vec<(String, u16)> = dir.chapters.iter().map(|(b, c, ..)| (b.clone(), *c)).collect();
            v.sort_by_key(|(b, c)| (crate::canon::BOOKS.iter().position(|k| k.id == b.as_str()).unwrap(), *c));
            v
        };
        let emitted: Vec<(String, u16)> = dir.chapters.iter().map(|(b, c, ..)| (b.clone(), *c)).collect();
        assert_eq!(emitted, canonical, "directory is not in canonical order");
    }

    #[test]
    fn cache_bytes_are_deterministic() {
        let src = many_books_jsonl();
        let a = encode_dir_cache(&from_str(&src).unwrap(), 0, 0).unwrap();
        let b = encode_dir_cache(&from_str(&src).unwrap(), 0, 0).unwrap();
        assert_eq!(a.len(), b.len(), "two builds of one corpus differ in length");
        assert!(
            a == b,
            "two builds of one corpus produced different bytes — the cache is not reproducible, \
             so every release re-mints every pack URL and re-downloads the whole pack",
        );

        let dir = std::env::temp_dir().join(format!("plumbline-corpus-det-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cache = dir.join("kjv.jsonl.idxcache");
        std::fs::write(&cache, &a).unwrap();
        let loaded = load_cache(&cache, None).expect("the deterministic cache still opens");
        assert_eq!(loaded.len(), 48);
        assert_eq!(loaded.verse(&VRef::new("Gen", 2, 1)).unwrap().body(), "Gen word 1");
        assert_eq!(loaded.verse(&VRef::new("Rev", 3, 2)).unwrap().body(), "Rev word 2");
        assert_eq!(loaded.verse_at(0).unwrap().vref(), VRef::new("Gen", 1, 1));
        assert_eq!(loaded.verses_iter().count(), 48);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn opening_a_cache_decodes_no_verses_until_asked() {
        let dir = std::env::temp_dir().join(format!("plumbline-corpus-lazy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("kjv.jsonl");
        std::fs::write(&src, SAMPLE).unwrap();
        let parsed = load_corpus(&src).unwrap();
        let cache = dir.join("standalone.idxcache");
        write_dir_cache(&cache, &parsed, 0, 0).unwrap();

        let c = load_cache(&cache, None).expect("cache opens without its source");
        assert_eq!(c.len(), 3, "verse count comes from the directory");
        assert_eq!(c.chapter_count("Gen"), 2);
        assert!(c.slots.iter().all(|s| s.cell.get().is_none()), "opening decoded nothing");

        c.chapter_verses("Gen", 1);
        let decoded = c.slots.iter().filter(|s| s.cell.get().is_some()).count();
        assert_eq!(decoded, 1, "reading one chapter decoded exactly one chapter");

        let mut bad = std::fs::read(&cache).unwrap();
        let at = bad
            .windows(crate::canon::TOKENIZATION_VERSION.len())
            .position(|w| w == crate::canon::TOKENIZATION_VERSION.as_bytes())
            .expect("stamp is in the directory");
        bad[at] = b'x';
        let other = dir.join("other.idxcache");
        std::fs::write(&other, &bad).unwrap();
        assert!(load_cache(&other, None).is_none(), "a foreign tokenization is refused");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn raw_and_stamped_caches_load() {
        let dir = std::env::temp_dir().join(format!("plumbline-corpus-webcache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("kjv.jsonl");
        std::fs::write(&src, SAMPLE).unwrap();

        let parsed = from_str(SAMPLE).unwrap();
        let (len, mtime) = source_stamp(&src).unwrap();
        let legacy = CorpusCache {
            src_len: len,
            src_mtime: mtime,
            tok: parsed.tok_version.clone(),
            verses: parsed.verses_iter().cloned().collect(),
        };
        let encoded = bincode::serialize(&legacy).unwrap();
        std::fs::write(cache_path(&src), &encoded).unwrap();
        assert_eq!(load_corpus(&src).unwrap().len(), 3, "legacy raw bincode cache is used");
        {
            use std::io::Write;
            let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            gz.write_all(&encoded).unwrap();
            std::fs::write(cache_path(&src), gz.finish().unwrap()).unwrap();
        }
        assert_eq!(load_corpus(&src).unwrap().len(), 3, "legacy gzipped cache is used");

        build_cache_stamped(&src, cache_path(&src), mtime).unwrap();
        assert_eq!(load_corpus(&src).unwrap().len(), 3, "stamped cache validates");
        build_cache_stamped(&src, cache_path(&src), 0).unwrap();
        let c = load_corpus(&src).unwrap();
        assert_eq!(c.len(), 3);

        let _ = std::fs::remove_dir_all(&dir);
    }

    const SAMPLE: &str = concat!(
        r#"{"format":"overlay-kjv-canonical","tokenization":"kjv1769-tok2","verses":3}"#,
        "\n",
        r#"{"b":"Gen","c":1,"t":[["","In","",[],0],["","the","",[],0],["","beginning","",["H7225"],0],["","God","",["H430"],0],["","created","",["H1254"],0]],"v":1}"#,
        "\n",
        r#"{"b":"Gen","c":1,"t":[["","And","",[],0],["","God","",["H430"],0],["","said",",",["H559"],0]],"v":2}"#,
        "\n",
        r#"{"b":"Gen","c":2,"t":[["","Thus","",[],8],["","the","",[],0],["","heavens","",["H8064"],0]],"v":1}"#,
    );

    #[test]
    fn token_json_is_positional_array() {
        let tok = Token { pre: "".into(), word: "God".into(), post: "".into(), strongs: vec!["H430".into()], flags: 0 };
        let json = serde_json::to_string(&tok).unwrap();
        assert_eq!(json, r#"["","God","",["H430"],0]"#);
        let back: Token = serde_json::from_str(&json).unwrap();
        assert_eq!(back, tok);
    }

    #[test]
    fn loads_and_indexes() {
        let c = from_str(SAMPLE).unwrap();
        assert_eq!(c.len(), 3);
        assert_eq!(c.tokenization_version(), "kjv1769-tok2");
        assert_eq!(c.chapter_count("Gen"), 2);
        assert_eq!(c.chapter_verses("Gen", 1).len(), 2);
        assert_eq!(c.chapter_verses("Gen", 2).len(), 1);
        assert_eq!(c.chapter_verses("Gen", 9).len(), 0);

        let v = c.verse(&VRef::new("Gen", 1, 1)).unwrap();
        assert_eq!(v.body(), "In the beginning God created");
        assert_eq!(v.tokens[2].strongs, vec!["H7225".to_string()]);
    }

    #[test]
    fn paragraph_flag_reads() {
        let c = from_str(SAMPLE).unwrap();
        let v = c.verse(&VRef::new("Gen", 2, 1)).unwrap();
        assert!(v.tokens[0].has_flag(FLAG_PARA));
        assert!(!v.tokens[1].has_flag(FLAG_PARA));
    }

    #[test]
    fn shipped_corpus_has_no_tag_split_words() {
        let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let Ok(c) = load_corpus(repo.join("data/kjv.jsonl")) else {
            println!("no data pack; skipping");
            return;
        };
        let eph = c.verse(&VRef::new("Eph", 6, 12)).unwrap();
        let words: Vec<&str> = eph.tokens.iter().map(|t| t.word.as_str()).collect();
        assert_eq!(words[13], "against", "{words:?}");
        assert_eq!(eph.tokens[13].strongs, vec!["G4314".to_string()]);
        let severed: Vec<String> = c
            .verses_iter()
            .flat_map(|v| v.tokens.iter().map(move |t| (v.vref(), t)))
            .filter(|(_, t)| t.word.len() == 1 && t.word.chars().all(|ch| ch.is_ascii_lowercase()) && t.word != "a")
            .map(|(r, t)| format!("{r:?} {:?}", t.word))
            .collect();
        assert!(severed.is_empty(), "severed suffixes: {severed:?}");
    }

    #[test]
    fn rejects_out_of_order() {
        let bad = concat!(
            r#"{"format":"x","tokenization":"kjv1769-tok2","verses":2}"#,
            "\n",
            r#"{"b":"Gen","c":1,"t":[],"v":2}"#,
            "\n",
            r#"{"b":"Gen","c":1,"t":[],"v":1}"#,
        );
        assert!(from_str(bad).is_err());
    }

    #[test]
    fn rejects_count_mismatch() {
        let bad = concat!(
            r#"{"format":"x","tokenization":"kjv1769-tok2","verses":5}"#,
            "\n",
            r#"{"b":"Gen","c":1,"t":[],"v":1}"#,
        );
        assert!(from_str(bad).is_err());
    }
}
