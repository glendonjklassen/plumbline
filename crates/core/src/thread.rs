use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::reference::VRef;
use crate::Error;

pub type Span = (u16, u16);

const FORMAT: &str = "overlay-thread-v1";

pub const STOCK_THREADS: [&str; 4] = ["Romans Road", "How to Be Saved", "Wie man gerettet wird", "ਮੁਕਤੀ ਕਿਵੇਂ ਮਿਲਦੀ ਹੈ"];

pub const GOSPEL_DEFAULT: &str = STOCK_THREADS[1];

pub fn gospel_default<'a>(threads: &'a [Thread], lang: &str) -> Option<&'a Thread> {
    let flagged = |l: &str| threads.iter().find(|t| t.gospel_default && t.lang.as_deref() == Some(l));
    flagged(lang).or_else(|| flagged("en")).or_else(|| threads.iter().find(|t| t.name == GOSPEL_DEFAULT))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadEntry {
    pub vref: VRef,
    pub span: Span,
    pub text: Vec<String>,
    pub note: Option<String>,
    pub added: String,
    pub end: Option<u16>,
}

#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
struct EntryRepr {
    #[serde(rename = "ref")]
    ref_key: String,
    span: Span,
    text: Vec<String>,
    #[serde(default)]
    note: Option<String>,
    added: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    end: Option<u16>,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

impl EntryRepr {
    fn key(&self) -> (String, String) {
        (self.ref_key.clone(), self.added.clone())
    }
}

impl Serialize for ThreadEntry {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.to_repr(Map::new()).serialize(s)
    }
}

impl ThreadEntry {
    fn to_repr(&self, extra: Map<String, Value>) -> EntryRepr {
        EntryRepr {
            ref_key: self.vref.ref_key(),
            span: self.span,
            text: self.text.clone(),
            note: self.note.clone(),
            added: self.added.clone(),
            end: self.end,
            extra,
        }
    }
}

impl<'de> Deserialize<'de> for ThreadEntry {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let r = EntryRepr::deserialize(d)?;
        let vref =
            VRef::parse_ref_key(&r.ref_key).ok_or_else(|| D::Error::custom(format!("bad entry ref: {}", r.ref_key)))?;
        Ok(ThreadEntry { vref, span: r.span, text: r.text, note: r.note, added: r.added, end: r.end })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum OutlineBlock {
    Heading {
        text: String,
    },
    Point {
        text: String,
    },
    Passage {
        #[serde(rename = "ref")]
        ref_key: String,
        added: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Thread {
    pub name: String,
    pub tok_version: String,
    pub notes: String,
    pub opening: String,
    pub closing: String,
    pub entries: Vec<ThreadEntry>,
    pub created: String,
    pub id: Option<String>,
    pub updated: Option<String>,
    pub lang: Option<String>,
    pub gospel_default: bool,
    pub outline: Vec<OutlineBlock>,
    pub extra: Map<String, Value>,
}

#[derive(Deserialize)]
struct ThreadRepr {
    format: String,
    name: String,
    tokenization: String,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    opening: String,
    #[serde(default)]
    closing: String,
    #[serde(default)]
    entries: Vec<ThreadEntry>,
    created: String,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    updated: Option<String>,
    #[serde(default)]
    lang: Option<String>,
    #[serde(default, rename = "gospelDefault")]
    gospel_default: bool,
    #[serde(default)]
    outline: Vec<OutlineBlock>,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
struct ThreadOut<'a> {
    format: &'a str,
    name: &'a str,
    tokenization: &'a str,
    notes: &'a str,
    #[serde(default, skip_serializing_if = "str::is_empty")]
    opening: &'a str,
    entries: Vec<EntryRepr>,
    #[serde(default, skip_serializing_if = "str::is_empty")]
    closing: &'a str,
    created: &'a str,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: &'a Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    updated: &'a Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lang: &'a Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not", rename = "gospelDefault")]
    gospel_default: bool,
    #[serde(skip_serializing_if = "<[OutlineBlock]>::is_empty")]
    outline: &'a [OutlineBlock],
    #[serde(flatten)]
    extra: &'a Map<String, Value>,
}

impl Serialize for Thread {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.to_out(&HashMap::new()).serialize(s)
    }
}

impl Thread {
    fn to_out<'a>(&'a self, entry_extras: &EntryExtras) -> ThreadOut<'a> {
        ThreadOut {
            format: FORMAT,
            name: &self.name,
            tokenization: &self.tok_version,
            notes: &self.notes,
            opening: &self.opening,
            closing: &self.closing,
            entries: self
                .entries
                .iter()
                .map(|e| {
                    let repr = e.to_repr(Map::new());
                    let extra = entry_extras.get(&repr.key()).cloned().unwrap_or_default();
                    EntryRepr { extra, ..repr }
                })
                .collect(),
            created: &self.created,
            id: &self.id,
            updated: &self.updated,
            lang: &self.lang,
            gospel_default: self.gospel_default,
            outline: &self.outline,
            extra: &self.extra,
        }
    }
}

impl<'de> Deserialize<'de> for Thread {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let r = ThreadRepr::deserialize(d)?;
        if r.format != FORMAT {
            return Err(D::Error::custom(format!("unknown thread format: {}", r.format)));
        }
        Ok(Thread {
            name: r.name,
            tok_version: r.tokenization,
            notes: r.notes,
            opening: r.opening,
            closing: r.closing,
            entries: r.entries,
            created: r.created,
            id: r.id,
            updated: r.updated,
            lang: r.lang,
            gospel_default: r.gospel_default,
            outline: r.outline,
            extra: r.extra,
        })
    }
}

