use std::ffi::{c_char, CStr, CString};
use std::path::{Path, PathBuf};
use std::ptr;

use plumbline_core::corpus::{self, Token, Verse};
use plumbline_core::{canon, i18n, sword};
use plumbline_ffi::memory_abi::plumbline_engine_memory_add;
use plumbline_ffi::own::{plumbline_engine_own_json, plumbline_engine_verse_note};
use plumbline_ffi::plans::{plumbline_engine_plan_start, plumbline_engine_plans_json};
use plumbline_ffi::{
    plumbline_engine_free, plumbline_engine_open, plumbline_engine_toc_json, plumbline_i18n_set_language,
    plumbline_string_free, PlumblineEngine,
};
use serde_json::Value;

const NOW: &str = "2026-12-23T15:00:00Z";

const KJV: &str = concat!(
    r#"{"format":"x","tokenization":"kjv1769-tok2","verses":1}"#,
    "\n",
    r#"{"b":"John","c":3,"t":[["","For","",[],0],["","God","",[],0]],"v":16}"#,
);

fn c(s: &str) -> CString {
    CString::new(s).unwrap()
}

unsafe fn take(p: *mut c_char) -> Option<String> {
    if p.is_null() {
        return None;
    }
    let s = CStr::from_ptr(p).to_str().unwrap().to_owned();
    plumbline_string_free(p);
    Some(s)
}

fn verse(book: &str, chapter: u16, verse: u16, words: &[&str]) -> Verse {
    let tokens = words
        .iter()
        .map(|w| Token { pre: String::new(), word: w.to_string(), post: String::new(), strongs: Vec::new(), flags: 0 })
        .collect();
    Verse { book: book.to_string(), chapter, verse, tokens }
}

fn new_testament() -> Vec<Verse> {
    let mut verses = Vec::new();
    for b in canon::BOOKS.iter().skip(39) {
        verses.push(verse(b.id, 1, 1, &["In", "the", "beginning"]));
        verses.push(verse(b.id, 1, 2, &[]));
        verses.push(verse(b.id, 1, 3, &[]));
        verses.push(verse(b.id, 1, 4, &["And", "the", "light"]));
    }
    verses
}

fn meta() -> sword::OwnBible {
    sword::OwnBible {
        format: sword::OWN_FORMAT.to_string(),
        name: "A Test Bible".to_string(),
        short: "ATB".to_string(),
        books: canon::BOOKS.iter().skip(39).map(|b| b.id.to_string()).collect(),
        verses: 54,
        printed: vec![("Matt".to_string(), 1, 4, 1, 5)],
        joined: vec![("Matt".to_string(), 1, 2)],
        ..Default::default()
    }
}

