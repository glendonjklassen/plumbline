#![allow(clippy::missing_safety_doc)]

#[cfg(target_arch = "wasm32")]
mod wasm;

use std::ffi::{c_char, c_void, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::ptr;
use std::sync::OnceLock;

use plumbline_core::akjv;
use plumbline_core::config;
use plumbline_core::corpus::{self, Corpus};
use plumbline_core::memory;
use plumbline_core::panel::{self, PanelSource};
use plumbline_core::reading;
use plumbline_core::renderings::{self, Renderings};
use plumbline_core::search::{self, Notes, SearchIx};
use plumbline_core::strongs::{self, OccurrenceIx, StrongsDict};
use plumbline_core::tag::{self, LoadedTag, TagTarget};
use plumbline_core::thread::{self, LoadedThread, ThreadEntry};
use plumbline_core::weave::{self, Link, LoadedWeave, WeaveKind};
use plumbline_core::{canon, devotional, export, hymnal, i18n, notes, session_slot, theme, tombstone, usernote, VRef};
use plumbline_layout::{layout_chapter, DisplayList, LayoutConfig, Measure, MeasureMemo, Memoized};

pub mod activity;
pub mod backup;
pub mod devotionals;
pub mod dwell;
pub mod hymn_favourites;
pub mod memory_abi;
pub mod memory_today;
pub mod notes_abi;
pub mod own;
pub mod plans;
pub mod prayers;
pub mod reading_map;
pub mod share;
#[cfg(feature = "ts")]
pub mod ts;
mod wire;
pub mod zone;

pub const PLUMBLINE_FLAG_ADDED: u32 = 1;
pub const PLUMBLINE_FLAG_DIVINE: u32 = 2;
pub const PLUMBLINE_FLAG_TITLE: u32 = 4;
pub const PLUMBLINE_FLAG_PARA: u32 = 8;
pub const PLUMBLINE_FLAG_RERENDERED: u32 = 16;

const _: () = assert!(PLUMBLINE_FLAG_ADDED == corpus::FLAG_ADDED);
const _: () = assert!(PLUMBLINE_FLAG_DIVINE == corpus::FLAG_DIVINE);
const _: () = assert!(PLUMBLINE_FLAG_TITLE == corpus::FLAG_TITLE);
const _: () = assert!(PLUMBLINE_FLAG_PARA == corpus::FLAG_PARA);
const _: () = assert!(PLUMBLINE_FLAG_RERENDERED == akjv::FLAG_RERENDERED);

pub const OCCURRENCE_CAP: usize = 500;

pub const PLUMBLINE_WIRE_VERSION: u32 = 2;

#[allow(dead_code)]
pub(crate) const WARM_SLICE: usize = 1024;

pub struct PlumblineEngine {
    corpus: Corpus,
    strongs: OnceLock<StrongsDict>,
    search_ix: OnceLock<SearchIx>,
    search_partial: std::sync::Mutex<Option<search::SearchIxBuilder>>,
    occ_partial: std::sync::Mutex<Option<strongs::OccurrenceIxBuilder>>,
    renderings_partial: std::sync::Mutex<Option<renderings::RenderingsBuilder>>,
    warm_phase: std::sync::atomic::AtomicUsize,
    defer_builds: std::sync::atomic::AtomicBool,
    occ_ix: OnceLock<OccurrenceIx>,
    renderings: OnceLock<Renderings>,
    home: Option<PathBuf>,
    study: std::sync::RwLock<StudyData>,
    hymnal: OnceLock<hymnal::Hymnal>,
    devotionals: OnceLock<Vec<devotional::Devotional>>,
    akjv: OnceLock<akjv::Akjv>,
    akjv_on: std::sync::atomic::AtomicBool,
    reading_words: OnceLock<reading::ChapterWords>,
    families: OnceLock<plumbline_core::strongs::Families>,
    dwell: std::sync::Mutex<reading::DwellTracker>,
    measure_memo: std::sync::Mutex<MeasureMemo>,
    own: Option<plumbline_core::sword::OwnBible>,
    alignments: Vec<plumbline_core::alignment::Alignment>,
}

impl PlumblineEngine {
    pub(crate) fn text_traits(&self) -> (bool, bool) {
        if let Some(own) = &self.own {
            return (own.rtl, own.unspaced);
        }
        let lang = i18n::Lang::for_tokenization(self.corpus.tokenization_version());
        (lang.is_some_and(|l| l.is_rtl()), lang.is_some_and(|l| l.script() == i18n::Script::Han))
    }

    pub(crate) fn own_note(&self, vref: &VRef) -> Option<String> {
        let own = self.own.as_ref()?;
        let has_text = self.corpus.verse(vref).is_some_and(|v| !v.tokens.is_empty());
        own.note(i18n::active(), vref, has_text)
    }

    pub(crate) fn has_text(&self, vref: &VRef) -> bool {
        self.corpus.verse(vref).is_some_and(|v| !v.tokens.is_empty())
    }

    fn new(corpus: Corpus, strongs: Option<StrongsDict>, home: Option<PathBuf>) -> PlumblineEngine {
        let strongs_cell = OnceLock::new();
        if let Some(sd) = strongs {
            let _ = strongs_cell.set(sd);
        }
        let study = load_study(&home);
        PlumblineEngine {
            corpus,
            strongs: strongs_cell,
            search_ix: OnceLock::new(),
            search_partial: std::sync::Mutex::new(None),
            occ_partial: std::sync::Mutex::new(None),
            renderings_partial: std::sync::Mutex::new(None),
            warm_phase: std::sync::atomic::AtomicUsize::new(0),
            defer_builds: std::sync::atomic::AtomicBool::new(false),
            occ_ix: OnceLock::new(),
            renderings: OnceLock::new(),
            home,
            study: std::sync::RwLock::new(study),
            akjv: OnceLock::new(),
            akjv_on: std::sync::atomic::AtomicBool::new(false),
            hymnal: OnceLock::new(),
            devotionals: OnceLock::new(),
            reading_words: OnceLock::new(),
            families: OnceLock::new(),
            dwell: std::sync::Mutex::new(reading::DwellTracker::default()),
            own: None,
            alignments: Vec::new(),
            measure_memo: std::sync::Mutex::new(MeasureMemo::new()),
        }
    }

    fn study_read(&self) -> std::sync::RwLockReadGuard<'_, StudyData> {
        self.study.read().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn study_write(&self) -> std::sync::RwLockWriteGuard<'_, StudyData> {
        self.study.write().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn strongs(&self) -> &StrongsDict {
        static EMPTY: OnceLock<StrongsDict> = OnceLock::new();
        self.strongs.get().unwrap_or_else(|| EMPTY.get_or_init(StrongsDict::new))
    }

    fn families(&self) -> Option<&plumbline_core::strongs::Families> {
        self.load_families();
        self.families.get()
    }

    fn load_families(&self) {
        if self.families.get().is_some() {
            return;
        }
        let Some(h) = &self.home else { return };
        if let Ok(parents) = strongs::load_derivations(h.join("data").join("derivation-families.json")) {
            let _ = self.families.set(strongs::Families::from_parents(&parents));
        }
    }

    fn load_core_data(&self) {
        let Some(h) = &self.home else { return };
        if self.strongs.get().is_none() {
            if let Ok(sd) = strongs::load_strongs(strongs_path(&h.join("data"))) {
                let _ = self.strongs.set(sd);
            }
        }
        self.load_families();
        let open_tok = self.corpus.tokenization_version().to_string();
        if let Some(file) = i18n::Lang::for_tokenization(&open_tok).and_then(|l| l.spec().modernization) {
            if self.akjv.get().is_none() {
                if let Some(a) = akjv::load_akjv(&open_tok, h.join("data").join(file)) {
                    let _ = self.akjv.set(a);
                }
            }
        }
        *self.study_write() = load_study(&self.home);
    }

    fn akjv(&self) -> Option<&akjv::Akjv> {
        self.akjv.get()
    }

    fn akjv_view(&self) -> Option<&akjv::Akjv> {
        self.akjv_on.load(std::sync::atomic::Ordering::Relaxed).then(|| self.akjv()).flatten()
    }

    fn search_ix(&self) -> &SearchIx {
        self.search_ix.get_or_init(|| {
            let mut ix = SearchIx::build(&self.corpus);
            ix.attach_notes(&self.corpus, &self.study_read().notes);
            ix
        })
    }

    fn warm_search_slice(&self, n: usize) -> i32 {
        if self.search_ix.get().is_some() {
            return 0;
        }
        let Ok(mut guard) = self.search_partial.lock() else {
            return 0;
        };
        let b = guard.get_or_insert_with(search::SearchIxBuilder::default);
        if b.feed(&self.corpus, n) {
            return 1;
        }
        let mut ix = guard.take().expect("builder present").finish();
        ix.attach_notes(&self.corpus, &self.study_read().notes);
        let _ = self.search_ix.set(ix);
        0
    }

    fn occ_ix(&self) -> &OccurrenceIx {
        self.occ_ix.get_or_init(|| OccurrenceIx::build(&self.corpus))
    }

    fn deferring(&self) -> bool {
        self.defer_builds.load(std::sync::atomic::Ordering::Relaxed)
    }

    #[allow(dead_code)]
    pub(crate) fn set_defer_builds(&self, on: bool) {
        self.defer_builds.store(on, std::sync::atomic::Ordering::Relaxed);
    }

    fn occ_ix_ready(&self) -> Option<&OccurrenceIx> {
        if self.deferring() {
            self.occ_ix.get()
        } else {
            Some(self.occ_ix())
        }
    }

    fn renderings_ready(&self) -> Option<&Renderings> {
        if self.deferring() {
            self.renderings.get()
        } else {
            Some(self.renderings())
        }
    }

    fn search_ix_ready(&self) -> Option<&SearchIx> {
        if self.deferring() {
            self.search_ix.get()
        } else {
            Some(self.search_ix())
        }
    }

    fn warm_occ_slice(&self, n: usize) -> i32 {
        if self.occ_ix.get().is_some() {
            return 0;
        }
        let Ok(mut guard) = self.occ_partial.lock() else {
            return 0;
        };
        let b = guard.get_or_insert_with(strongs::OccurrenceIxBuilder::default);
        if b.feed(&self.corpus, n) {
            return 1;
        }
        let _ = self.occ_ix.set(guard.take().expect("builder present").finish());
        0
    }

    #[allow(dead_code)]
    fn warm_next(&self, slice: usize) -> i32 {
        use std::sync::atomic::Ordering;
        self.defer_builds.store(true, Ordering::Relaxed);
        loop {
            let phase = self.warm_phase.load(Ordering::Relaxed);
            let more = match phase {
                0 => self.warm_search_slice(slice),
                1 => self.warm_occ_slice(slice),
                2 => self.warm_renderings_slice(slice),
                _ => return 0,
            };
            if more == 1 {
                return 1;
            }
            self.warm_phase.store(phase + 1, Ordering::Relaxed);
        }
    }

    fn warm_renderings_slice(&self, n: usize) -> i32 {
        if self.renderings.get().is_some() {
            return 0;
        }
        let Ok(mut guard) = self.renderings_partial.lock() else {
            return 0;
        };
        let b = guard.get_or_insert_with(renderings::RenderingsBuilder::default);
        if b.feed(&self.corpus, n) {
            return 1;
        }
        let _ = self.renderings.set(guard.take().expect("builder present").finish());
        0
    }

    fn renderings(&self) -> &Renderings {
        self.renderings.get_or_init(|| Renderings::build(&self.corpus))
    }

    fn hymnal(&self) -> &hymnal::Hymnal {
        if let Some(book) = self.hymnal.get() {
            return book;
        }
        static EMPTY: OnceLock<hymnal::Hymnal> = OnceLock::new();
        let empty = || EMPTY.get_or_init(hymnal::Hymnal::default);
        let Some(h) = &self.home else { return empty() };
        match hymnal::load(h.join("data").join("hymnal.json")) {
            Ok(book) if !book.hymns.is_empty() => {
                let _ = self.hymnal.set(book);
                self.hymnal.get().expect("just set")
            }
            _ => empty(),
        }
    }

    fn devotionals(&self) -> &[devotional::Devotional] {
        if let Some(all) = self.devotionals.get() {
            return all;
        }
        static EMPTY: OnceLock<Vec<devotional::Devotional>> = OnceLock::new();
        let empty = || EMPTY.get_or_init(Vec::new).as_slice();
        let Some(h) = &self.home else { return empty() };
        match devotional::load(h.join("data").join("devotional.json")) {
            Ok(all) if !all.is_empty() => {
                let _ = self.devotionals.set(all);
                self.devotionals.get().expect("just set")
            }
            _ => empty(),
        }
    }
}

#[derive(Default)]
struct StudyData {
    notes: Notes,
    threads: Vec<LoadedThread>,
    tags: Vec<LoadedTag>,
    weaves: Vec<LoadedWeave>,
    user_notes: Vec<usernote::LoadedNote>,
}

fn load_study(home: &Option<PathBuf>) -> StudyData {
    match home {
        Some(home) => StudyData {
            notes: notes::load_notes(home.join("data").join("kjv-notes.jsonl")).unwrap_or_default(),
            threads: thread::load_threads(home).0,
            tags: tag::load_tags(home).0,
            weaves: weave::load_weaves(home).0,
            user_notes: usernote::load_notes(home).0,
        },
        None => StudyData::default(),
    }
}

pub(crate) fn record_deleted(home: &Option<PathBuf>, keys: Vec<String>, after: &str) {
    if let Some(home) = home {
        let _ = tombstone::record(home, &keys, &tombstone::stamp_after(after, &now_stamp()));
    }
}

fn identity_of(id: Option<&str>, name: &str) -> String {
    tombstone::identity(id, name)
}

fn tag_keys(tags: &[LoadedTag], name: &str) -> (Vec<String>, String) {
    let wanted = name.trim().to_lowercase();
    let hits: Vec<&LoadedTag> = tags.iter().filter(|lt| lt.tag.name.trim().to_lowercase() == wanted).collect();
    let keys = hits.iter().map(|lt| tombstone::tag(&identity_of(lt.tag.id.as_deref(), &lt.tag.name))).collect();
    (keys, latest(hits.iter().map(|lt| lt.tag.updated.as_deref())))
}

fn latest<'a>(stamps: impl Iterator<Item = Option<&'a str>>) -> String {
    stamps.flatten().max().unwrap_or("").to_string()
}