type EntryExtras = HashMap<(String, String), Map<String, Value>>;

fn entry_extras(path: &Path) -> EntryExtras {
    let Ok(bytes) = std::fs::read(path) else { return EntryExtras::new() };
    #[derive(Deserialize)]
    struct EntriesOnly {
        #[serde(default)]
        entries: Vec<EntryRepr>,
    }
    let Ok(file) = serde_json::from_slice::<EntriesOnly>(&bytes) else { return EntryExtras::new() };
    let mut seen: HashMap<(String, String), u32> = HashMap::new();
    for e in &file.entries {
        *seen.entry(e.key()).or_insert(0) += 1;
    }
    file.entries
        .into_iter()
        .filter(|e| !e.extra.is_empty() && seen.get(&e.key()) == Some(&1))
        .map(|e| (e.key(), e.extra))
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoadedThread {
    pub file: PathBuf,
    pub thread: Thread,
}

pub fn load_threads(home: impl AsRef<Path>) -> (Vec<LoadedThread>, Vec<String>) {
    let dir = home.as_ref().join("threads");
    let mut files: Vec<PathBuf> = match std::fs::read_dir(&dir) {
        Ok(entries) => {
            entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect()
        }
        Err(_) => Vec::new(),
    };
    files.sort();

    let mut loaded = Vec::new();
    let mut errors = Vec::new();
    for path in files {
        match std::fs::read(&path) {
            Err(e) => errors.push(format!("{}: {e}", path.display())),
            Ok(bytes) => match serde_json::from_slice::<Thread>(&bytes) {
                Ok(mut thread) => {
                    normalize_outline(&mut thread);
                    loaded.push(LoadedThread { file: path, thread })
                }
                Err(e) => errors.push(format!("{}: {e}", path.display())),
            },
        }
    }
    loaded.sort_by_key(|a| a.thread.name.to_lowercase());
    let loaded =
        crate::store::resolve_duplicate_ids(loaded, |lt| lt.thread.id.as_deref(), |lt| lt.thread.updated.as_deref());
    (loaded, errors)
}

pub fn to_json(thread: &Thread) -> Result<String, Error> {
    to_json_keeping(thread, &EntryExtras::new())
}

fn to_json_keeping(thread: &Thread, entry_extras: &EntryExtras) -> Result<String, Error> {
    serde_json::to_string_pretty(&thread.to_out(entry_extras))
        .map(|s| s + "\n")
        .map_err(|e| Error::Parse(e.to_string()))
}

pub fn thread_file(home: impl AsRef<Path>, name: &str) -> PathBuf {
    home.as_ref().join("threads").join(format!("{}.json", crate::store::slug(name, "thread")))
}

pub fn write_thread(path: impl AsRef<Path>, thread: &Thread, now: &str) -> Result<(), Error> {
    let mut stamped = thread.clone();
    normalize_outline(&mut stamped);
    stamped.updated = Some(now.to_string());
    if stamped.id.is_none() {
        stamped.id = Some(crate::store::new_id());
    }
    let json = to_json_keeping(&stamped, &entry_extras(path.as_ref()))?;
    crate::store::write_atomic(path, &json)
}

pub fn remove_thread(loaded: &[LoadedThread], name: &str) -> Result<bool, Error> {
    let wanted = name.trim().to_lowercase();
    let Some(lt) = loaded.iter().find(|lt| lt.thread.name.to_lowercase() == wanted) else {
        return Ok(false);
    };
    match std::fs::remove_file(&lt.file) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(Error::Io { path: lt.file.display().to_string(), source: e }),
    }
}

pub fn add_to_thread(
    home: impl AsRef<Path>,
    loaded: &[LoadedThread],
    name: &str,
    tok_version: &str,
    entry: ThreadEntry,
) -> Result<PathBuf, Error> {
    let wanted = name.trim().to_lowercase();
    if let Some(lt) = loaded.iter().find(|lt| lt.thread.name.to_lowercase() == wanted) {
        let now = entry.added.clone();
        let mut thread = lt.thread.clone();
        thread.entries.push(entry);
        write_thread(&lt.file, &thread, &now)?;
        Ok(lt.file.clone())
    } else {
        let path = thread_file(&home, name);
        if path.exists() {
            return Err(Error::Corpus(format!(
                "{} exists but could not be read — refusing to overwrite",
                path.display()
            )));
        }
        let created = entry.added.clone();
        let thread = Thread {
            name: name.trim().to_string(),
            tok_version: tok_version.to_string(),
            notes: String::new(),
            opening: String::new(),
            closing: String::new(),
            entries: vec![entry],
            created: created.clone(),
            id: None,
            updated: None,
            lang: None,
            gospel_default: false,
            outline: Vec::new(),
            extra: crate::i18n::stamped_extra(),
        };
        write_thread(&path, &thread, &created)?;
        Ok(path)
    }
}

