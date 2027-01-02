pub mod conf;
pub mod markup;
pub mod store;
pub mod zip;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::canon;
use crate::corpus::{self, Token, Verse, FLAG_TITLE};

pub const OWN_TOKENIZATION: &str = "own-tok1";
pub const OWN_FORMAT: &str = "plumbline-own-bible-v1";
pub const OWN_CODE: &str = "own";
pub const OWN_CORPUS_FILE: &str = "own.jsonl";
pub const OWN_META_FILE: &str = "own.json";
const FIRST_NEW_TESTAMENT_BOOK: usize = 39;
const RTL_LANGS: [&str; 12] = ["ar", "arc", "dv", "fa", "he", "hbo", "ps", "sd", "syr", "ug", "ur", "yi"];

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ImportError {
    #[error("the file is not a zip archive")]
    NotZip,
    #[error("the archive holds no SWORD module")]
    NoModule,
    #[error("the module is locked")]
    Locked,
    #[error("the module is not a Bible text")]
    NotBible,
    #[error("the module is compressed with {0}")]
    Compression(String),
    #[error("the module is numbered by {0}")]
    Versification(String),
    #[error("the module holds {0}, which is outside the sixty-six books")]
    OutsideCanon(String),
    #[error("the module holds no New Testament")]
    OldTestamentOnly,
    #[error("the module holds no text")]
    Empty,
    #[error("the module is damaged at {0}")]
    Damaged(String),
    #[error("the numbering tables could not be read")]
    Tables,
    #[error("the module is missing verses")]
    MissingVerses,
}

impl ImportError {
    pub fn code(&self) -> &'static str {
        match self {
            ImportError::NotZip => "notZip",
            ImportError::NoModule => "noModule",
            ImportError::Locked => "locked",
            ImportError::NotBible => "notBible",
            ImportError::Compression(_) => "compression",
            ImportError::Versification(_) => "versification",
            ImportError::OutsideCanon(_) => "outsideCanon",
            ImportError::OldTestamentOnly => "oldTestamentOnly",
            ImportError::Empty => "empty",
            ImportError::Damaged(_) => "damaged",
            ImportError::Tables => "tables",
            ImportError::MissingVerses => "missingVerses",
        }
    }

    pub fn detail(&self) -> &str {
        match self {
            ImportError::Compression(d)
            | ImportError::Versification(d)
            | ImportError::OutsideCanon(d)
            | ImportError::Damaged(d) => d,
            _ => "",
        }
    }
}

type BookCounts = Vec<(String, Vec<u16>)>;

#[derive(Debug, Clone, Deserialize)]
pub struct CanonSystem {
    pub ot: BookCounts,
    pub nt: BookCounts,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Canons {
    pub systems: BTreeMap<String, CanonSystem>,
}

pub type MapRow = [u16; 6];

#[derive(Debug, Clone, Deserialize)]
pub struct Maps {
    pub kjv: BookCounts,
    pub systems: BTreeMap<String, BTreeMap<String, Vec<MapRow>>>,
}

impl Canons {
    pub fn parse(json: &str) -> Result<Canons, ImportError> {
        serde_json::from_str(json).map_err(|_| ImportError::Tables)
    }

    pub fn system(&self, name: &str) -> Option<(&str, &CanonSystem)> {
        self.systems.iter().find(|(k, _)| k.eq_ignore_ascii_case(name.trim())).map(|(k, v)| (k.as_str(), v))
    }
}

impl Maps {
    pub fn parse(json: &str) -> Result<Maps, ImportError> {
        serde_json::from_str(json).map_err(|_| ImportError::Tables)
    }

    fn kjv_chapters(&self, book: &str) -> &[u16] {
        self.kjv.iter().find(|(b, _)| b == book).map_or(&[], |(_, c)| c.as_slice())
    }