fn file_name_of(path: &std::path::Path) -> String {
    path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()
}

fn _assert_engine_is_send_sync() {
    fn assert<T: Send + Sync>() {}
    assert::<PlumblineEngine>();
}

pub struct PlumblineDisplayList {
    inner: DisplayList,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct PlumblineLayoutConfig {
    pub width: f32,
    pub line_height: f32,
    pub space_width: f32,
    pub verse_num_gap: f32,
    pub para_indent: f32,
    pub para_spacing: f32,
    pub verse_break: u32,
    pub verse_numbers: u32,
    pub chapter_label: u32,
}

impl From<PlumblineLayoutConfig> for LayoutConfig {
    fn from(c: PlumblineLayoutConfig) -> LayoutConfig {
        LayoutConfig {
            width: c.width,
            line_height: c.line_height,
            space_width: c.space_width,
            verse_num_gap: c.verse_num_gap,
            para_indent: c.para_indent,
            para_spacing: c.para_spacing,
            verse_break: c.verse_break != 0,
            verse_numbers: c.verse_numbers != 0,
            chapter_label: c.chapter_label != 0,
            rtl: false,
        }
    }
}

pub type PlumblineMeasureFn = Option<extern "C" fn(ctx: *mut c_void, text: *const c_char) -> f32>;

struct FfiMeasure {
    f: extern "C" fn(*mut c_void, *const c_char) -> f32,
    ctx: *mut c_void,
}

impl Measure for FfiMeasure {
    fn text_width(&self, text: &str) -> f32 {
        let w = match CString::new(text) {
            Ok(c) => (self.f)(self.ctx, c.as_ptr()),
            Err(_) => 0.0,
        };
        if w.is_finite() && w >= 0.0 {
            w
        } else {
            0.0
        }
    }
}

fn font_identity(cfg: &PlumblineLayoutConfig) -> u64 {
    ((cfg.line_height.to_bits() as u64) << 32) | cfg.space_width.to_bits() as u64
}

fn guard<T>(default: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(default)
}

fn guard_err(f: impl FnOnce() -> *mut c_char) -> *mut c_char {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| out_string("internal error".to_string()))
}

fn now_stamp() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    plumbline_core::civil::stamp_from_epoch_secs(secs)
}

fn out_string(s: String) -> *mut c_char {
    match CString::new(s) {
        Ok(c) => c.into_raw(),
        Err(_) => ptr::null_mut(),
    }
}

fn out_json<T: serde::Serialize>(value: &T) -> *mut c_char {
    match serde_json::to_string(value) {
        Ok(s) => out_string(s),
        Err(_) => ptr::null_mut(),
    }
}

unsafe fn opt_str<'a>(p: *const c_char) -> Option<&'a str> {
    if p.is_null() {
        None
    } else {
        CStr::from_ptr(p).to_str().ok()
    }
}

unsafe fn set_err(out_err: *mut *mut c_char, msg: String) {
    if !out_err.is_null() {
        *out_err = out_string(msg);
    }
}

#[no_mangle]
pub extern "C" fn plumbline_version() -> *mut c_char {
    out_string(env!("CARGO_PKG_VERSION").to_string())
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_string_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        drop(CString::from_raw(ptr));
    }
}

pub fn corpus_for(home: &str, lang: i18n::Lang) -> PathBuf {
    PathBuf::from(home).join("data").join(lang.corpus().file)
}

fn strongs_path(data: &std::path::Path) -> PathBuf {
    data.join("strongs.json")
}

fn open_own(home: &str) -> Option<(Corpus, plumbline_core::sword::OwnBible)> {
    use plumbline_core::sword;
    let data = PathBuf::from(home).join("data");
    let meta = sword::OwnBible::parse(&std::fs::read_to_string(data.join(sword::OWN_META_FILE)).ok()?)?;
    let corpus = corpus::load_corpus(data.join(sword::OWN_CORPUS_FILE)).ok()?;
    (corpus.tokenization_version() == sword::OWN_TOKENIZATION).then_some((corpus, meta))
}