pub fn create_thread(
    home: impl AsRef<Path>,
    loaded: &[LoadedThread],
    name: &str,
    tok_version: &str,
    outline: Vec<OutlineBlock>,
    created: &str,
) -> Result<PathBuf, Error> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Corpus("a thread needs a name".to_string()));
    }
    let wanted = name.to_lowercase();
    if loaded.iter().any(|lt| lt.thread.name.to_lowercase() == wanted) {
        return Err(Error::Corpus(format!("a thread named {name} already exists")));
    }
    let path = thread_file(&home, name);
    if path.exists() {
        return Err(Error::Corpus(format!("{} exists but could not be read — refusing to overwrite", path.display())));
    }
    let thread = Thread {
        name: name.to_string(),
        tok_version: tok_version.to_string(),
        notes: String::new(),
        opening: String::new(),
        closing: String::new(),
        entries: Vec::new(),
        created: created.to_string(),
        id: None,
        updated: None,
        lang: None,
        gospel_default: false,
        outline,
        extra: crate::i18n::stamped_extra(),
    };
    write_thread(&path, &thread, created)?;
    Ok(path)
}

pub fn set_thread_outline(
    loaded: &[LoadedThread],
    name: &str,
    outline: Vec<OutlineBlock>,
    now: &str,
) -> Result<PathBuf, Error> {
    edit_thread(loaded, name, now, |t| t.outline = outline)
}

pub fn normalize_outline(thread: &mut Thread) {
    if thread.outline.is_empty() {
        return;
    }
    let mut claimed = vec![false; thread.entries.len()];
    let mut order: Vec<usize> = Vec::with_capacity(thread.entries.len());
    let entries = &thread.entries;
    thread.outline.retain(|b| match b {
        OutlineBlock::Passage { ref_key, added } => {
            let found = entries
                .iter()
                .enumerate()
                .position(|(i, e)| !claimed[i] && e.added == *added && e.vref.ref_key() == *ref_key);
            match found {
                Some(i) => {
                    claimed[i] = true;
                    order.push(i);
                    true
                }
                None => false,
            }
        }
        _ => true,
    });
    for (i, e) in thread.entries.iter().enumerate() {
        if !claimed[i] {
            order.push(i);
            thread.outline.push(OutlineBlock::Passage { ref_key: e.vref.ref_key(), added: e.added.clone() });
        }
    }
    let mut slots: Vec<Option<ThreadEntry>> = std::mem::take(&mut thread.entries).into_iter().map(Some).collect();
    thread.entries = order.into_iter().filter_map(|i| slots[i].take()).collect();
}

fn find_thread<'a>(loaded: &'a [LoadedThread], name: &str) -> Result<&'a LoadedThread, Error> {
    let wanted = name.trim().to_lowercase();
    loaded
        .iter()
        .find(|lt| lt.thread.name.to_lowercase() == wanted)
        .ok_or_else(|| Error::Corpus(format!("no thread named {name}")))
}

fn edit_thread(
    loaded: &[LoadedThread],
    name: &str,
    now: &str,
    edit: impl FnOnce(&mut Thread),
) -> Result<PathBuf, Error> {
    let lt = find_thread(loaded, name)?;
    let mut thread = lt.thread.clone();
    edit(&mut thread);
    write_thread(&lt.file, &thread, now)?;
    Ok(lt.file.clone())
}

pub fn set_thread_notes(loaded: &[LoadedThread], name: &str, notes: &str, now: &str) -> Result<PathBuf, Error> {
    edit_thread(loaded, name, now, |t| t.notes = notes.to_string())
}

pub fn set_thread_opening(loaded: &[LoadedThread], name: &str, opening: &str, now: &str) -> Result<PathBuf, Error> {
    edit_thread(loaded, name, now, |t| t.opening = blank_to_empty(opening))
}

pub fn set_thread_closing(loaded: &[LoadedThread], name: &str, closing: &str, now: &str) -> Result<PathBuf, Error> {
    edit_thread(loaded, name, now, |t| t.closing = blank_to_empty(closing))
}

fn blank_to_empty(s: &str) -> String {
    if s.trim().is_empty() {
        String::new()
    } else {
        s.to_string()
    }
}

pub fn set_entry_note(
    loaded: &[LoadedThread],
    name: &str,
    index: usize,
    note: Option<String>,
    now: &str,
) -> Result<PathBuf, Error> {
    let lt = find_thread(loaded, name)?;
    let mut thread = lt.thread.clone();
    let entry =
        thread.entries.get_mut(index).ok_or_else(|| Error::Corpus(format!("thread {name} has no entry {index}")))?;
    entry.note = note.filter(|n| !n.trim().is_empty());
    write_thread(&lt.file, &thread, now)?;
    Ok(lt.file.clone())
}

pub fn remove_from_thread(loaded: &[LoadedThread], name: &str, index: usize, now: &str) -> Result<PathBuf, Error> {
    let lt = find_thread(loaded, name)?;
    let mut thread = lt.thread.clone();
    if index >= thread.entries.len() {
        return Err(Error::Corpus(format!("thread {name} has no entry {index}")));
    }
    thread.entries.remove(index);
    write_thread(&lt.file, &thread, now)?;
    Ok(lt.file.clone())
}