fn home(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("plumbline-own-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("data")).unwrap();
    std::fs::write(dir.join("data").join("kjv.jsonl"), KJV).unwrap();
    dir
}

fn add_own(home: &Path) {
    let cache = corpus::cache_bytes(&corpus::from_verses(sword::OWN_TOKENIZATION, new_testament())).unwrap();
    let data = home.join("data");
    std::fs::write(data.join(format!("{}.idxcache", sword::OWN_CORPUS_FILE)), cache).unwrap();
    std::fs::write(data.join(sword::OWN_META_FILE), serde_json::to_string(&meta()).unwrap()).unwrap();
}

unsafe fn open(home: &Path) -> *mut PlumblineEngine {
    let mut err: *mut c_char = ptr::null_mut();
    let e = plumbline_engine_open(c(home.to_str().unwrap()).as_ptr(), &mut err);
    assert!(err.is_null(), "unexpected open error: {:?}", take(err));
    assert!(!e.is_null());
    e
}

unsafe fn chapters(e: *mut PlumblineEngine, book: &str) -> u64 {
    let toc: Value = serde_json::from_str(&take(plumbline_engine_toc_json(e)).unwrap()).unwrap();
    toc["books"].as_array().unwrap().iter().find(|b| b["id"] == book).unwrap()["chapters"].as_u64().unwrap()
}

unsafe fn plans(e: *mut PlumblineEngine) -> Value {
    serde_json::from_str(&take(plumbline_engine_plans_json(e, c(NOW).as_ptr())).unwrap()).unwrap()
}

#[test]
fn a_reader_with_their_own_bible_reads_it_and_one_without_reads_the_shipped_one() {
    unsafe {
        let shipped = home("shipped");
        assert_eq!(take(plumbline_i18n_set_language(c("de").as_ptr(), c("en").as_ptr())).as_deref(), Some("de"));
        assert!(!i18n::own_active());
        add_own(&shipped);
        let e = open(&shipped);
        assert!(take(plumbline_engine_own_json(e)).is_none(), "a shipped language never opens the reader's own Bible");
        plumbline_engine_free(e);

        let lost = home("lost");
        assert_eq!(take(plumbline_i18n_set_language(c("own:en").as_ptr(), c("de").as_ptr())).as_deref(), Some("en"));
        assert!(i18n::own_active());
        let e = open(&lost);
        assert!(take(plumbline_engine_own_json(e)).is_none(), "with no Bible stored the shipped one opens");
        assert!(chapters(e, "John") > 0);
        assert!(chapters(e, "Gen") > 0, "a shipped Bible hides no book");
        assert!(take(plumbline_engine_plan_start(e, c("bible-365").as_ptr(), c(NOW).as_ptr())).is_none());
        plumbline_engine_free(e);

        let own = home("own");
        add_own(&own);
        std::fs::create_dir_all(own.join("plans")).unwrap();
        for f in std::fs::read_dir(lost.join("plans")).unwrap() {
            let f = f.unwrap();
            std::fs::copy(f.path(), own.join("plans").join(f.file_name())).unwrap();
        }
        let e = open(&own);
        let bible: Value = serde_json::from_str(&take(plumbline_engine_own_json(e)).unwrap()).unwrap();
        assert_eq!(bible["name"], "A Test Bible");
        assert_eq!(bible["oldTestament"], false);
        assert_eq!(bible["books"].as_array().unwrap().len(), 27);

        assert_eq!(chapters(e, "Gen"), 0);
        assert_eq!(chapters(e, "Mal"), 0);
        assert_eq!(chapters(e, "Matt"), 1);
        assert_eq!(chapters(e, "Rev"), 1);

        let p = plans(e);
        let running = &p["running"][0];
        assert_eq!(running["id"], "bible-365");
        assert_eq!(running["held"], true, "a plan under way is kept and marked as unreadable in this Bible");
        assert!(running.get("today").is_none());
        let offered: Vec<&str> = p["builtins"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|b| b["retired"] != true)
            .map(|b| b["id"].as_str().unwrap())
            .collect();
        assert!(offered.contains(&"nt-90"), "{offered:?}");
        assert!(!offered.contains(&"bible-180"), "{offered:?}");
        let refused = take(plumbline_engine_plan_start(e, c("bible-180").as_ptr(), c(NOW).as_ptr())).unwrap();
        assert_eq!(refused, i18n::t(i18n::Lang::En, "own.planNeedsBooks", &[]));
        assert!(take(plumbline_engine_plan_start(e, c("nt-90").as_ptr(), c(NOW).as_ptr())).is_none());

        let note = |r: &str| take(plumbline_engine_verse_note(e, c(r).as_ptr()));
        assert_eq!(note("Matt 1:1"), None);
        assert_eq!(note("Matt 1:2"), Some(i18n::t(i18n::Lang::En, "own.joined", &[])));
        assert_eq!(note("Matt 1:3"), Some(i18n::t(i18n::Lang::En, "own.absent", &[])));
        assert_eq!(note("Matt 1:4").as_deref(), Some("ATB 1:5"));
        assert!(note("Gen 1:1").unwrap().contains("Genesis"));

        let add = |r: &str| take(plumbline_engine_memory_add(e, c(r).as_ptr(), c(NOW).as_ptr()));
        assert_eq!(add("Matt 1:1"), None);
        assert_eq!(add("Matt 1:3"), Some(i18n::t(i18n::Lang::En, "own.absent", &[])));
        assert!(add("Gen 1:1").unwrap().contains("Genesis"));
        plumbline_engine_free(e);

        for dir in [shipped, lost, own] {
            let _ = std::fs::remove_dir_all(dir);
        }
        plumbline_i18n_set_language(c("en").as_ptr(), c("en").as_ptr());
    }
}