fn open_corpus(home: &str, lang: i18n::Lang) -> Result<Corpus, plumbline_core::Error> {
    let path = corpus_for(home, lang);
    match corpus::load_corpus(&path) {
        Ok(c) => Ok(c),
        Err(e) if lang != i18n::Lang::En => {
            eprintln!("plumbline: {} unavailable ({e}); opening the KJV", path.display());
            corpus::load_corpus(corpus_for(home, i18n::Lang::En))
        }
        Err(e) => Err(e),
    }
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_open(home: *const c_char, out_err: *mut *mut c_char) -> *mut PlumblineEngine {
    guard(ptr::null_mut(), || {
        if !out_err.is_null() {
            *out_err = ptr::null_mut();
        }
        let Some(home) = opt_str(home) else {
            set_err(out_err, "home path is null or not valid UTF-8".into());
            return ptr::null_mut();
        };
        let own = if i18n::own_active() { open_own(home) } else { None };
        let (corpus, own) = match own {
            Some((corpus, meta)) => (corpus, Some(meta)),
            None => match open_corpus(home, i18n::active()) {
                Ok(c) => (c, None),
                Err(e) => {
                    set_err(out_err, e.to_string());
                    return ptr::null_mut();
                }
            },
        };
        let strongs_path = strongs_path(&PathBuf::from(home).join("data"));
        let strongs = if strongs_path.exists() {
            match strongs::load_strongs(&strongs_path) {
                Ok(s) => Some(s),
                Err(e) => {
                    set_err(out_err, e.to_string());
                    return ptr::null_mut();
                }
            }
        } else {
            None
        };
        let mut engine = PlumblineEngine::new(corpus, strongs, Some(PathBuf::from(home)));
        engine.own = own;
        Box::into_raw(Box::new(engine))
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_open_lang(
    home: *const c_char,
    lang: *const c_char,
    out_err: *mut *mut c_char,
) -> *mut PlumblineEngine {
    guard(ptr::null_mut(), || {
        if !out_err.is_null() {
            *out_err = ptr::null_mut();
        }
        let (Some(home), Some(code)) = (opt_str(home), opt_str(lang)) else {
            set_err(out_err, "home path or language is null or not valid UTF-8".into());
            return ptr::null_mut();
        };
        let Some(lang) = i18n::Lang::shipped(code).filter(|l| !l.is_menus_only()) else {
            set_err(out_err, format!("this build does not ship a Bible for the language `{code}`"));
            return ptr::null_mut();
        };
        let corpus = match corpus::load_corpus(corpus_for(home, lang)) {
            Ok(c) => c,
            Err(e) => {
                set_err(out_err, e.to_string());
                return ptr::null_mut();
            }
        };
        let data = PathBuf::from(home).join("data");
        let strongs_path = strongs_path(&data);
        let strongs = if strongs_path.exists() {
            match strongs::load_strongs(&strongs_path) {
                Ok(s) => Some(s),
                Err(e) => {
                    set_err(out_err, e.to_string());
                    return ptr::null_mut();
                }
            }
        } else {
            None
        };
        Box::into_raw(Box::new(PlumblineEngine::new(corpus, strongs, Some(PathBuf::from(home)))))
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_open_original(
    home: *const c_char,
    code: *const c_char,
    out_err: *mut *mut c_char,
) -> *mut PlumblineEngine {
    guard(ptr::null_mut(), || {
        if !out_err.is_null() {
            *out_err = ptr::null_mut();
        }
        let (Some(home), Some(code)) = (opt_str(home), opt_str(code)) else {
            set_err(out_err, "home path or code is null or not valid UTF-8".into());
            return ptr::null_mut();
        };
        let Some(spec) = plumbline_core::original::original(code) else {
            set_err(out_err, format!("this build does not ship the original text `{code}`"));
            return ptr::null_mut();
        };
        match corpus::load_corpus(PathBuf::from(home).join("data").join(spec.corpus.file)) {
            Ok(c) if c.tokenization_version() == spec.corpus.tokenization => {
                let data = PathBuf::from(home).join("data");
                let mut engine = PlumblineEngine::new(c, None, Some(PathBuf::from(home)));
                engine.alignments = spec
                    .alignments
                    .iter()
                    .filter_map(|a| plumbline_core::alignment::Alignment::load(data.join(a.file)))
                    .collect();
                Box::into_raw(Box::new(engine))
            }
            Ok(_) => {
                set_err(out_err, format!("the file for `{code}` holds another text"));
                ptr::null_mut()
            }
            Err(e) => {
                set_err(out_err, e.to_string());
                ptr::null_mut()
            }
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_open_from_bytes(
    kjv_ptr: *const u8,
    kjv_len: usize,
    strongs_ptr: *const u8,
    strongs_len: usize,
    out_err: *mut *mut c_char,
) -> *mut PlumblineEngine {
    guard(ptr::null_mut(), || {
        if !out_err.is_null() {
            *out_err = ptr::null_mut();
        }

        let read = |p: *const u8, n: usize| -> &[u8] {
            if p.is_null() || n == 0 {
                &[]
            } else {
                std::slice::from_raw_parts(p, n)
            }
        };
        let kjv_bytes = read(kjv_ptr, kjv_len);
        let strongs_bytes = read(strongs_ptr, strongs_len);

        let kjv_str = match std::str::from_utf8(kjv_bytes) {
            Ok(s) => s,
            Err(e) => {
                set_err(out_err, format!("kjv bytes are not valid UTF-8: {e}"));
                return ptr::null_mut();
            }
        };
        let corpus = match corpus::from_str(kjv_str) {
            Ok(c) => c,
            Err(e) => {
                set_err(out_err, e.to_string());
                return ptr::null_mut();
            }
        };
        let strongs: StrongsDict = match strongs::parse_strongs(strongs_bytes) {
            Ok(s) => s,
            Err(e) => {
                set_err(out_err, format!("could not parse strongs.json: {e}"));
                return ptr::null_mut();
            }
        };
        Box::into_raw(Box::new(PlumblineEngine::new(corpus, Some(strongs), None)))
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_free(engine: *mut PlumblineEngine) {
    if !engine.is_null() {
        drop(Box::from_raw(engine));
    }
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_toc_json(engine: *const PlumblineEngine) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let Some(engine) = engine.as_ref() else {
            return ptr::null_mut();
        };
        let books: Vec<wire::TocBook> = canon::BOOKS
            .iter()
            .map(|b| wire::TocBook {
                id: b.id,
                name: i18n::book_name(i18n::active(), b.id),
                chapters: if engine.own.is_none() || engine.corpus.has_book(b.id) {
                    engine.corpus.chapter_count(b.id)
                } else {
                    0
                },
            })
            .collect();
        out_json(&wire::Toc { books })
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_chapter_count(engine: *const PlumblineEngine, book: *const c_char) -> u32 {
    guard(0, || match (engine.as_ref(), opt_str(book)) {
        (Some(engine), Some(book)) => engine.corpus.chapter_count(book) as u32,
        _ => 0,
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_random_verse(engine: *const PlumblineEngine, pick: u32) -> *mut c_char {
    guard(ptr::null_mut(), || match engine.as_ref().and_then(|e| e.corpus.verse_for(pick)) {
        Some(vref) => out_string(vref.ref_key()),
        None => ptr::null_mut(),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_chapter_verse_count(
    engine: *const PlumblineEngine,
    book: *const c_char,
    chapter: u32,
) -> u32 {
    guard(0, || match (engine.as_ref(), opt_str(book)) {
        (Some(engine), Some(book)) => engine
            .corpus
            .chapter_verses(book, chapter.min(u16::MAX as u32) as u16)
            .iter()
            .map(|v| v.verse as u32)
            .max()
            .unwrap_or(0),
        _ => 0,
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_verse_json(
    engine: *const PlumblineEngine,
    ref_key: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(engine), Some(rk)) = (engine.as_ref(), opt_str(ref_key)) else {
            return ptr::null_mut();
        };
        let Some(vref) = VRef::parse_ref_key(rk) else {
            return ptr::null_mut();
        };
        match engine.corpus.verse(&vref) {
            Some(v) => out_json(&wire::verse_to_wire(v)),
            None => ptr::null_mut(),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_token_json(
    engine: *const PlumblineEngine,
    ref_key: *const c_char,
    token_index: u32,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(engine), Some(rk)) = (engine.as_ref(), opt_str(ref_key)) else {
            return ptr::null_mut();
        };
        let Some(vref) = VRef::parse_ref_key(rk) else {
            return ptr::null_mut();
        };
        match engine.corpus.verse(&vref).and_then(|v| v.tokens.get(token_index as usize)) {
            Some(t) => out_json(&wire::token_to_wire(t)),
            None => ptr::null_mut(),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_set_akjv_overlay(engine: *const PlumblineEngine, on: bool) {
    if let Some(e) = engine.as_ref() {
        e.akjv_on.store(on, std::sync::atomic::Ordering::Relaxed);
    }
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_akjv_available(engine: *const PlumblineEngine) -> bool {
    engine.as_ref().is_some_and(|e| e.akjv().is_some())
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_akjv_token_json(
    engine: *const PlumblineEngine,
    ref_key: *const c_char,
    token_index: u32,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(rk)) = (engine.as_ref(), opt_str(ref_key)) else {
            return ptr::null_mut();
        };
        let (Some(a), Some(v)) = (e.akjv(), VRef::parse_ref_key(rk)) else {
            return ptr::null_mut();
        };
        let Ok(tok) = u16::try_from(token_index) else { return ptr::null_mut() };
        let Some(span) = a.span_at(&v, tok) else { return ptr::null_mut() };
        let Some(verse) = e.corpus.verse(&v) else { return ptr::null_mut() };
        let kjv = plumbline_core::corpus::render_tokens(
            verse.tokens.iter().take(span.end as usize + 1).skip(span.start as usize),
        );
        out_json(&wire::AkjvTokenWire { akjv: span.text.clone(), kjv: kjv.trim().to_string() })
    })
}

struct LayoutAsk<'a> {
    book: &'a str,
    chapter: u32,
    cfg: PlumblineLayoutConfig,
    rows: plumbline_core::rows::RowSet,
    marked: Option<u16>,
    greek_percent: u32,
    roman_percent: u32,
}

fn lay_out(
    engine: &PlumblineEngine,
    original: Option<&PlumblineEngine>,
    ask: &LayoutAsk,
    shell: &FfiMeasure,
) -> *mut PlumblineDisplayList {
    let Ok(chapter) = u16::try_from(ask.chapter) else {
        return ptr::null_mut();
    };
    let verses = engine.corpus.chapter_verses(ask.book, chapter);
    if verses.is_empty() {
        return ptr::null_mut();
    }
    let overlaid: Vec<plumbline_core::corpus::Verse>;
    let verses = match engine.akjv_view() {
        Some(a) => {
            overlaid = verses.iter().map(|v| a.overlay_verse(v).unwrap_or_else(|| v.clone())).collect();
            &overlaid[..]
        }
        None => verses,
    };
    let m = Memoized::new(&engine.measure_memo, font_identity(&ask.cfg), shell);
    let mut layout = LayoutConfig::from(ask.cfg);
    let (rtl, unspaced) = engine.text_traits();
    layout.rtl = rtl;
    if unspaced {
        layout.space_width = 0.0;
    }
    let theirs: &[plumbline_core::corpus::Verse] = match original {
        Some(o) if !ask.rows.is_plain() => o.corpus.chapter_verses(ask.book, chapter),
        _ => &[],
    };
    let dl = if theirs.is_empty() {
        layout_chapter(verses, &m, &layout)
    } else {
        let alignment = original.filter(|_| engine.own.is_none()).and_then(|o| {
            let (theirs, ours) = (o.corpus.tokenization_version(), engine.corpus.tokenization_version());
            o.alignments.iter().find(|a| a.joins(theirs, ours))
        });
        let spec = original.and_then(|o| plumbline_core::original::for_tokenization(o.corpus.tokenization_version()));
        let stacked: Vec<plumbline_layout::RowVerse> = verses
            .iter()
            .map(|b| {
                let original = theirs.iter().find(|o| o.verse == b.verse);
                let aligned =
                    original.zip(alignment).and_then(|(o, a)| a.pairing(&b.vref(), o.tokens.len(), b.tokens.len()));
                plumbline_layout::RowVerse { bible: b, original, aligned }
            })
            .collect();
        let rows = plumbline_layout::RowsConfig {
            rows: ask.rows,
            marked: ask.marked,
            word_space: ask.cfg.space_width,
            original_scale: plumbline_core::rows::row_scale(ask.greek_percent),
            roman_scale: plumbline_core::rows::row_scale(ask.roman_percent),
            original_rtl: spec.is_some_and(|s| s.rtl),
            romanise: spec.map_or(plumbline_core::greek::romanise_token, |s| s.romanise),
        };
        plumbline_layout::layout_rows(&stacked, &m, &layout, &rows)
    };
    Box::into_raw(Box::new(PlumblineDisplayList { inner: dl }))
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_layout_chapter(
    engine: *const PlumblineEngine,
    book: *const c_char,
    chapter: u32,
    cfg: PlumblineLayoutConfig,
    measure: PlumblineMeasureFn,
    measure_ctx: *mut c_void,
) -> *mut PlumblineDisplayList {
    guard(ptr::null_mut(), || {
        let (Some(engine), Some(book), Some(measure)) = (engine.as_ref(), opt_str(book), measure) else {
            return ptr::null_mut();
        };
        let ask = LayoutAsk {
            book,
            chapter,
            cfg,
            rows: plumbline_core::rows::RowSet::PLAIN,
            marked: None,
            greek_percent: 0,
            roman_percent: 0,
        };
        lay_out(engine, None, &ask, &FfiMeasure { f: measure, ctx: measure_ctx })
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_layout_rows(
    engine: *const PlumblineEngine,
    original: *const PlumblineEngine,
    book: *const c_char,
    chapter: u32,
    cfg: PlumblineLayoutConfig,
    rows: *const c_char,
    marked_verse: u32,
    measure: PlumblineMeasureFn,
    measure_ctx: *mut c_void,
    greek_percent: u32,
    roman_percent: u32,
) -> *mut PlumblineDisplayList {
    guard(ptr::null_mut(), || {
        let (Some(engine), Some(book), Some(measure)) = (engine.as_ref(), opt_str(book), measure) else {
            return ptr::null_mut();
        };
        let ask = LayoutAsk {
            book,
            chapter,
            cfg,
            rows: plumbline_core::rows::RowSet::parse(opt_str(rows).unwrap_or("")),
            marked: u16::try_from(marked_verse).ok().filter(|v| *v > 0),
            greek_percent,
            roman_percent,
        };
        lay_out(engine, original.as_ref(), &ask, &FfiMeasure { f: measure, ctx: measure_ctx })
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_layout_to_json(dl: *const PlumblineDisplayList) -> *mut c_char {
    guard(ptr::null_mut(), || match dl.as_ref() {
        Some(dl) => out_json(&wire::display_list_to_wire(&dl.inner)),
        None => ptr::null_mut(),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_layout_height(dl: *const PlumblineDisplayList) -> f32 {
    guard(0.0, || dl.as_ref().map(|d| d.inner.height).unwrap_or(0.0))
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_layout_width(dl: *const PlumblineDisplayList) -> f32 {
    guard(0.0, || dl.as_ref().map(|d| d.inner.width).unwrap_or(0.0))
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_layout_item_count(dl: *const PlumblineDisplayList) -> u32 {
    guard(0, || dl.as_ref().map(|d| d.inner.items.len() as u32).unwrap_or(0))
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_layout_hit_test_json(
    dl: *const PlumblineDisplayList,
    x: f32,
    y: f32,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let Some(dl) = dl.as_ref() else {
            return ptr::null_mut();
        };
        match dl.inner.hit_test(x, y) {
            Some(hit) => out_json(&wire::hit_to_wire(&hit)),
            None => ptr::null_mut(),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_layout_free(dl: *mut PlumblineDisplayList) {
    if !dl.is_null() {
        drop(Box::from_raw(dl));
    }
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_strongs_json(
    engine: *const PlumblineEngine,
    code: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(engine), Some(code)) = (engine.as_ref(), opt_str(code)) else {
            return ptr::null_mut();
        };
        match engine.strongs().get(code) {
            Some(e) => out_json(&wire::strongs_to_wire(code, e)),
            None => ptr::null_mut(),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_strongs_occurrences_json(
    engine: *const PlumblineEngine,
    code: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(engine), Some(code)) = (engine.as_ref(), opt_str(code)) else {
            return ptr::null_mut();
        };
        let Some(occ) = engine.occ_ix_ready() else {
            return ptr::null_mut();
        };
        let all = occ.verses(code);
        let total = all.len();
        let verses: Vec<String> = all.iter().take(OCCURRENCE_CAP).map(|v| v.ref_key()).collect();
        out_json(&wire::Occurrences { code: code.to_string(), total, capped: total > verses.len(), verses })
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_word_codes_json(
    engine: *const PlumblineEngine,
    word: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(engine), Some(word)) = (engine.as_ref(), opt_str(word)) else {
            return ptr::null_mut();
        };
        let codes = engine
            .renderings()
            .word_codes(word)
            .into_iter()
            .map(|(code, count)| wire::WireWordCode { code: code.to_string(), count })
            .collect();
        out_json(&wire::WireWordCodes { word: word.to_string(), codes })
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_search_json(
    engine: *const PlumblineEngine,
    query: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(engine), Some(query)) = (engine.as_ref(), opt_str(query)) else {
            return ptr::null_mut();
        };
        let study = engine.study_read();
        match search::run_search(&engine.corpus, &study.notes, engine.search_ix(), query) {
            Some(answer) => out_json(&wire::search_to_wire(&answer)),
            None => ptr::null_mut(),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_search_scoped_json(
    engine: *const PlumblineEngine,
    query: *const c_char,
    scope: *const c_char,
    matching: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(engine), Some(query)) = (engine.as_ref(), opt_str(query)) else {
            return ptr::null_mut();
        };
        let study = engine.study_read();
        let scope = opt_str(scope).and_then(search::SearchScope::parse).unwrap_or_default();
        let matching = opt_str(matching).and_then(search::SearchMatch::parse).unwrap_or_default();
        match search::run_search_scoped(&engine.corpus, &study.notes, engine.search_ix(), query, &scope, matching) {
            Some(answer) => out_json(&wire::search_to_wire(&answer)),
            None => ptr::null_mut(),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_threads_json(engine: *const PlumblineEngine) -> *mut c_char {
    guard(ptr::null_mut(), || match engine.as_ref() {
        Some(e) => out_json(&wire::threads_to_wire(&e.study_read().threads)),
        None => ptr::null_mut(),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_tags_json(engine: *const PlumblineEngine) -> *mut c_char {
    guard(ptr::null_mut(), || match engine.as_ref() {
        Some(e) => out_json(&wire::tags_to_wire(&e.study_read().tags)),
        None => ptr::null_mut(),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_verse_xrefs_json(
    engine: *const PlumblineEngine,
    ref_key: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(rk)) = (engine.as_ref(), opt_str(ref_key)) else {
            return ptr::null_mut();
        };
        match VRef::parse_ref_key(rk) {
            Some(vref) => out_json(&wire::verse_xrefs_to_wire(&e.study_read().weaves, &vref)),
            None => ptr::null_mut(),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_suggested_weaves_json(engine: *const PlumblineEngine) -> *mut c_char {
    guard(ptr::null_mut(), || match engine.as_ref() {
        Some(e) => out_json(&wire::suggested_weaves_to_wire(&e.study_read().weaves)),
        None => ptr::null_mut(),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_thread_add(
    engine: *mut PlumblineEngine,
    name: *const c_char,
    ref_key: *const c_char,
    note: *const c_char,
    added: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        };
        let (Some(name), Some(rk), Some(added)) = (opt_str(name), opt_str(ref_key), opt_str(added)) else {
            return out_string("null or invalid argument".to_string());
        };
        let Some(vref) = VRef::parse_ref_key(rk) else {
            return out_string(format!("bad ref: {rk}"));
        };
        let (span, text) = match engine.corpus.verse(&vref) {
            Some(v) => {
                let words: Vec<String> = v.tokens.iter().map(|t| t.word.clone()).collect();
                ((0u16, words.len().saturating_sub(1) as u16), words)
            }
            None => ((0, 0), Vec::new()),
        };
        let entry = ThreadEntry {
            vref,
            span,
            text,
            note: opt_str(note).map(str::to_string),
            added: added.to_string(),
            end: None,
        };
        let mut study = engine.study_write();
        match thread::add_to_thread(&home, &study.threads, name, canon::TOKENIZATION_VERSION, entry) {
            Ok(_) => {
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_thread_add_range(
    engine: *mut PlumblineEngine,
    name: *const c_char,
    ref_key: *const c_char,
    end_verse: u32,
    note: *const c_char,
    added: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        };
        let (Some(name), Some(rk), Some(added)) = (opt_str(name), opt_str(ref_key), opt_str(added)) else {
            return out_string("null or invalid argument".to_string());
        };
        let Some(vref) = VRef::parse_ref_key(rk) else {
            return out_string(format!("bad ref: {rk}"));
        };
        let last =
            engine.corpus.chapter_verses(&vref.book, vref.chapter).last().map(|v| v.vref().verse as u32).unwrap_or(0);
        let end = match end_verse {
            0 => None,
            e if e > vref.verse as u32 && e <= last => Some(e as u16),
            e => return out_string(format!("bad range end {e} for {rk}")),
        };
        let (span, text) = match engine.corpus.verse(&vref) {
            Some(v) => {
                let words: Vec<String> = v.tokens.iter().map(|t| t.word.clone()).collect();
                ((0u16, words.len().saturating_sub(1) as u16), words)
            }
            None => ((0, 0), Vec::new()),
        };
        let entry =
            ThreadEntry { vref, span, text, note: opt_str(note).map(str::to_string), added: added.to_string(), end };
        let mut study = engine.study_write();
        match thread::add_to_thread(&home, &study.threads, name, canon::TOKENIZATION_VERSION, entry) {
            Ok(_) => {
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_thread_create(
    engine: *mut PlumblineEngine,
    name: *const c_char,
    outline_json: *const c_char,
    created: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        };
        let (Some(name), Some(created)) = (opt_str(name), opt_str(created)) else {
            return out_string("null or invalid argument".to_string());
        };
        let outline: Vec<thread::OutlineBlock> = match opt_str(outline_json) {
            None | Some("") => Vec::new(),
            Some(j) => match serde_json::from_str(j) {
                Ok(o) => o,
                Err(e) => return out_string(format!("bad outline: {e}")),
            },
        };
        let mut study = engine.study_write();
        match thread::create_thread(&home, &study.threads, name, canon::TOKENIZATION_VERSION, outline, created) {
            Ok(_) => {
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_thread_set_outline(
    engine: *mut PlumblineEngine,
    name: *const c_char,
    outline_json: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        if engine.home.is_none() {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        }
        let (Some(name), Some(j)) = (opt_str(name), opt_str(outline_json)) else {
            return out_string("null or invalid argument".to_string());
        };
        let outline: Vec<thread::OutlineBlock> = match serde_json::from_str(j) {
            Ok(o) => o,
            Err(e) => return out_string(format!("bad outline: {e}")),
        };
        let mut study = engine.study_write();
        match thread::set_thread_outline(&study.threads, name, outline, &now_stamp()) {
            Ok(_) => {
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_passage_query_json(
    engine: *const PlumblineEngine,
    query: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || match engine.as_ref() {
        Some(e) => {
            let found = opt_str(query).and_then(|q| plumbline_core::search::parse_passage_query(&e.corpus, q));
            out_json(&wire::WirePassageQuery {
                verse: found.as_ref().map(|(v, _)| v.ref_key()),
                display: found.as_ref().map(|(v, _)| v.display()).unwrap_or_default(),
                end: found.and_then(|(_, end)| end),
            })
        }
        None => ptr::null_mut(),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_thread_remove(
    engine: *mut PlumblineEngine,
    name: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        if engine.home.is_none() {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        }
        let Some(name) = opt_str(name) else {
            return out_string("null or invalid argument".to_string());
        };
        let mut study = engine.study_write();
        let wanted = name.trim().to_lowercase();
        let hits: Vec<&LoadedThread> =
            study.threads.iter().filter(|lt| lt.thread.name.trim().to_lowercase() == wanted).collect();
        let keys: Vec<String> =
            hits.iter().map(|lt| tombstone::thread(&identity_of(lt.thread.id.as_deref(), &lt.thread.name))).collect();
        let after = latest(hits.iter().map(|lt| lt.thread.updated.as_deref()));
        match thread::remove_thread(&study.threads, name) {
            Ok(_) => {
                record_deleted(&engine.home, keys, &after);
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_tag_add(
    engine: *mut PlumblineEngine,
    name: *const c_char,
    kind: *const c_char,
    value: *const c_char,
    note: *const c_char,
    added: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        };
        let (Some(name), Some(added)) = (opt_str(name), opt_str(added)) else {
            return out_string("null or invalid argument".to_string());
        };
        let target = match parse_target(kind, value) {
            Ok(t) => t,
            Err(e) => return out_string(e),
        };
        let mut study = engine.study_write();
        match tag::add_member(
            &home,
            &study.tags,
            name,
            canon::TOKENIZATION_VERSION,
            target,
            opt_str(note).map(str::to_string),
            added,
        ) {
            Ok(_) => {
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_tag_remove(
    engine: *mut PlumblineEngine,
    name: *const c_char,
    kind: *const c_char,
    value: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        let Some(name) = opt_str(name) else {
            return out_string("null name".to_string());
        };
        let target = match parse_target(kind, value) {
            Ok(t) => t,
            Err(e) => return out_string(e),
        };
        let wanted = name.trim().to_lowercase();
        let mut study = engine.study_write();
        let found = study.tags.iter().find(|lt| lt.tag.name.to_lowercase() == wanted).cloned();
        match found {
            Some(lt) => match tag::remove_member(&lt, &target, &now_stamp()) {
                Ok(()) => {
                    let id = identity_of(lt.tag.id.as_deref(), &lt.tag.name);
                    let added = lt.tag.members.iter().find(|m| m.target == target).map(|m| m.added.clone());
                    record_deleted(
                        &engine.home,
                        vec![tombstone::tag_member(&id, &tombstone::member_target(&target))],
                        added.as_deref().unwrap_or(""),
                    );
                    *study = load_study(&engine.home);
                    ptr::null_mut()
                }
                Err(e) => out_string(e.to_string()),
            },
            None => out_string(format!("no tag named {name}")),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_tag_delete(engine: *mut PlumblineEngine, name: *const c_char) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        if engine.home.is_none() {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        }
        let Some(name) = opt_str(name) else {
            return out_string("null or invalid argument".to_string());
        };
        let mut study = engine.study_write();
        let (keys, after) = tag_keys(&study.tags, name);
        match tag::remove_tag(&study.tags, name) {
            Ok(_) => {
                record_deleted(&engine.home, keys, &after);
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_tag_rename(
    engine: *mut PlumblineEngine,
    from: *const c_char,
    to: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        };
        let (Some(from), Some(to)) = (opt_str(from), opt_str(to)) else {
            return out_string("null or invalid argument".to_string());
        };
        let mut study = engine.study_write();
        let wanted = from.trim().to_lowercase();
        let hits: Vec<&LoadedTag> =
            study.tags.iter().filter(|lt| lt.tag.id.is_none() && lt.tag.name.trim().to_lowercase() == wanted).collect();
        let keys: Vec<String> = hits.iter().map(|lt| tombstone::tag(&identity_of(None, &lt.tag.name))).collect();
        let after = latest(hits.iter().map(|lt| lt.tag.updated.as_deref()));
        match tag::rename_tag(&home, &study.tags, from, to, &now_stamp()) {
            Ok(_) => {
                record_deleted(&engine.home, keys, &after);
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_tag_set_category(
    engine: *mut PlumblineEngine,
    name: *const c_char,
    category: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        if engine.home.is_none() {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        };
        let (Some(name), Some(category)) = (opt_str(name), opt_str(category)) else {
            return out_string("null or invalid argument".to_string());
        };
        let mut study = engine.study_write();
        match tag::set_tag_category(&study.tags, name, Some(category), &now_stamp()) {
            Ok(_) => {
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_tag_merge(
    engine: *mut PlumblineEngine,
    from: *const c_char,
    into: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        if engine.home.is_none() {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        }
        let (Some(from), Some(into)) = (opt_str(from), opt_str(into)) else {
            return out_string("null or invalid argument".to_string());
        };
        let mut study = engine.study_write();
        let (keys, after) = tag_keys(&study.tags, from);
        match tag::merge_tags(&study.tags, from, into, &now_stamp()) {
            Ok(_) => {
                record_deleted(&engine.home, keys, &after);
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_weave_add_link(
    engine: *mut PlumblineEngine,
    name: *const c_char,
    a_ref: *const c_char,
    b_ref: *const c_char,
    added: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        };
        let (Some(name), Some(a), Some(b), Some(added)) =
            (opt_str(name), opt_str(a_ref), opt_str(b_ref), opt_str(added))
        else {
            return out_string("null or invalid argument".to_string());
        };
        let (Some(av), Some(bv)) = (VRef::parse_ref_key(a), VRef::parse_ref_key(b)) else {
            return out_string("bad ref".to_string());
        };
        let mut study = engine.study_write();
        match weave::add_link(
            &home,
            &study.weaves,
            name,
            WeaveKind::Quotation,
            canon::TOKENIZATION_VERSION,
            added,
            Link::canon(av, bv),
        ) {
            Ok(_) => {
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_weave_from_tag(
    engine: *mut PlumblineEngine,
    tag_name: *const c_char,
    refs_json: *const c_char,
    weave_name: *const c_char,
    added: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        };
        let (Some(tag_name), Some(added)) = (opt_str(tag_name), opt_str(added)) else {
            return out_string("null or invalid argument".to_string());
        };
        let mut study = engine.study_write();
        let wanted = tag_name.trim().to_lowercase();
        let Some(lt) = study.tags.iter().find(|lt| lt.tag.name.to_lowercase() == wanted) else {
            return out_string(format!("no tag named \"{tag_name}\""));
        };
        let mut refs: Vec<VRef> = lt
            .tag
            .members
            .iter()
            .filter_map(|m| match &m.target {
                tag::TagTarget::Verse(v) => Some(v.clone()),
                _ => None,
            })
            .collect();
        if let Some(subset) = opt_str(refs_json) {
            let keys: Vec<String> = match serde_json::from_str(subset) {
                Ok(k) => k,
                Err(e) => return out_string(format!("bad refs JSON: {e}")),
            };
            let set: std::collections::BTreeSet<String> = keys.into_iter().collect();
            refs.retain(|v| set.contains(&v.ref_key()));
        }
        let name = opt_str(weave_name).map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&lt.tag.name).to_string();
        match weave::add_chain(
            &home,
            &study.weaves,
            &name,
            WeaveKind::Typological,
            canon::TOKENIZATION_VERSION,
            added,
            &refs,
        ) {
            Ok(_) => {
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

fn nth_suggested(weaves: &[LoadedWeave], index: usize) -> Option<usize> {
    weaves.iter().enumerate().filter(|(_, lw)| weave::is_suggested(lw)).nth(index).map(|(i, _)| i)
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_weave_approve(engine: *mut PlumblineEngine, index: u32) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        };
        let mut study = engine.study_write();
        let Some(i) = nth_suggested(&study.weaves, index as usize) else {
            return out_string(format!("no suggested weave at index {index}"));
        };
        let keys = vec![tombstone::suggested(&file_name_of(&study.weaves[i].file))];
        match weave::approve_weave(&home, &study.weaves[i], &now_stamp()) {
            Ok(_) => {
                record_deleted(&engine.home, keys, "");
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_weave_reject(engine: *mut PlumblineEngine, index: u32) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        if engine.home.is_none() {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        }
        let mut study = engine.study_write();
        let Some(i) = nth_suggested(&study.weaves, index as usize) else {
            return out_string(format!("no suggested weave at index {index}"));
        };
        let keys = vec![tombstone::suggested(&file_name_of(&study.weaves[i].file))];
        match weave::reject_weave(&study.weaves[i]) {
            Ok(()) => {
                record_deleted(&engine.home, keys, "");
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_weave_delete(engine: *mut PlumblineEngine, index: u32) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        if engine.home.is_none() {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        }
        let mut study = engine.study_write();
        let Some(lw) = study.weaves.get(index as usize) else {
            return out_string(format!("no weave at index {index}"));
        };
        let keys = vec![if weave::is_suggested(lw) {
            tombstone::suggested(&file_name_of(&lw.file))
        } else {
            tombstone::weave(&identity_of(lw.weave.id.as_deref(), &lw.weave.name))
        }];
        let after = lw.weave.updated.clone().unwrap_or_default();
        match weave::reject_weave(lw) {
            Ok(()) => {
                record_deleted(&engine.home, keys, &after);
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_thread_set_notes(
    engine: *mut PlumblineEngine,
    name: *const c_char,
    notes: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        if engine.home.is_none() {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        }
        let (Some(name), Some(notes)) = (opt_str(name), opt_str(notes)) else {
            return out_string("null or invalid argument".to_string());
        };
        let mut study = engine.study_write();
        match thread::set_thread_notes(&study.threads, name, notes, &now_stamp()) {
            Ok(_) => {
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_thread_set_opening(
    engine: *mut PlumblineEngine,
    name: *const c_char,
    opening: *const c_char,
) -> *mut c_char {
    set_thread_bookend(engine, name, opening, thread::set_thread_opening)
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_thread_set_closing(
    engine: *mut PlumblineEngine,
    name: *const c_char,
    closing: *const c_char,
) -> *mut c_char {
    set_thread_bookend(engine, name, closing, thread::set_thread_closing)
}

unsafe fn set_thread_bookend(
    engine: *mut PlumblineEngine,
    name: *const c_char,
    text: *const c_char,
    set: fn(&[thread::LoadedThread], &str, &str, &str) -> Result<std::path::PathBuf, plumbline_core::Error>,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        if engine.home.is_none() {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        }
        let (Some(name), Some(text)) = (opt_str(name), opt_str(text)) else {
            return out_string("null or invalid argument".to_string());
        };
        let mut study = engine.study_write();
        match set(&study.threads, name, text, &now_stamp()) {
            Ok(_) => {
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_thread_entry_set_note(
    engine: *mut PlumblineEngine,
    name: *const c_char,
    index: u32,
    note: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        if engine.home.is_none() {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        }
        let Some(name) = opt_str(name) else {
            return out_string("null or invalid name".to_string());
        };
        let mut study = engine.study_write();
        match thread::set_entry_note(
            &study.threads,
            name,
            index as usize,
            opt_str(note).map(str::to_string),
            &now_stamp(),
        ) {
            Ok(_) => {
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_thread_entry_remove(
    engine: *mut PlumblineEngine,
    name: *const c_char,
    index: u32,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        if engine.home.is_none() {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        }
        let Some(name) = opt_str(name) else {
            return out_string("null or invalid name".to_string());
        };
        let mut study = engine.study_write();
        match thread::remove_from_thread(&study.threads, name, index as usize, &now_stamp()) {
            Ok(_) => {
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_thread_entry_move(
    engine: *mut PlumblineEngine,
    name: *const c_char,
    from: u32,
    to: u32,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        if engine.home.is_none() {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        }
        let Some(name) = opt_str(name) else {
            return out_string("null or invalid name".to_string());
        };
        let mut study = engine.study_write();
        match thread::move_in_thread(&study.threads, name, from as usize, to as usize, &now_stamp()) {
            Ok(_) => {
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_weave_set_notes(
    engine: *mut PlumblineEngine,
    name: *const c_char,
    notes: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        if engine.home.is_none() {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        }
        let (Some(name), Some(notes)) = (opt_str(name), opt_str(notes)) else {
            return out_string("null or invalid argument".to_string());
        };
        let mut study = engine.study_write();
        match weave::set_weave_notes(&study.weaves, name, notes, &now_stamp()) {
            Ok(_) => {
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_verse_notes_json(
    engine: *const PlumblineEngine,
    ref_key: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(rk)) = (engine.as_ref(), opt_str(ref_key)) else {
            return ptr::null_mut();
        };
        let Some(vref) = VRef::parse_ref_key(rk) else {
            return ptr::null_mut();
        };
        let study = e.study_read();
        match study.notes.get(&vref) {
            Some(ns) if !ns.is_empty() => out_json(&wire::WireVerseNotes { verse: vref.ref_key(), notes: ns.clone() }),
            _ => ptr::null_mut(),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_weaves_json(engine: *const PlumblineEngine) -> *mut c_char {
    guard(ptr::null_mut(), || match engine.as_ref() {
        Some(e) => out_json(&wire::weaves_to_wire(&e.study_read().weaves, &e.corpus)),
        None => ptr::null_mut(),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_link_pairs_json(engine: *const PlumblineEngine) -> *mut c_char {
    guard(ptr::null_mut(), || match engine.as_ref() {
        Some(e) => out_json(&wire::link_pairs_to_wire(&e.study_read().weaves, &e.corpus)),
        None => ptr::null_mut(),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_canon_segments_json(engine: *const PlumblineEngine) -> *mut c_char {
    guard(ptr::null_mut(), || match engine.as_ref() {
        Some(_) => out_json(&wire::canon_segments_to_wire()),
        None => ptr::null_mut(),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_hymnal_json(engine: *const PlumblineEngine) -> *mut c_char {
    guard(ptr::null_mut(), || match engine.as_ref() {
        Some(e) => out_json(&wire::hymnal_to_wire(e.hymnal())),
        None => ptr::null_mut(),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_hymn_json(
    engine: *const PlumblineEngine,
    id: *const c_char,
    transpose: i32,
) -> *mut c_char {
    guard(ptr::null_mut(), || match (engine.as_ref(), opt_str(id)) {
        (Some(e), Some(id)) => match e.hymnal().get(id) {
            Some(h) => out_json(&wire::hymn_to_wire(h, transpose % 12)),
            None => ptr::null_mut(),
        },
        _ => ptr::null_mut(),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_chord_map_json(engine: *const PlumblineEngine) -> *mut c_char {
    guard(ptr::null_mut(), || match engine.as_ref() {
        Some(e) => out_json(&wire::chord_map_to_wire(&e.study_read().weaves)),
        None => ptr::null_mut(),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_constellation_json(
    engine: *const PlumblineEngine,
    page: u32,
    pins_json: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let Some(e) = engine.as_ref() else { return ptr::null_mut() };
        let pins: Vec<usize> = opt_str(pins_json).and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default();
        out_json(&wire::constellation_to_wire(&e.study_read().weaves, &e.corpus, page as usize, &pins))
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_gloss(engine: *const PlumblineEngine, code: *const c_char) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(code)) = (engine.as_ref(), opt_str(code)) else {
            return ptr::null_mut();
        };
        match english_gloss(e, code) {
            Some(g) => out_string(g),
            None => ptr::null_mut(),
        }
    })
}

const PANEL_OCC_CAP: usize = 300;

fn verse_segs(v: &corpus::Verse, hit: &dyn Fn(&corpus::Token) -> bool) -> Vec<(String, bool)> {
    let mut segs: Vec<(String, bool)> = Vec::new();
    let mut plain = String::new();
    for (i, t) in v.tokens.iter().enumerate() {
        if i > 0 {
            plain.push(' ');
        }
        plain.push_str(&t.pre);
        if hit(t) {
            if !plain.is_empty() {
                segs.push((std::mem::take(&mut plain), false));
            }
            segs.push((t.word.clone(), true));
        } else {
            plain.push_str(&t.word);
        }
        plain.push_str(&t.post);
    }
    if !plain.is_empty() {
        segs.push((plain, false));
    }
    segs
}

fn usage_over(
    corpus: &Corpus,
    all: &[usize],
    scope: &str,
    page: u32,
    headword: String,
    hit: &dyn Fn(&corpus::Token) -> bool,
) -> panel::WordUsageView {
    let ot_end = search::SearchScope::OldTestament.resolve(corpus).map_or(0, |r| r.end);
    let mut books = Vec::new();
    let (mut ot, mut nt) = (0u32, 0u32);
    for id in canon::book_ids() {
        let Some(r) = corpus.book_range(id) else { continue };
        let lo = all.partition_point(|&i| i < r.start);
        let hi = all.partition_point(|&i| i < r.end);
        let n = (hi - lo) as u32;
        if n == 0 {
            continue;
        }
        if r.start < ot_end {
            ot += n;
        } else {
            nt += n;
        }
        books.push((id.to_string(), i18n::book_name(i18n::active(), id), n));
    }

    let scope = search::SearchScope::parse(scope).unwrap_or(search::SearchScope::All);
    let in_scope = match scope.resolve(corpus) {
        None => all,
        Some(r) => {
            let lo = all.partition_point(|&i| i < r.start);
            let hi = all.partition_point(|&i| i < r.end);
            &all[lo..hi]
        }
    };
    let pages = in_scope.len().div_ceil(panel::USAGE_PAGE_LINES).max(1) as u32;
    let page = page.min(pages - 1);
    let start = page as usize * panel::USAGE_PAGE_LINES;
    let lines = in_scope[start..(start + panel::USAGE_PAGE_LINES).min(in_scope.len())]
        .iter()
        .filter_map(|&vi| {
            let v = corpus.verse_at(vi)?;
            let vref = VRef::new(v.book.clone(), v.chapter, v.verse);
            Some(panel::WordLineView { refkey: vref.ref_key(), display: vref.display(), segs: verse_segs(v, hit) })
        })
        .collect();

    panel::WordUsageView {
        word: headword,
        total: all.len() as u32,
        in_scope: in_scope.len() as u32,
        ot,
        nt,
        books,
        lines,
        page,
        pages,
    }
}

impl PanelSource for PlumblineEngine {
    fn is_kjv_text(&self) -> bool {
        self.corpus.tokenization_version() == canon::TOKENIZATION_VERSION
    }
    fn token_word(&self, verse: &str, token: u32) -> Option<String> {
        let v = VRef::parse_ref_key(verse)?;
        self.corpus.verse(&v)?.tokens.get(token as usize).map(|t| t.word.clone())
    }
    fn numbering_note(&self, refkey: &str) -> Option<String> {
        let vref = VRef::parse_ref_key(refkey)?;
        match &self.own {
            Some(_) => self.own_note(&vref),
            None => plumbline_core::versification::printed_note(i18n::active(), &vref),
        }
    }

    fn verse_display(&self, refkey: &str) -> Option<String> {
        VRef::parse_ref_key(refkey).map(|v| v.display())
    }
    fn occurrence_count(&self, code: &str) -> usize {
        self.occ_ix_ready().map_or(0, |ix| ix.verses(code).len())
    }
    fn strongs(&self, code: &str) -> Option<panel::StrongsView> {
        let e = self.strongs().get(code)?;
        Some(panel::StrongsView { lemma: e.lemma.clone(), xlit: e.xlit.clone(), pron: e.pron.clone() })
    }
    fn gloss(&self, code: &str) -> Option<String> {
        english_gloss(self, code)
    }
    fn chip(&self, code: &str) -> panel::ChipView {
        let entry = self.strongs().get(code);
        panel::ChipView {
            code: code.to_string(),
            gloss: english_gloss(self, code),
            lemma: entry.and_then(|e| e.lemma.clone()),
            xlit: entry.and_then(|e| e.xlit.clone()),
        }
    }
    fn word_codes(&self, word: &str) -> Vec<String> {
        self.renderings_ready()
            .map(|rx| {
                rx.word_sole_codes(word).into_iter().filter(|(_, n)| *n >= 2).map(|(c, _)| c.to_string()).collect()
            })
            .unwrap_or_default()
    }
    fn occurrences(&self, code: &str) -> panel::OccurrencesView {
        let Some(ix) = self.occ_ix_ready() else {
            return panel::OccurrencesView { total: 0, verses: Vec::new() };
        };
        let all = ix.verses(code);
        panel::OccurrencesView {
            total: all.len() as u32,
            verses: all.iter().take(PANEL_OCC_CAP).map(|v| (v.ref_key(), v.display())).collect(),
        }
    }
    fn word_usage(&self, word: &str, scope: &str, page: u32) -> Option<panel::WordUsageView> {
        let ix = self.search_ix_ready()?;
        let folded = search::fold_word(word);
        let (all, group) = if self.is_kjv_text() {
            let words: std::collections::HashSet<String> = ix.stem_group(&folded).iter().cloned().collect();
            (ix.stem_verses(&folded), words)
        } else {
            (ix.word_verses(&folded).to_vec(), std::collections::HashSet::from([folded.clone()]))
        };
        Some(usage_over(&self.corpus, &all, scope, page, folded, &move |t| group.contains(&search::fold_word(&t.word))))
    }
    fn code_usage(&self, code: &str, scope: &str, page: u32, family: bool) -> Option<panel::WordUsageView> {
        let ix = self.search_ix_ready()?;
        let family = if family { panel::PanelSource::code_family(self, code) } else { vec![code.to_string()] };
        let all: Vec<usize> = if family.len() == 1 {
            ix.lemma_verses(code).to_vec()
        } else {
            let mut v: Vec<usize> = family.iter().flat_map(|c| ix.lemma_verses(c).iter().copied()).collect();
            v.sort_unstable();
            v.dedup();
            v
        };
        let codes: std::collections::HashSet<String> = family.into_iter().collect();
        Some(usage_over(&self.corpus, &all, scope, page, code.to_string(), &move |t| {
            t.strongs.iter().any(|s| codes.contains(s))
        }))
    }
    fn code_family(&self, code: &str) -> Vec<String> {
        self.families().map(|f| f.family(code)).unwrap_or_else(|| vec![code.to_string()])
    }
    fn verse_xrefs(&self, verse: &str) -> Vec<panel::XrefView> {
        let Some(v) = VRef::parse_ref_key(verse) else { return Vec::new() };
        let study = self.study_read();
        wire::verse_xrefs_to_wire(&study.weaves, &v)
            .partners
            .into_iter()
            .map(|p| {
                let weave_index = study.weaves.iter().position(|lw| lw.weave.name == p.weave);
                panel::XrefView { verse: p.verse, display: p.display, weave: p.weave, weave_index }
            })
            .collect()
    }
    fn verse_tags(&self, verse: &str) -> Vec<(usize, String)> {
        self.study_read()
            .tags
            .iter()
            .enumerate()
            .filter_map(|(i, lt)| {
                let holds = lt
                    .tag
                    .members
                    .iter()
                    .any(|m| matches!(&m.target, plumbline_core::tag::TagTarget::Verse(v) if v.ref_key() == verse));
                holds.then(|| (i, lt.tag.name.clone()))
            })
            .collect()
    }
    fn verse_notes(&self, verse: &str) -> Vec<String> {
        let Some(v) = VRef::parse_ref_key(verse) else { return Vec::new() };
        self.study_read().notes.get(&v).cloned().unwrap_or_default()
    }
    fn user_notes(&self, verse: &str) -> Vec<(String, String)> {
        let Some(v) = VRef::parse_ref_key(verse) else { return Vec::new() };
        usernote::notes_on(&self.study_read().user_notes, &v)
            .into_iter()
            .map(|ln| (ln.note.id.clone(), ln.note.text.clone()))
            .collect()
    }
    fn threads(&self) -> Vec<panel::ThreadView> {
        self.study_read()
            .threads
            .iter()
            .map(|lt| panel::ThreadView {
                name: lt.thread.name.clone(),
                notes: lt.thread.notes.clone(),
                opening: lt.thread.opening.clone(),
                closing: lt.thread.closing.clone(),
                entries: lt
                    .thread
                    .entries
                    .iter()
                    .map(|e| panel::ThreadEntryView {
                        verse: e.vref.ref_key(),
                        display: e.vref.display(),
                        text: e.text.clone(),
                        note: e.note.clone(),
                    })
                    .collect(),
                outline: wire::outline_to_wire(&lt.thread)
                    .into_iter()
                    .map(|b| match (b.kind, b.entry) {
                        ("heading", _) => panel::OutlineView::Heading(b.text),
                        ("point", _) => panel::OutlineView::Point(b.text),
                        (_, Some(i)) => panel::OutlineView::Passage(i),
                        (_, None) => panel::OutlineView::Point(b.text),
                    })
                    .collect(),
            })
            .collect()
    }
    fn tags(&self) -> Vec<panel::TagView> {
        self.study_read()
            .tags
            .iter()
            .map(|lt| panel::TagView {
                name: lt.tag.name.clone(),
                category: lt.tag.category.clone(),
                members: lt
                    .tag
                    .members
                    .iter()
                    .map(|m| match &m.target {
                        plumbline_core::tag::TagTarget::Verse(v) => panel::TagMemberView {
                            kind: "verse".into(),
                            verse: Some(v.ref_key()),
                            display: Some(v.display()),
                            strongs: None,
                            note: m.note.clone(),
                        },
                        plumbline_core::tag::TagTarget::Concept(c) => panel::TagMemberView {
                            kind: "concept".into(),
                            verse: None,
                            display: None,
                            strongs: Some(c.clone()),
                            note: m.note.clone(),
                        },
                    })
                    .collect(),
            })
            .collect()
    }
    fn weaves(&self) -> Vec<panel::WeaveView> {
        self.study_read()
            .weaves
            .iter()
            .enumerate()
            .map(|(index, lw)| panel::WeaveView {
                index,
                name: lw.weave.name.clone(),
                kind_label: lw.weave.kind.label().to_string(),
                notes: lw.weave.own_notes().to_string(),
                suggested: plumbline_core::weave::is_suggested(lw),
                links: lw
                    .weave
                    .links
                    .iter()
                    .map(|l| panel::WeaveLinkView {
                        a: l.a.ref_key(),
                        a_display: l.a.display(),
                        b: l.b.ref_key(),
                        b_display: l.b.display(),
                        label: l.label.clone(),
                        span_a: l.span_a.map(|(lo, hi)| [lo, hi]),
                        span_b: l.span_b.map(|(lo, hi)| [lo, hi]),
                    })
                    .collect(),
            })
            .collect()
    }
    fn suggested(&self) -> Vec<panel::SuggestedView> {
        let study = self.study_read();
        study
            .weaves
            .iter()
            .filter(|lw| plumbline_core::weave::is_suggested(lw))
            .enumerate()
            .map(|(index, lw)| {
                let lib_index = study
                    .weaves
                    .iter()
                    .position(|x| plumbline_core::weave::is_suggested(x) && x.weave.name == lw.weave.name);
                panel::SuggestedView {
                    index,
                    name: lw.weave.name.clone(),
                    kind: lw.weave.kind.token().to_string(),
                    notes: lw.weave.own_notes().to_string(),
                    lib_index,
                    links: lw
                        .weave
                        .links
                        .iter()
                        .map(|l| panel::SuggestedLinkView {
                            a: l.a.ref_key(),
                            a_display: l.a.display(),
                            b: l.b.ref_key(),
                            b_display: l.b.display(),
                            label: l.label.clone(),
                        })
                        .collect(),
                }
            })
            .collect()
    }
    fn verse_tokens(&self, refkey: &str) -> Option<panel::VerseTokensView> {
        let v = VRef::parse_ref_key(refkey)?;
        let verse = self.corpus.verse(&v)?;
        Some(panel::VerseTokensView {
            tokens: verse
                .tokens
                .iter()
                .map(|t| panel::TokenView { render: t.render(), added: t.has_flag(corpus::FLAG_ADDED) })
                .collect(),
        })
    }
    fn verse_body(&self, refkey: &str) -> Option<String> {
        let v = VRef::parse_ref_key(refkey)?;
        self.corpus.verse(&v).map(|verse| verse.body())
    }
    fn search(&self, query: &str) -> panel::SearchView {
        self.search_scoped(query, "all", search::SearchMatch::default().token())
    }
    fn search_scoped(&self, query: &str, scope: &str, matching: &str) -> panel::SearchView {
        let study = self.study_read();
        let scope = search::SearchScope::parse(scope).unwrap_or_default();
        let matching = search::SearchMatch::parse(matching).unwrap_or_default();
        match search::run_search_scoped(&self.corpus, &study.notes, self.search_ix(), query, &scope, matching) {
            Some(search::SearchAnswer::GoTo { book, chapter, verse }) => {
                let display = match verse {
                    Some(v) => VRef::new(book.clone(), chapter, v).display(),
                    None => VRef::new(book.clone(), chapter, 1).chapter_display_in(i18n::active()),
                };
                panel::SearchView::Goto { book, chapter: chapter as u32, verse: verse.map(u32::from), display }
            }
            Some(search::SearchAnswer::Hits { how, total, hits, counts }) => {
                let capped = total > hits.len();
                panel::SearchView::Hits {
                    how,
                    total,
                    capped,
                    counts,
                    book: search::book_query(query.trim()).map(|book| {
                        let display = VRef::new(book.clone(), 1, 1).chapter_display_in(i18n::active());
                        (book, display)
                    }),
                    hits: hits
                        .into_iter()
                        .map(|h| panel::SearchHitView {
                            verse: h.vref.ref_key(),
                            display: h.vref.display(),
                            note: h.note,
                            why: h.why,
                        })
                        .collect(),
                }
            }
            None => panel::SearchView::Hits {
                how: String::new(),
                total: 0,
                capped: false,
                hits: Vec::new(),
                counts: Default::default(),
                book: None,
            },
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_word_study_blocks_json(
    engine: *const PlumblineEngine,
    ref_key: *const c_char,
    token_index: u32,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(rk)) = (engine.as_ref(), opt_str(ref_key)) else {
            return ptr::null_mut();
        };
        let codes: Vec<String> = VRef::parse_ref_key(rk)
            .and_then(|v| e.corpus.verse(&v).and_then(|verse| verse.tokens.get(token_index as usize).cloned()))
            .map(|t| t.strongs)
            .unwrap_or_default();
        out_json(&wire::blocks_to_wire(panel::word_study(e, rk, token_index, &codes)))
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_code_study_blocks_json(
    engine: *const PlumblineEngine,
    code: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(code)) = (engine.as_ref(), opt_str(code)) else {
            return ptr::null_mut();
        };
        out_json(&wire::blocks_to_wire(panel::code_study_card(e, code)))
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_concordance_blocks_json(
    engine: *const PlumblineEngine,
    code: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(code)) = (engine.as_ref(), opt_str(code)) else {
            return ptr::null_mut();
        };
        out_json(&wire::blocks_to_wire(panel::concordance(e, code)))
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_threads_blocks_json(engine: *const PlumblineEngine) -> *mut c_char {
    guard(ptr::null_mut(), || match engine.as_ref() {
        Some(e) => out_json(&wire::blocks_to_wire(panel::threads_list(e))),
        None => ptr::null_mut(),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_thread_blocks_json(
    engine: *const PlumblineEngine,
    index: u32,
) -> *mut c_char {
    guard(ptr::null_mut(), || match engine.as_ref() {
        Some(e) => out_json(&wire::blocks_to_wire(panel::thread_detail(e, index as usize, false))),
        None => ptr::null_mut(),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_tags_blocks_json(engine: *const PlumblineEngine) -> *mut c_char {
    guard(ptr::null_mut(), || match engine.as_ref() {
        Some(e) => out_json(&wire::blocks_to_wire(panel::tags_list(e))),
        None => ptr::null_mut(),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_tag_blocks_json(engine: *const PlumblineEngine, index: u32) -> *mut c_char {
    guard(ptr::null_mut(), || match engine.as_ref() {
        Some(e) => out_json(&wire::blocks_to_wire(panel::tag_detail(e, index as usize))),
        None => ptr::null_mut(),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_weaves_blocks_json(engine: *const PlumblineEngine) -> *mut c_char {
    guard(ptr::null_mut(), || match engine.as_ref() {
        Some(e) => out_json(&wire::blocks_to_wire(panel::weaves_list(e))),
        None => ptr::null_mut(),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_suggested_blocks_json(engine: *const PlumblineEngine) -> *mut c_char {
    guard(ptr::null_mut(), || match engine.as_ref() {
        Some(e) => out_json(&wire::blocks_to_wire(panel::suggested(e))),
        None => ptr::null_mut(),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_compare_blocks_json(
    engine: *const PlumblineEngine,
    index: u32,
) -> *mut c_char {
    guard(ptr::null_mut(), || match engine.as_ref() {
        Some(e) => out_json(&wire::blocks_to_wire(panel::compare_card(e, index as usize))),
        None => ptr::null_mut(),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_search_blocks_json(
    engine: *const PlumblineEngine,
    query: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(query)) = (engine.as_ref(), opt_str(query)) else {
            return ptr::null_mut();
        };
        if query.trim().is_empty() {
            return ptr::null_mut();
        }
        out_json(&wire::blocks_to_wire(panel::search(e, query)))
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_search_blocks_scoped_json(
    engine: *const PlumblineEngine,
    query: *const c_char,
    scope: *const c_char,
    matching: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(query)) = (engine.as_ref(), opt_str(query)) else {
            return ptr::null_mut();
        };
        if query.trim().is_empty() {
            return ptr::null_mut();
        }
        let matching = opt_str(matching).unwrap_or_else(|| search::SearchMatch::default().token());
        out_json(&wire::search_blocks_to_wire(panel::search_in(e, query, opt_str(scope).unwrap_or("all"), matching)))
    })
}

const GLOSS_SAMPLE: usize = 80;

fn english_gloss(e: &PlumblineEngine, code: &str) -> Option<String> {
    let mut tally: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
    let occ = e.occ_ix_ready()?;
    for r in occ.verses(code).iter().take(GLOSS_SAMPLE) {
        if let Some(v) = e.corpus.verse(r) {
            for t in &v.tokens {
                if t.flags & corpus::FLAG_ADDED == 0 && t.strongs.iter().any(|c| c == code) {
                    let w = normalise_word(&t.word);
                    if !w.is_empty() {
                        *tally.entry(w).or_default() += 1;
                    }
                }
            }
        }
    }
    if !tally.is_empty() {
        let mut ranked: Vec<(String, u32)> = tally.into_iter().collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        return Some(ranked.swap_remove(0).0);
    }
    None
}

fn normalise_word(w: &str) -> String {
    w.trim_matches(|c: char| !c.is_alphanumeric()).to_string()
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_weave_add_link_spans(
    engine: *mut PlumblineEngine,
    name: *const c_char,
    a_ref: *const c_char,
    b_ref: *const c_char,
    a_lo: i32,
    a_hi: i32,
    b_lo: i32,
    b_hi: i32,
    added: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        };
        let (Some(name), Some(a), Some(b), Some(added)) =
            (opt_str(name), opt_str(a_ref), opt_str(b_ref), opt_str(added))
        else {
            return out_string("null or invalid argument".to_string());
        };
        let (Some(av), Some(bv)) = (VRef::parse_ref_key(a), VRef::parse_ref_key(b)) else {
            return out_string("bad ref".to_string());
        };
        let span = |lo: i32, hi: i32| -> Option<(u16, u16)> {
            if lo < 0 || hi < 0 {
                None
            } else {
                Some((lo.min(hi) as u16, lo.max(hi) as u16))
            }
        };
        let mut study = engine.study_write();
        match weave::add_link(
            &home,
            &study.weaves,
            name,
            WeaveKind::Quotation,
            canon::TOKENIZATION_VERSION,
            added,
            Link::canon_span(av, bv, "", span(a_lo, a_hi), span(b_lo, b_hi)),
        ) {
            Ok(_) => {
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_route_link_json(uri: *const c_char) -> *mut c_char {
    guard(ptr::null_mut(), || match opt_str(uri).and_then(panel::parse_link) {
        Some(link) => out_json(&wire::link_to_wire(link)),
        None => ptr::null_mut(),
    })
}

#[no_mangle]
pub extern "C" fn plumbline_config_load_json() -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (cfg, first_run) = config::load();
        out_json(&wire::config_to_wire(&cfg, first_run))
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_config_save_json(json: *const c_char) -> *mut c_char {
    guard_err(|| {
        let Some(s) = opt_str(json) else {
            return out_string("null or invalid argument".to_string());
        };
        let w: wire::WireConfigState = match serde_json::from_str(s) {
            Ok(w) => w,
            Err(e) => return out_string(format!("bad config json: {e}")),
        };
        match config::save(&wire::config_from_wire(&w)) {
            Ok(()) => ptr::null_mut(),
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_copy_text(
    engine: *const PlumblineEngine,
    ref_key: *const c_char,
    kind: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(rk), Some(kind)) = (engine.as_ref(), opt_str(ref_key), opt_str(kind)) else {
            return ptr::null_mut();
        };
        let (Some(vref), Some(kind)) = (VRef::parse_ref_key(rk), export::parse_kind(kind)) else {
            return ptr::null_mut();
        };
        match export::copy_text(&e.corpus, &vref, kind, i18n::active()) {
            Some(s) => out_string(s),
            None => ptr::null_mut(),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_copy_range_text(
    engine: *const PlumblineEngine,
    start_ref: *const c_char,
    through_ref: *const c_char,
    kind: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(sr), Some(tr), Some(kind)) =
            (engine.as_ref(), opt_str(start_ref), opt_str(through_ref), opt_str(kind))
        else {
            return ptr::null_mut();
        };
        let (Some(from), Some(through), Some(kind)) =
            (VRef::parse_ref_key(sr), VRef::parse_ref_key(tr), export::parse_kind(kind))
        else {
            return ptr::null_mut();
        };
        match export::copy_range_text(&e.corpus, &from, &through, kind, i18n::active()) {
            Some(s) => out_string(s),
            None => ptr::null_mut(),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_theme_palette_json(theme: *const c_char) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let t = opt_str(theme).and_then(theme::Theme::parse).unwrap_or(theme::Theme::Light);
        out_json(&theme::palette(t))
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_session_slot(date: *const c_char, hour: u32) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let d = opt_str(date).unwrap_or("");
        out_string(session_slot::slot_for(d, hour).token().to_string())
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_session_slot_at(
    date: *const c_char,
    minute: u32,
    sunday_service: i32,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let d = opt_str(date).unwrap_or("");
        let service = u32::try_from(sunday_service).ok();
        out_string(session_slot::slot_for_at(d, minute, service).token().to_string())
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_i18n_catalog_json(chosen: *const c_char, device: *const c_char) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let l = i18n::choose(opt_str(chosen).unwrap_or(""), opt_str(device).unwrap_or("")).lang;
        out_json(&wire::catalog_to_wire(l))
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_i18n_set_language(chosen: *const c_char, device: *const c_char) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let choice = i18n::choose(opt_str(chosen).unwrap_or(""), opt_str(device).unwrap_or(""));
        i18n::set_active(choice.lang);
        i18n::set_own(choice.own);
        out_string(choice.lang.code().to_string())
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_warm_indexes(engine: *const PlumblineEngine) -> *mut c_char {
    guard_err(|| {
        let Some(e) = engine.as_ref() else {
            return out_string("null engine".to_string());
        };
        e.search_ix();
        e.occ_ix();
        e.renderings();
        ptr::null_mut()
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_load_core_data(engine: *const PlumblineEngine) -> *mut c_char {
    guard_err(|| {
        let Some(e) = engine.as_ref() else {
            return out_string("null engine".to_string());
        };
        e.load_core_data();
        ptr::null_mut()
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_panel_guide_blocks_json(rows: *const c_char) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let rows = plumbline_core::rows::RowSet::parse(opt_str(rows).unwrap_or(""));
        out_json(&wire::blocks_to_wire(panel::guide_blocks(rows)))
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_panel_about_blocks_json(engine: *const PlumblineEngine) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let verses: Vec<panel::AboutVerse> = match engine.as_ref() {
            None => Vec::new(),
            Some(e) => panel::ABOUT_VERSES
                .iter()
                .filter_map(|r| {
                    let vref = VRef::parse_ref_key(r)?;
                    let body = e.corpus.verse(&vref)?.body();
                    Some(panel::AboutVerse { refkey: r.to_string(), display: vref.display(), body })
                })
                .collect(),
        };
        out_json(&wire::blocks_to_wire(panel::about_blocks(&verses)))
    })
}

unsafe fn parse_target(kind: *const c_char, value: *const c_char) -> Result<TagTarget, String> {
    let (Some(kind), Some(value)) = (opt_str(kind), opt_str(value)) else {
        return Err("null kind or value".to_string());
    };
    match kind {
        "verse" => VRef::parse_ref_key(value).map(TagTarget::Verse).ok_or_else(|| format!("bad ref: {value}")),
        "concept" => Ok(TagTarget::Concept(value.to_string())),
        other => Err(format!("bad target kind: {other}")),
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod measure_memo_over_the_abi {
    use super::*;
    use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
    use std::sync::Mutex;

    const KJV: &str = concat!(
        r#"{"format":"x","tokenization":"kjv1769-tok2","verses":2}"#,
        "\n",
        r#"{"b":"Gen","c":1,"t":[["","In","",[],0],["","the","",[],0],["","beginning","",["H7225"],0],["","God","",["H430"],0]],"v":1}"#,
        "\n",
        r#"{"b":"Gen","c":1,"t":[["","And","",[],0],["","the","",[],0],["","Spirit","",[],0],["","of","",[],0],["","God","",["H430"],0],["","moved",".",[],0]],"v":2}"#,
    );

    static CROSSINGS: AtomicUsize = AtomicUsize::new(0);
    static SEEN: Mutex<Vec<String>> = Mutex::new(Vec::new());
    static CHAR_W: AtomicU32 = AtomicU32::new(10);
    static SERIAL: Mutex<()> = Mutex::new(());

    extern "C" fn counting_measure(_ctx: *mut c_void, text: *const c_char) -> f32 {
        CROSSINGS.fetch_add(1, Ordering::Relaxed);
        let s = unsafe { CStr::from_ptr(text) }.to_str().unwrap_or("").to_string();
        let w = s.chars().count() as f32 * CHAR_W.load(Ordering::Relaxed) as f32;
        SEEN.lock().unwrap().push(s);
        w
    }

    fn start(char_w: u32) -> std::sync::MutexGuard<'static, ()> {
        let g = SERIAL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        CROSSINGS.store(0, Ordering::Relaxed);
        CHAR_W.store(char_w, Ordering::Relaxed);
        SEEN.lock().unwrap().clear();
        g
    }

    fn cfg(line_height: f32, space_width: f32, width: f32) -> PlumblineLayoutConfig {
        PlumblineLayoutConfig {
            width,
            line_height,
            space_width,
            verse_num_gap: 4.0,
            para_indent: 16.0,
            para_spacing: 8.0,
            verse_break: 0,
            verse_numbers: 1,
            chapter_label: 0,
        }
    }

    unsafe fn lay_out(engine: *mut PlumblineEngine, cfg: PlumblineLayoutConfig, word: &str) -> (f32, usize) {
        let before = CROSSINGS.load(Ordering::Relaxed);
        let book = CString::new("Gen").unwrap();
        let dl =
            plumbline_engine_layout_chapter(engine, book.as_ptr(), 1, cfg, Some(counting_measure), ptr::null_mut());
        assert!(!dl.is_null(), "Gen 1 must lay out");
        let json_ptr = plumbline_layout_to_json(dl);
        let json = CStr::from_ptr(json_ptr).to_str().unwrap().to_string();
        plumbline_string_free(json_ptr);
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        let w = parsed["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["text"] == word)
            .unwrap_or_else(|| panic!("no box paints {word}"))["w"]
            .as_f64()
            .unwrap() as f32;
        plumbline_layout_free(dl);
        (w, CROSSINGS.load(Ordering::Relaxed) - before)
    }

    unsafe fn open() -> *mut PlumblineEngine {
        const STRONGS: &str = "{}";
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open_from_bytes(KJV.as_ptr(), KJV.len(), STRONGS.as_ptr(), STRONGS.len(), &mut err);
        assert!(err.is_null() && !e.is_null(), "engine should open");
        e
    }

    #[test]
    fn each_distinct_run_crosses_the_abi_once_and_a_re_layout_crosses_not_at_all() {
        let _serial = start(10);
        unsafe {
            let engine = open();

            let (god, cold) = lay_out(engine, cfg(20.0, 5.0, 10_000.0), "God");
            assert_eq!(god, 30.0);
            assert_eq!(cold, 10, "one crossing per DISTINCT run, not per token");
            let seen = SEEN.lock().unwrap().clone();
            let mut once = seen.clone();
            once.sort();
            once.dedup();
            assert_eq!(once.len(), seen.len(), "a run crossed twice: {seen:?}");

            let (again, warm) = lay_out(engine, cfg(20.0, 5.0, 10_000.0), "God");
            assert_eq!(warm, 0, "a re-layout must not cross at all");
            assert_eq!(again, god);

            let (narrow, resized) = lay_out(engine, cfg(20.0, 5.0, 200.0), "God");
            assert_eq!(resized, 0, "a resize measures nothing new");
            assert_eq!(narrow, god);

            plumbline_engine_free(engine);
        }
    }

    #[test]
    fn a_text_size_change_re_measures_instead_of_reusing_the_old_widths() {
        let _serial = start(10);
        unsafe {
            let engine = open();
            let (small, _) = lay_out(engine, cfg(20.0, 5.0, 10_000.0), "God");
            assert_eq!(small, 30.0);

            CHAR_W.store(20, Ordering::Relaxed);
            let (big, crossings) = lay_out(engine, cfg(40.0, 10.0, 10_000.0), "God");
            assert_eq!(big, 60.0, "the new size's width, not the remembered one");
            assert_eq!(crossings, 10, "every run is re-measured at the new size");

            CHAR_W.store(10, Ordering::Relaxed);
            let (back, recrossed) = lay_out(engine, cfg(20.0, 5.0, 10_000.0), "God");
            assert_eq!(back, 30.0);
            assert_eq!(recrossed, 10);

            plumbline_engine_free(engine);
        }
    }
}