pub fn move_in_thread(
    loaded: &[LoadedThread],
    name: &str,
    from: usize,
    to: usize,
    now: &str,
) -> Result<PathBuf, Error> {
    let lt = find_thread(loaded, name)?;
    let mut thread = lt.thread.clone();
    let n = thread.entries.len();
    if from >= n {
        return Err(Error::Corpus(format!("thread {name} has no entry {from}")));
    }
    let to = to.min(n.saturating_sub(1));
    if to == from {
        return Ok(lt.file.clone());
    }
    if !thread.outline.is_empty() {
        let block_of = |t: &Thread, i: usize| {
            let e = &t.entries[i];
            t.outline.iter().position(|b| {
                matches!(b, OutlineBlock::Passage { ref_key, added } if *ref_key == e.vref.ref_key() && *added == e.added)
            })
        };
        if let (Some(bf), Some(bt)) = (block_of(&thread, from), block_of(&thread, to)) {
            let block = thread.outline.remove(bf);
            thread.outline.insert(bt, block);
        }
    }
    let entry = thread.entries.remove(from);
    thread.entries.insert(to, entry);
    write_thread(&lt.file, &thread, now)?;
    Ok(lt.file.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_threads_are_the_shipped_set() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../stock/threads");
        if !dir.is_dir() {
            eprintln!("no stock/threads beside the crate — skipping");
            return;
        }
        let mut shipped: Vec<String> = std::fs::read_dir(&dir)
            .expect("stock/threads")
            .filter_map(|e| {
                let path = e.ok()?.path();
                (path.extension()? == "json").then_some(path)
            })
            .map(|p| {
                let raw = std::fs::read_to_string(&p).expect("stock thread");
                let v: Value = serde_json::from_str(&raw).expect("stock thread is JSON");
                v["name"].as_str().expect("a stock thread has a name").to_string()
            })
            .collect();
        shipped.sort();
        let mut declared: Vec<String> = STOCK_THREADS.iter().map(|s| s.to_string()).collect();
        declared.sort();
        assert_eq!(shipped, declared, "stock/threads/ and thread::STOCK_THREADS disagree");
    }

    #[test]
    fn stock_gospel_defaults_load() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../stock/threads");
        if !dir.is_dir() {
            eprintln!("no stock/threads beside the crate — skipping");
            return;
        }
        let threads: Vec<Thread> = std::fs::read_dir(&dir)
            .expect("stock/threads")
            .filter_map(|e| {
                let path = e.ok()?.path();
                (path.extension()? == "json").then_some(path)
            })
            .map(|p| serde_json::from_str(&std::fs::read_to_string(&p).expect("stock thread")).expect("loads"))
            .collect();
        let mut flagged: Vec<(String, String)> = threads
            .iter()
            .filter(|t| t.gospel_default)
            .map(|t| (t.lang.clone().expect("a flagged thread names its language"), t.name.clone()))
            .collect();
        flagged.sort();
        assert_eq!(
            flagged,
            vec![
                ("de".to_string(), "Wie man gerettet wird".to_string()),
                ("en".to_string(), "How to Be Saved".to_string()),
                ("pa".to_string(), "ਮੁਕਤੀ ਕਿਵੇਂ ਮਿਲਦੀ ਹੈ".to_string()),
            ]
        );
        for lang in crate::i18n::Lang::ALL {
            let shipped = flagged.iter().any(|(code, _)| code == lang.code());
            assert_eq!(lang.spec().gospel, shipped, "{}: `gospel` in the language table", lang.code());
        }
        assert_eq!(gospel_default(&threads, "de").unwrap().name, "Wie man gerettet wird");
        assert_eq!(gospel_default(&threads, "pa").unwrap().name, "ਮੁਕਤੀ ਕਿਵੇਂ ਮਿਲਦੀ ਹੈ");
        assert_eq!(gospel_default(&threads, "fr").unwrap().name, GOSPEL_DEFAULT, "untranslated falls back to English");
        let romans = threads.iter().find(|t| t.name == "Romans Road").unwrap();
        assert!(!romans.gospel_default && romans.lang.is_none(), "the study road carries no flags");
        let out = serde_json::to_string(romans).unwrap();
        assert!(!out.contains("gospelDefault") && !out.contains("\"lang\""), "{out}");
    }

    const SAMPLE: &str = r#"{
      "format":"overlay-thread-v1","name":"Romans Road",
      "tokenization":"kjv1769-tok2","notes":"the gospel in Romans","created":"2026-07-03T00:00:00Z",
      "entries":[
        {"ref":"Rom 3:23","span":[0,11],"text":["For","all","have","sinned"],"note":null,"added":"2026-07-03T00:00:00Z"},
        {"ref":"Rom 6:23","span":[0,19],"text":["For","the","wages"],"note":"contrast","added":"2026-07-03T00:00:00Z"}
      ]}"#;

    #[test]
    fn entries_can_be_reordered_and_removed() {
        let dir = std::env::temp_dir().join(format!("pl-thread-edit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("threads")).unwrap();
        let file = dir.join("threads").join("romans-road.json");
        std::fs::write(&file, SAMPLE).unwrap();
        let reload = || -> Vec<LoadedThread> { load_threads(&dir).0 };
        let refs =
            |lts: &[LoadedThread]| -> Vec<String> { lts[0].thread.entries.iter().map(|e| e.vref.ref_key()).collect() };

        let loaded = reload();
        assert_eq!(refs(&loaded), ["Rom 3:23", "Rom 6:23"]);

        move_in_thread(&loaded, "Romans Road", 0, 1, "2026-08-18T00:00:00Z").unwrap();
        let loaded = reload();
        assert_eq!(refs(&loaded), ["Rom 6:23", "Rom 3:23"]);
        move_in_thread(&loaded, "Romans Road", 1, 0, "2026-08-18T00:00:00Z").unwrap();
        let loaded = reload();
        assert_eq!(refs(&loaded), ["Rom 3:23", "Rom 6:23"]);

        let before = std::fs::read_to_string(&file).unwrap();
        move_in_thread(&loaded, "Romans Road", 1, 9, "2026-08-18T00:00:00Z").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before, "a no-op move rewrote the file");

        remove_from_thread(&reload(), "Romans Road", 0, "2026-08-18T00:00:00Z").unwrap();
        let loaded = reload();
        assert_eq!(refs(&loaded), ["Rom 6:23"]);
        assert_eq!(loaded[0].thread.entries[0].note.as_deref(), Some("contrast"));

        remove_from_thread(&loaded, "Romans Road", 0, "2026-08-18T00:00:00Z").unwrap();
        let loaded = reload();
        assert_eq!(loaded.len(), 1, "the thread itself was deleted with its last entry");
        assert!(loaded[0].thread.entries.is_empty());
        assert_eq!(loaded[0].thread.notes, "the gospel in Romans");

        assert!(remove_from_thread(&loaded, "Romans Road", 0, "2026-08-18T00:00:00Z").is_err());
        assert!(move_in_thread(&loaded, "Romans Road", 0, 0, "2026-08-18T00:00:00Z").is_err());
        assert!(move_in_thread(&loaded, "Nope", 0, 0, "2026-08-18T00:00:00Z").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_outline_orders_the_entries_and_reconciles_on_every_write() {
        let home = std::env::temp_dir().join(format!("plumbline-outline-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let entry = |v: VRef, added: &str| ThreadEntry {
            vref: v,
            span: (0, 1),
            text: vec!["a".into(), "b".into()],
            note: None,
            added: added.into(),
            end: None,
        };
        let heading = |t: &str| OutlineBlock::Heading { text: t.into() };
        let point = |t: &str| OutlineBlock::Point { text: t.into() };
        let passage = |r: &str, a: &str| OutlineBlock::Passage { ref_key: r.into(), added: a.into() };

        let (loaded, _) = load_threads(&home);
        create_thread(
            &home,
            &loaded,
            "Grace",
            "kjv1769-tok2",
            vec![heading("Me"), heading("Bible")],
            "2026-01-01T00:00:00Z",
        )
        .unwrap();
        let (loaded, _) = load_threads(&home);
        assert!(create_thread(&home, &loaded, "grace", "kjv1769-tok2", vec![], "2026-01-02T00:00:00Z").is_err());
        assert_eq!(loaded[0].thread.outline.len(), 2);
        assert!(loaded[0].thread.entries.is_empty());

        add_to_thread(&home, &loaded, "Grace", "kjv1769-tok2", entry(VRef::new("Eph", 2, 8), "2026-01-03T00:00:00Z"))
            .unwrap();
        let (loaded, _) = load_threads(&home);
        add_to_thread(&home, &loaded, "Grace", "kjv1769-tok2", entry(VRef::new("Rom", 3, 23), "2026-01-04T00:00:00Z"))
            .unwrap();
        let (loaded, _) = load_threads(&home);
        let t = &loaded[0].thread;
        assert_eq!(t.outline[2], passage("Eph 2:8", "2026-01-03T00:00:00Z"));
        assert_eq!(t.outline[3], passage("Rom 3:23", "2026-01-04T00:00:00Z"));

        let shaped = vec![
            heading("Me"),
            point("why this matters"),
            heading("Bible"),
            passage("Rom 3:23", "2026-01-04T00:00:00Z"),
            passage("Gen 1:1", "2026-01-01T00:00:00Z"),
            passage("Eph 2:8", "2026-01-03T00:00:00Z"),
        ];
        set_thread_outline(&loaded, "Grace", shaped, "2026-01-05T00:00:00Z").unwrap();
        let (loaded, _) = load_threads(&home);
        let t = &loaded[0].thread;
        assert_eq!(t.entries[0].vref, VRef::new("Rom", 3, 23), "entries follow the outline");
        assert_eq!(t.entries[1].vref, VRef::new("Eph", 2, 8));
        assert_eq!(t.outline.len(), 5, "the block naming no entry is gone");
        assert_eq!(t.outline[1], point("why this matters"));
        let bytes = std::fs::read_to_string(&loaded[0].file).unwrap();
        assert!(bytes.contains("\"outline\""));
        assert!(bytes.contains("\"kind\": \"passage\""));

        move_in_thread(&loaded, "Grace", 1, 0, "2026-01-06T00:00:00Z").unwrap();
        let (loaded, _) = load_threads(&home);
        let t = &loaded[0].thread;
        assert_eq!(t.entries[0].vref, VRef::new("Eph", 2, 8));
        assert_eq!(t.outline[3], passage("Eph 2:8", "2026-01-03T00:00:00Z"));
        assert_eq!(t.outline[4], passage("Rom 3:23", "2026-01-04T00:00:00Z"));

        remove_from_thread(&loaded, "Grace", 0, "2026-01-07T00:00:00Z").unwrap();
        let (loaded, _) = load_threads(&home);
        let t = &loaded[0].thread;
        assert_eq!(t.outline.len(), 4);
        assert_eq!(t.outline[3], passage("Rom 3:23", "2026-01-04T00:00:00Z"));

        set_thread_outline(&loaded, "Grace", vec![], "2026-01-08T00:00:00Z").unwrap();
        let bytes = std::fs::read_to_string(&loaded[0].file).unwrap();
        assert!(!bytes.contains("outline"), "{bytes}");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_load_reconciles_entries_an_older_build_reordered() {
        let file = r#"{"format":"overlay-thread-v1","name":"x","tokenization":"kjv1769-tok2","created":"c",
            "entries":[{"ref":"Rom 3:23","span":[0,1],"text":[],"added":"a1"},
                       {"ref":"Eph 2:8","span":[0,1],"text":[],"added":"a2"},
                       {"ref":"John 3:16","span":[0,1],"text":[],"added":"a3"}],
            "outline":[{"kind":"heading","text":"Bible"},{"kind":"passage","ref":"Eph 2:8","added":"a2"},
                       {"kind":"point","text":"so"},{"kind":"passage","ref":"Rom 3:23","added":"a1"}]}"#;
        let home = std::env::temp_dir().join(format!("plumbline-outline-old-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("threads")).unwrap();
        std::fs::write(home.join("threads/x.json"), file).unwrap();
        let (loaded, errs) = load_threads(&home);
        assert!(errs.is_empty(), "{errs:?}");
        let t = &loaded[0].thread;
        let order: Vec<String> = t.entries.iter().map(|e| e.vref.ref_key()).collect();
        assert_eq!(order, ["Eph 2:8", "Rom 3:23", "John 3:16"]);
        assert_eq!(t.outline.len(), 5, "the unreferenced passage is appended");
        assert!(matches!(&t.outline[4], OutlineBlock::Passage { ref_key, .. } if ref_key == "John 3:16"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn parses_a_thread() {
        let t: Thread = serde_json::from_str(SAMPLE).unwrap();
        assert_eq!(t.name, "Romans Road");
        assert_eq!(t.notes, "the gospel in Romans");
        assert_eq!(t.entries.len(), 2);
        assert_eq!(t.entries[0].vref, VRef::new("Rom", 3, 23));
        assert_eq!(t.entries[0].span, (0, 11));
        assert_eq!(t.entries[1].note.as_deref(), Some("contrast"));
    }

    #[test]
    fn rejects_wrong_format_and_bad_ref() {
        assert!(
            serde_json::from_str::<Thread>(r#"{"format":"nope","name":"x","tokenization":"t","created":"c"}"#).is_err()
        );
        let bad = r#"{"format":"overlay-thread-v1","name":"x","tokenization":"t","created":"c",
            "entries":[{"ref":"garbage","span":[0,1],"text":[],"added":"a"}]}"#;
        assert!(serde_json::from_str::<Thread>(bad).is_err());
    }

    #[test]
    fn roundtrips_through_json() {
        let t: Thread = serde_json::from_str(SAMPLE).unwrap();
        let s = to_json(&t).unwrap();
        let back: Thread = serde_json::from_str(&s).unwrap();
        assert_eq!(t, back);
    }

    #[test]
    fn missing_dir_is_empty() {
        let (threads, errs) = load_threads("/no/such/home");
        assert!(threads.is_empty());
        assert!(errs.is_empty());
    }

    #[test]
    fn add_creates_then_appends_and_reloads() {
        let home = std::env::temp_dir().join(format!("plumbline-thread-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let entry = |v, note: Option<&str>| ThreadEntry {
            vref: v,
            span: (0, 1),
            text: vec!["a".into(), "b".into()],
            note: note.map(String::from),
            added: "2026-01-01T00:00:00Z".into(),
            end: None,
        };

        let (loaded, _) = load_threads(&home);
        let path =
            add_to_thread(&home, &loaded, "Romans Road", "kjv1769-tok2", entry(VRef::new("Rom", 3, 23), None)).unwrap();
        assert!(path.exists());

        let (loaded, _) = load_threads(&home);
        assert_eq!(loaded.len(), 1);
        add_to_thread(&home, &loaded, "romans road", "kjv1769-tok2", entry(VRef::new("Rom", 6, 23), Some("n")))
            .unwrap();

        let (loaded, errs) = load_threads(&home);
        assert!(errs.is_empty());
        assert_eq!(loaded.len(), 1);
        let t = &loaded[0].thread;
        assert_eq!(t.name, "Romans Road");
        assert_eq!(t.entries.len(), 2);
        assert_eq!(t.entries[1].vref, VRef::new("Rom", 6, 23));

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn bookends_persist_clear_and_stay_out_of_a_file_without_them() {
        let home = std::env::temp_dir().join(format!("plumbline-thread-bookends-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let entry = ThreadEntry {
            vref: VRef::new("Rom", 3, 23),
            span: (0, 1),
            text: vec!["For".into()],
            note: None,
            added: "2026-01-01T00:00:00Z".into(),
            end: None,
        };
        let (loaded, _) = load_threads(&home);
        let path = add_to_thread(&home, &loaded, "Plan", "kjv1769-tok2", entry).unwrap();

        let bare = std::fs::read_to_string(&path).unwrap();
        assert!(!bare.contains("opening"), "a thread with no opening must not write the key:\n{bare}");
        assert!(!bare.contains("closing"), "a thread with no closing must not write the key:\n{bare}");

        let (loaded, _) = load_threads(&home);
        set_thread_opening(&loaded, "plan", "Read this first.", "2026-07-30T00:00:00Z").unwrap();
        let (loaded, _) = load_threads(&home);
        set_thread_closing(&loaded, "Plan", "And then this.", "2026-07-30T00:00:00Z").unwrap();
        let (loaded, _) = load_threads(&home);
        let t = &loaded[0].thread;
        assert_eq!(t.opening, "Read this first.");
        assert_eq!(t.closing, "And then this.");
        assert_eq!(t.notes, "");
        assert_eq!(t.entries.len(), 1);

        set_thread_opening(&loaded, "Plan", "   \n  ", "2026-07-31T00:00:00Z").unwrap();
        let (loaded, _) = load_threads(&home);
        assert_eq!(loaded[0].thread.opening, "");
        let cleared = std::fs::read_to_string(&path).unwrap();
        assert!(!cleared.contains("\"opening\""), "a cleared opening must not linger:\n{cleared}");
        assert!(cleared.contains("\"closing\""), "clearing one bookend must not touch the other");

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn edits_thread_and_entry_notes() {
        let home = std::env::temp_dir().join(format!("plumbline-thread-notes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let entry = ThreadEntry {
            vref: VRef::new("Rom", 3, 23),
            span: (0, 1),
            text: vec!["For".into()],
            note: None,
            added: "2026-01-01T00:00:00Z".into(),
            end: None,
        };
        let (loaded, _) = load_threads(&home);
        add_to_thread(&home, &loaded, "Romans Road", "kjv1769-tok2", entry).unwrap();

        let (loaded, _) = load_threads(&home);
        set_thread_notes(&loaded, "romans road", "the gospel", "2026-07-30T00:00:00Z").unwrap();
        let (loaded, _) = load_threads(&home);
        set_entry_note(&loaded, "Romans Road", 0, Some("all have sinned".into()), "2026-07-30T00:00:00Z").unwrap();

        let (loaded, _) = load_threads(&home);
        assert_eq!(loaded[0].thread.notes, "the gospel");
        assert_eq!(loaded[0].thread.entries[0].note.as_deref(), Some("all have sinned"));

        set_entry_note(&loaded, "Romans Road", 0, Some("  ".into()), "2026-07-30T00:00:00Z").unwrap();
        let (loaded, _) = load_threads(&home);
        assert_eq!(loaded[0].thread.entries[0].note, None);
        assert!(set_entry_note(&loaded, "Nope", 0, None, "2026-07-30T00:00:00Z").is_err());
        assert!(set_entry_note(&loaded, "Romans Road", 9, None, "2026-07-30T00:00:00Z").is_err());

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_thread_keeps_the_keys_of_a_later_build() {
        let home = std::env::temp_dir().join(format!("plumbline-thread-forward-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let path = thread_file(&home, "Romans Road");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            r#"{
              "format":"overlay-thread-v1","name":"Romans Road","tokenization":"kjv1769-tok2",
              "notes":"the gospel in Romans","created":"2026-07-03T00:00:00Z",
              "entries":[
                {"ref":"Rom 3:23","span":[0,11],"text":["For","all","have","sinned"],
                 "added":"2026-07-03T00:00:00Z",
                 "colour":"amber","voice":{"clip":"rom3.ogg"},"seenAt":["2026-07-04"]}
              ],
              "id":"4b81aa","shared":{"with":"study group"},"aliases":["The Road"]
            }"#,
        )
        .unwrap();

        let (loaded, errs) = load_threads(&home);
        assert!(errs.is_empty(), "{errs:?}");
        add_to_thread(
            &home,
            &loaded,
            "Romans Road",
            "kjv1769-tok2",
            ThreadEntry {
                vref: VRef::new("Rom", 6, 23),
                span: (0, 19),
                text: vec!["For".into(), "the".into(), "wages".into()],
                note: None,
                added: "2026-09-01T00:00:00Z".into(),
                end: None,
            },
        )
        .unwrap();

        let back: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(back["entries"].as_array().unwrap().len(), 2, "the append itself must land");
        assert_eq!(back["id"], "4b81aa", "an unknown scalar was stripped");
        assert_eq!(back["shared"], serde_json::json!({"with":"study group"}), "an unknown object was stripped");
        assert_eq!(back["aliases"], serde_json::json!(["The Road"]), "an unknown array was stripped");
        assert_eq!(back["entries"][0]["colour"], "amber", "an entry's unknown scalar was stripped");
        assert_eq!(
            back["entries"][0]["voice"],
            serde_json::json!({"clip":"rom3.ogg"}),
            "an entry's unknown object was stripped"
        );
        assert_eq!(
            back["entries"][0]["seenAt"],
            serde_json::json!(["2026-07-04"]),
            "an entry's unknown array was stripped"
        );
        assert_eq!(back["entries"][1]["ref"], "Rom 6:23");
        assert!(back["entries"][1].get("colour").is_none());

        let (loaded, _) = load_threads(&home);
        set_entry_note(&loaded, "Romans Road", 0, Some("all have sinned".into()), "2026-07-30T00:00:00Z").unwrap();
        let back: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(back["entries"][0]["note"], "all have sinned");
        assert_eq!(back["entries"][0]["colour"], "amber", "editing the note cost the entry its keys");
        assert_eq!(back["id"], "4b81aa");

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn an_entry_key_that_is_not_unique_carries_nothing() {
        let home = std::env::temp_dir().join(format!("plumbline-thread-twins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let path = thread_file(&home, "Twins");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            r#"{
              "format":"overlay-thread-v1","name":"Twins","tokenization":"kjv1769-tok2",
              "notes":"","created":"2026-07-03T00:00:00Z",
              "entries":[
                {"ref":"Rom 3:23","span":[0,1],"text":["For"],"added":"2026-07-03T00:00:00Z","colour":"amber"},
                {"ref":"Rom 3:23","span":[0,1],"text":["For"],"added":"2026-07-03T00:00:00Z"}
              ]}"#,
        )
        .unwrap();

        let (loaded, _) = load_threads(&home);
        set_thread_notes(&loaded, "Twins", "rewritten", "2026-07-30T00:00:00Z").unwrap();
        let back: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        for e in back["entries"].as_array().unwrap() {
            assert!(e.get("colour").is_none(), "a key was copied onto an entry it may not belong to: {e}");
        }

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_thread_with_no_unknown_keys_is_written_exactly_as_before() {
        let t: Thread = serde_json::from_str(SAMPLE).unwrap();
        assert_eq!(
            to_json(&t).unwrap(),
            r#"{
  "format": "overlay-thread-v1",
  "name": "Romans Road",
  "tokenization": "kjv1769-tok2",
  "notes": "the gospel in Romans",
  "entries": [
    {
      "ref": "Rom 3:23",
      "span": [
        0,
        11
      ],
      "text": [
        "For",
        "all",
        "have",
        "sinned"
      ],
      "note": null,
      "added": "2026-07-03T00:00:00Z"
    },
    {
      "ref": "Rom 6:23",
      "span": [
        0,
        19
      ],
      "text": [
        "For",
        "the",
        "wages"
      ],
      "note": "contrast",
      "added": "2026-07-03T00:00:00Z"
    }
  ],
  "created": "2026-07-03T00:00:00Z"
}
"#
        );
    }

    #[test]
    fn every_thread_mutator_stamps_updated_and_keeps_one_id() {
        let home = std::env::temp_dir().join(format!("plumbline-thread-ids-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let entry = |v: VRef, added: &str| ThreadEntry {
            vref: v,
            span: (0, 1),
            text: vec!["For".into()],
            note: None,
            added: added.into(),
            end: None,
        };
        let read = |path: &Path| -> Value { serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap() };

        let (loaded, _) = load_threads(&home);
        let path = add_to_thread(
            &home,
            &loaded,
            "Romans Road",
            "kjv1769-tok2",
            entry(VRef::new("Rom", 3, 23), "2026-08-01T00:00:00Z"),
        )
        .unwrap();
        let created = read(&path);
        let id = created["id"].as_str().expect("a new thread was written without an id").to_string();
        assert_eq!(id.len(), 32, "an id is 32 hex chars: {id}");
        assert_eq!(created["updated"], "2026-08-01T00:00:00Z");

        let (loaded, _) = load_threads(&home);
        add_to_thread(
            &home,
            &loaded,
            "romans road",
            "kjv1769-tok2",
            entry(VRef::new("Rom", 6, 23), "2026-08-02T00:00:00Z"),
        )
        .unwrap();
        assert_eq!(read(&path)["updated"], "2026-08-02T00:00:00Z");

        let (loaded, _) = load_threads(&home);
        set_thread_notes(&loaded, "Romans Road", "the gospel in Romans", "2026-08-03T00:00:00Z").unwrap();
        assert_eq!(read(&path)["updated"], "2026-08-03T00:00:00Z");

        let (loaded, _) = load_threads(&home);
        set_entry_note(&loaded, "Romans Road", 0, Some("all have sinned".into()), "2026-08-04T00:00:00Z").unwrap();
        let last = read(&path);
        assert_eq!(last["updated"], "2026-08-04T00:00:00Z");
        assert_eq!(last["id"].as_str(), Some(id.as_str()), "the identity moved under the reader");

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn duplicate_thread_ids_keep_the_newer_and_load_deletes_nothing() {
        let home = std::env::temp_dir().join(format!("plumbline-thread-dup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let dir = home.join("threads");
        std::fs::create_dir_all(&dir).unwrap();
        let one = |name: &str, id: &str, updated: &str| {
            format!(
                r#"{{"format":"overlay-thread-v1","name":"{name}","tokenization":"kjv1769-tok2",
                    "notes":"","entries":[],"created":"2026-07-01T00:00:00Z","id":"{id}",
                    "updated":"{updated}"}}"#
            )
        };
        const A: &str = "11111111111111112222222222222222";
        const B: &str = "33333333333333334444444444444444";
        let files = [
            ("alpha.json", one("Alpha", A, "2026-08-01T00:00:00Z")),
            ("omega.json", one("Omega", A, "2026-08-02T00:00:00Z")),
            ("beta.json", one("Beta", B, "2026-08-02T00:00:00Z")),
            ("psi.json", one("Psi", B, "2026-08-01T00:00:00Z")),
        ];
        for (f, body) in &files {
            std::fs::write(dir.join(f), body).unwrap();
        }

        let (loaded, errs) = load_threads(&home);
        assert!(errs.is_empty(), "{errs:?}");
        let names: Vec<&str> = loaded.iter().map(|lt| lt.thread.name.as_str()).collect();
        assert_eq!(names, ["Beta", "Omega"]);
        for (f, _) in &files {
            assert!(dir.join(f).exists(), "load deleted {f}");
        }

        let _ = std::fs::remove_dir_all(&home);
    }
}