    pub fn place(&self, system: &str, book: &str, chapter: u16, verse: u16) -> Option<(u16, u16)> {
        let rows = self.systems.get(system).and_then(|s| s.get(book));
        let row = rows.and_then(|r| r.iter().find(|r| r[0] == chapter && r[1] <= verse && verse <= r[2]));
        if let Some(r) = row {
            return (r[3] != 0).then(|| (r[3], r[4] + (verse - r[1]) * r[5]));
        }
        let last = *self.kjv_chapters(book).get(chapter.checked_sub(1)? as usize)?;
        Some((chapter, verse.min(last)))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OwnBible {
    pub format: String,
    pub name: String,
    pub short: String,
    pub module: String,
    pub version: String,
    pub lang: String,
    pub rtl: bool,
    pub unspaced: bool,
    pub versification: String,
    pub license: String,
    pub copyright: String,
    pub books: Vec<String>,
    pub verses: u32,
    pub outside: u32,
    pub strongs: bool,
    pub printed: Vec<(String, u16, u16, u16, u16)>,
    pub joined: Vec<(String, u16, u16)>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl OwnBible {
    pub fn parse(json: &str) -> Option<OwnBible> {
        serde_json::from_str::<OwnBible>(json).ok().filter(|m| m.format == OWN_FORMAT)
    }

    pub fn has_book(&self, book: &str) -> bool {
        self.books.iter().any(|b| b == book)
    }

    pub fn has_old_testament(&self) -> bool {
        self.books.iter().any(|b| canon::book_order(b).is_some_and(|i| i < FIRST_NEW_TESTAMENT_BOOK))
    }

    pub fn printed_at(&self, book: &str, chapter: u16, verse: u16) -> Option<(u16, u16)> {
        self.printed.iter().find(|p| p.0 == book && p.1 == chapter && p.2 == verse).map(|p| (p.3, p.4))
    }

    pub fn is_joined(&self, book: &str, chapter: u16, verse: u16) -> bool {
        self.joined.iter().any(|j| j.0 == book && j.1 == chapter && j.2 == verse)
    }

    pub fn note(&self, lang: crate::i18n::Lang, vref: &crate::VRef, has_text: bool) -> Option<String> {
        use crate::i18n::t;
        if !self.has_book(&vref.book) {
            return Some(t(lang, "own.noBook", &[("book", &crate::i18n::book_name(lang, &vref.book))]));
        }
        if let Some((c, v)) = self.printed_at(&vref.book, vref.chapter, vref.verse) {
            let printed = t(lang, "ref.chapterVerse", &[("chapter", &c.to_string()), ("verse", &v.to_string())]);
            return Some(t(lang, "ref.printedAs", &[("tradition", &self.short), ("ref", &printed)]));
        }
        if has_text {
            return None;
        }
        let key = if self.is_joined(&vref.book, vref.chapter, vref.verse) { "own.joined" } else { "own.absent" };
        Some(t(lang, key, &[]))
    }
}

pub struct Imported {
    pub cache: Vec<u8>,
    pub meta: OwnBible,
}

fn decode(raw: &[u8], utf8: bool) -> String {
    if utf8 {
        String::from_utf8_lossy(raw).into_owned()
    } else {
        raw.iter().map(|&b| b as char).collect()
    }
}

type Address = (usize, u16, u16);

#[derive(Default)]
struct Placed {
    body: BTreeMap<Address, Vec<Token>>,
    titles: BTreeMap<(usize, u16), Vec<Token>>,
    first: BTreeMap<Address, (u16, u16)>,
    image: BTreeSet<Address>,
    outside: u32,
    verses: u32,
    strongs: bool,
}

pub fn import(archive: &[u8], canons: &Canons, maps: &Maps) -> Result<Imported, ImportError> {
    let zip = zip::Archive::open(archive)?;
    let conf_entry = zip
        .find(|n| n.to_ascii_lowercase().ends_with(".conf") && n.to_ascii_lowercase().contains("mods.d/"))
        .or_else(|| zip.find(|n| n.to_ascii_lowercase().ends_with(".conf")))
        .ok_or(ImportError::NoModule)?;
    let conf = conf::Conf::parse(&zip.read_entry(conf_entry)?);
    if conf.has("CipherKey") {
        return Err(ImportError::Locked);
    }
    let driver = store::driver_of(&conf)?;
    let packing = match driver.shape {
        store::Shape::Blocks => store::packing_of(&conf)?,
        store::Shape::Flat => store::Packing::Zlib,
    };
    let stated = conf.get("Versification").map(str::trim).filter(|v| !v.is_empty()).unwrap_or("KJV");
    let (system_name, system) = canons.system(stated).ok_or_else(|| ImportError::Versification(stated.to_string()))?;
    if !maps.systems.contains_key(system_name) {
        return Err(ImportError::Versification(stated.to_string()));
    }
    let utf8 = conf.token("Encoding") == "utf-8";
    let mut reader = markup::VerseReader::new(markup::markup_of(&conf), false);
    let mut placed = Placed::default();
    let mut found_any = false;

    for (side, books, greek) in [("ot", &system.ot, false), ("nt", &system.nt, true)] {
        let Some(mut testament) = store::Testament::open(&zip, side, driver, packing)? else { continue };
        found_any = true;
        reader.set_greek(greek);
        let mut slot = 2usize;
        for (book, chapters) in books {
            let order = canon::book_order(book);
            slot += 1;
            for (ci, &count) in chapters.iter().enumerate() {
                slot += 1;
                let chapter = ci as u16 + 1;
                for verse in 1..=count {
                    let at = slot;
                    slot += 1;
                    let target =
                        order.and_then(|bi| maps.place(system_name, book, chapter, verse).map(|(c, v)| (bi, c, v)));
                    if let Some(t) = target {
                        placed.image.insert(t);
                    }
                    let raw = testament.verse(at)?;
                    if raw.is_empty() {
                        continue;
                    }
                    let tokens = reader.read(&decode(&raw, utf8));
                    if tokens.is_empty() {
                        continue;
                    }
                    if order.is_none() {
                        return Err(ImportError::OutsideCanon(book.clone()));
                    }
                    let Some((bi, kc, kv)) = target else {
                        placed.outside += 1;
                        continue;
                    };
                    placed.verses += 1;
                    placed.strongs |= tokens.iter().any(|t| !t.strongs.is_empty());
                    if kv == 0 {
                        let slot = placed.titles.entry((bi, kc)).or_default();
                        slot.extend(tokens.into_iter().map(|mut t| {
                            t.flags |= FLAG_TITLE;
                            t
                        }));
                        continue;
                    }
                    placed.first.entry((bi, kc, kv)).or_insert((chapter, verse));
                    placed.body.entry((bi, kc, kv)).or_default().extend(tokens);
                }
            }
        }
    }
    if !found_any {
        return Err(ImportError::NoModule);
    }
    finish(&conf, system_name, maps, placed)
}

const REQUIRED: [(&str, u16, u16); 16] = [
    ("Matt", 17, 21),
    ("Matt", 18, 11),
    ("Matt", 23, 14),
    ("Mark", 7, 16),
    ("Mark", 9, 44),
    ("Mark", 9, 46),
    ("Mark", 11, 26),
    ("Mark", 15, 28),
    ("Luke", 17, 36),
    ("Luke", 23, 17),
    ("John", 5, 4),
    ("Acts", 8, 37),
    ("Acts", 15, 34),
    ("Acts", 24, 7),
    ("Acts", 28, 29),
    ("Rom", 16, 24),
];

fn finish(conf: &conf::Conf, system: &str, maps: &Maps, mut placed: Placed) -> Result<Imported, ImportError> {
    let mut present: BTreeSet<usize> = placed.body.keys().map(|k| k.0).collect();
    present.extend(placed.titles.keys().map(|k| k.0));
    if present.is_empty() {
        return Err(ImportError::Empty);
    }
    if !present.iter().any(|&bi| bi >= FIRST_NEW_TESTAMENT_BOOK) {
        return Err(ImportError::OldTestamentOnly);
    }
    let dropped = REQUIRED.iter().any(|&(book, chapter, verse)| {
        canon::book_order(book).is_some_and(|bi| {
            !placed.body.contains_key(&(bi, chapter, verse))
                && placed.body.range((bi, chapter, 0)..=(bi, chapter, u16::MAX)).next().is_some()
        })
    });
    if dropped {
        return Err(ImportError::MissingVerses);
    }
    let mut verses: Vec<Verse> = Vec::new();
    let mut printed = Vec::new();
    let mut joined = Vec::new();
    for &bi in &present {
        let book = canon::BOOKS[bi].id;
        for (ci, &count) in maps.kjv_chapters(book).iter().enumerate() {
            let chapter = ci as u16 + 1;
            for verse in 1..=count {
                let key = (bi, chapter, verse);
                let mut tokens =
                    if verse == 1 { placed.titles.remove(&(bi, chapter)).unwrap_or_default() } else { Vec::new() };
                tokens.extend(placed.body.remove(&key).unwrap_or_default());
                match placed.first.get(&key) {
                    Some(&(sc, sv)) if (sc, sv) != (chapter, verse) => {
                        printed.push((book.to_string(), chapter, verse, sc, sv))
                    }
                    None if tokens.is_empty() && !placed.image.contains(&key) => {
                        joined.push((book.to_string(), chapter, verse))
                    }
                    _ => {}
                }
                verses.push(Verse { book: book.to_string(), chapter, verse, tokens });
            }
        }
    }
    let words = verses.iter().flat_map(|v| v.tokens.iter()).count();
    let solo = verses
        .iter()
        .flat_map(|v| v.tokens.iter())
        .filter(|t| t.word.chars().next().is_some_and(markup::is_unspaced))
        .count();
    let cache = corpus::cache_bytes(&corpus::from_verses(OWN_TOKENIZATION, verses)).map_err(|_| ImportError::Tables)?;
    let lang = conf.get("Lang").unwrap_or("").trim().to_string();
    let base = lang.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
    let pick = |k: &str| conf.get(k).unwrap_or("").trim().to_string();
    let meta = OwnBible {
        format: OWN_FORMAT.to_string(),
        name: conf.title(),
        short: conf.short(),
        module: conf.name.clone(),
        version: pick("Version"),
        rtl: conf.token("Direction") == "rtol" || RTL_LANGS.contains(&base.as_str()),
        unspaced: solo * 2 > words,
        lang,
        versification: system.to_string(),
        license: pick("DistributionLicense"),
        copyright: if pick("ShortCopyright").is_empty() { pick("Copyright") } else { pick("ShortCopyright") },
        books: present.iter().map(|&bi| canon::BOOKS[bi].id.to_string()).collect(),
        verses: placed.verses,
        outside: placed.outside,
        strongs: placed.strongs,
        printed,
        joined,
        extra: serde_json::Map::new(),
    };
    Ok(Imported { cache, meta })
}

#[cfg(test)]
mod tests;
