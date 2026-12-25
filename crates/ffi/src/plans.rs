use std::ffi::c_char;
use std::ptr;

use plumbline_core::plan::{self, Plan};
use plumbline_core::reading::{self, ChapterWords};
use plumbline_core::{canon, i18n, store};
use serde::Serialize;

use crate::{guard, guard_err, opt_str, out_json, out_string, PlumblineEngine};

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WirePlans {
    running: Vec<WireRunning>,
    builtins: Vec<WireBuiltin>,
    parts: Vec<WirePart>,
    icons: Vec<&'static str>,
    colors: Vec<&'static str>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WirePart {
    id: String,
    name: String,
    books: Vec<&'static str>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireRunning {
    id: String,
    kind: plan::Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    class: Option<String>,
    started: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    name: Option<String>,
    named: bool,
    times_finished: u32,
    paused: bool,
    icon: &'static str,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    tag: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    held: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    done_today: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    today: Option<WireToday>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    schedule_progress: Option<[u32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    sweep_progress: Option<[u32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    swept: Option<std::collections::BTreeMap<String, Vec<u16>>>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireToday {
    day: u32,
    chapters: Vec<WireDayChapter>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireDayChapter {
    book: String,
    chapter: u16,
    display: String,
    read: bool,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireBuiltin {
    id: String,
    name_key: String,
    class: String,
    kind: plan::Kind,
    icon: &'static str,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    retired: bool,
}

fn chapter_read(plan: &Plan, store: &reading::Store, book: &str, chapter: u16, after: Option<&str>) -> bool {
    plan::read_after(plan, last_read_day(store, book, chapter).as_deref(), after)
}

fn last_read_day(store: &reading::Store, book: &str, chapter: u16) -> Option<String> {
    store.get(book)?.iter().find(|r| r.chapter == chapter)?.last_read.clone()
}

fn schedule_of(plan: &Plan, words: &ChapterWords, home: Option<&std::path::Path>) -> Vec<Vec<(String, u16)>> {
    match (&plan.generator, &plan.table) {
        (Some(g), _) => plan::schedule(&plan::scope_chapters(&g.scope, words), words, g.days),
        (None, Some(id)) => {
            let Some(t) = home.and_then(|h| plan::load_table(h, id)) else { return Vec::new() };
            plan::table_schedule(&t, words)
        }
        (None, None) => Vec::new(),
    }
}

fn readable(e: &PlumblineEngine, generator: Option<&plan::Generator>, table: Option<&str>) -> bool {
    if e.own.is_none() || e.corpus.holds_every_book() {
        return true;
    }
    let loaded = table.and_then(|id| e.home.as_ref().and_then(|h| plan::load_table(h, id)));
    plan::readable(generator, loaded.as_ref(), &|b| e.corpus.has_book(b))
}

fn plan_readable(e: &PlumblineEngine, p: &Plan) -> bool {
    readable(e, p.generator.as_ref(), p.table.as_deref())
}

fn running_state(
    plan: &Plan,
    words: &ChapterWords,
    store: &reading::Store,
    home: Option<&std::path::Path>,
    today_day: &str,
    held: bool,
) -> WireRunning {
    let mut w = WireRunning {
        id: plan.id.clone(),
        kind: plan.kind,
        class: plan.class.clone(),
        started: plan.started.clone(),
        name: plan
            .name
            .clone()
            .or_else(|| plan.generator.as_ref().and_then(|g| plan::custom_name(g, words, i18n::active()))),
        named: plan.name.is_some(),
        times_finished: plan.finished,
        paused: plan.paused,
        icon: plan::effective_icon(plan),
        color: plan.color.clone(),
        tag: plan.tag.clone(),
        held,
        done_today: None,
        today: None,
        schedule_progress: None,
        sweep_progress: None,
        swept: None,
    };
    match plan.kind {
        plan::Kind::Schedule if held => {}
        plan::Kind::Schedule => {
            let sched = schedule_of(plan, words, home);
            let is_read = |b: &str, c: u16, after: Option<&str>| chapter_read(plan, store, b, c, after);
            let today = plan::next_day(plan, &sched, is_read);
            let earlier = plan::earlier_namings(&sched);
            let days_total = sched.len() as u32;
            let days_done = today.as_ref().map_or(days_total, |t| t.days_done);
            w.schedule_progress = Some([days_done, days_total]);
            w.done_today = Some(plan::done_today(plan, today.as_ref().map(|t| t.day), today_day));
            w.today = today.map(|t| WireToday {
                day: t.day,
                chapters: t
                    .chapters
                    .iter()
                    .zip(plan::day_reads(plan, &sched, &earlier, t.day, &is_read))
                    .map(|((b, c), read)| WireDayChapter {
                        book: b.clone(),
                        chapter: *c,
                        display: i18n::t(
                            i18n::active(),
                            "ref.chapter",
                            &[("book", &i18n::book_name(i18n::active(), b)), ("chapter", &c.to_string())],
                        ),
                        read,
                    })
                    .collect(),
            });
        }
        plan::Kind::ConceptStudy => {
            let (swept, total) = plan::sweep_progress(plan, canon_chapter_total(words));
            w.sweep_progress = Some([swept as u32, total as u32]);
            w.swept = Some(plan.swept.clone());
        }
    }
    w
}

fn canon_chapter_total(words: &ChapterWords) -> usize {
    canon::book_ids().map(|b| words.chapters(b) as usize).sum()
}

impl PlumblineEngine {
    pub(crate) fn note_read(&self, book: &str, chapter: u16, date: &str, first_pass: bool) {
        let Some(home) = self.home.as_ref() else { return };
        let words = self.reading_words();
        let store = reading::load(home).0;
        for mut p in plan::load_plans(home).0 {
            if !matches!(p.kind, plan::Kind::Schedule) || (!first_pass && p.count_from.is_none()) {
                continue;
            }
            if !plan_readable(self, &p) {
                continue;
            }
            let sched = schedule_of(&p, words, Some(home));
            let counted = p.clone();
            let is_read = |b: &str, c: u16, after: Option<&str>| chapter_read(&counted, &store, b, c, after);
            if plan::note_first_read(&mut p, &sched, book, chapter, is_read, date) {
                let _ = plan::write_plan(home, &p);
            }
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_plans_json(
    engine: *const PlumblineEngine,
    now: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let Some(e) = engine.as_ref() else { return ptr::null_mut() };
        let plans = e.home.as_ref().map(|h| plan::load_plans(h).0).unwrap_or_default();
        let words = e.reading_words();
        let store = e.home.as_ref().map(|h| reading::load(h).0).unwrap_or_default();
        let home = e.home.as_deref();
        let today = opt_str(now).map(reading::day_of).unwrap_or_default();
        let running =
            plans.iter().map(|p| running_state(p, words, &store, home, &today, !plan_readable(e, p))).collect();
        let builtins = plan::builtins()
            .into_iter()
            .filter(|b| b.table.is_none_or(|id| home.is_some_and(|h| plan::load_table(h, id).is_some())))
            .filter(|b| b.retired || readable(e, b.generator.as_ref(), b.table))
            .map(|b| WireBuiltin {
                id: b.id.to_string(),
                name_key: b.name_key.to_string(),
                class: b.class.to_string(),
                kind: b.kind,
                icon: b.icon,
                retired: b.retired,
            })
            .collect();
        let parts = reading::sections(words, &store)
            .into_iter()
            .filter(|sec| sec.id != "bible")
            .map(|sec| WirePart { id: sec.id.to_string(), name: sec.name, books: sec.books })
            .collect();
        out_json(&WirePlans { running, builtins, parts, icons: plan::ICONS.to_vec(), colors: plan::COLORS.to_vec() })
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_plan_start(
    engine: *mut PlumblineEngine,
    id: *const c_char,
    now: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else { return out_string("null engine".into()) };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory (opened from bytes); cannot author".into());
        };
        let (Some(id), Some(now)) = (opt_str(id), opt_str(now)) else {
            return out_string("null or invalid argument".into());
        };
        let Some(b) = plan::builtins().into_iter().find(|b| b.id == id) else {
            return out_string(format!("unknown plan: {id}"));
        };
        if let Some(table) = b.table {
            if plan::load_table(&home, table).is_none() {
                return out_string(format!("plan table missing: {table}"));
            }
        }
        if !readable(engine, b.generator.as_ref(), b.table) {
            return out_string(i18n::t(i18n::active(), "own.planNeedsBooks", &[]));
        }
        let existing = plan::load_plans(&home).0;
        if let Some(conflict) = plan::class_conflict(&existing, b.class) {
            if conflict.id != b.id {
                if let Err(e) = plan::remove_plan(&home, &conflict.id) {
                    return out_string(e.to_string());
                }
            }
        }
        let mut started = plan::Plan {
            format: plan::FORMAT.to_string(),
            id: b.id.to_string(),
            kind: b.kind,
            class: Some(b.class.to_string()),
            generator: b.generator,
            table: b.table.map(str::to_string),
            started: now.to_string(),
            lang: lang_stamp(),
            done: Vec::new(),
            done_on: Default::default(),
            tag: None,
            swept: Default::default(),
            paused: false,
            icon: None,
            color: None,
            name: None,
            count_from: None,
            finished: 0,
            extra: Default::default(),
        };
        count_from_today_if_read_or_read_again(engine, &home, &mut started, now);
        match plan::write_plan(&home, &started) {
            Ok(()) => ptr::null_mut(),
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_plan_start_custom(
    engine: *mut PlumblineEngine,
    spans: *const c_char,
    days: u32,
    now: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let Some(engine) = engine.as_mut() else { return out_string("!null engine".into()) };
        let Some(home) = engine.home.clone() else {
            return out_string("!engine has no home directory (opened from bytes); cannot author".into());
        };
        let (Some(spans), Some(now)) = (opt_str(spans), opt_str(now)) else {
            return out_string("!null or invalid argument".into());
        };
        let Ok(spans) = serde_json::from_str::<Vec<plan::Span>>(spans) else {
            return out_string("!spans must be a JSON array of [book, first, last]".into());
        };
        let words = engine.reading_words();
        let mut created = match plan::custom(spans, days, words, now, lang_stamp()) {
            Ok(p) => p,
            Err(e) => return out_string(format!("!{e}")),
        };
        count_from_today_if_read_or_read_again(engine, &home, &mut created, now);
        match plan::write_plan(&home, &created) {
            Ok(()) => out_string(created.id),
            Err(e) => out_string(format!("!{e}")),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_concept_study_start(
    engine: *mut PlumblineEngine,
    tag: *const c_char,
    now: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let Some(engine) = engine.as_mut() else { return out_string("!null engine".into()) };
        let Some(home) = engine.home.clone() else {
            return out_string("!engine has no home directory (opened from bytes); cannot author".into());
        };
        let (Some(tag), Some(now)) = (opt_str(tag), opt_str(now)) else {
            return out_string("!null or invalid argument".into());
        };
        if tag.trim().is_empty() {
            return out_string("!a concept study needs a tag to file under".into());
        }
        let id = format!("run-{}", store::slug(tag, "run"));
        if let Some(found) = plan::load_plans(&home).0.into_iter().find(|p| p.id == id) {
            return out_string(found.id);
        }
        let run = plan::Plan {
            format: plan::FORMAT.to_string(),
            id: id.clone(),
            kind: plan::Kind::ConceptStudy,
            class: None,
            generator: None,
            table: None,
            started: now.to_string(),
            lang: lang_stamp(),
            done: Vec::new(),
            done_on: Default::default(),
            tag: Some(tag.trim().to_string()),
            swept: Default::default(),
            paused: false,
            icon: None,
            color: None,
            name: None,
            count_from: None,
            finished: 0,
            extra: Default::default(),
        };
        match plan::write_plan(&home, &run) {
            Ok(()) => out_string(id),
            Err(e) => out_string(format!("!{e}")),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_concept_study_sweep(
    engine: *mut PlumblineEngine,
    id: *const c_char,
    book: *const c_char,
    chapter: u32,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else { return out_string("null engine".into()) };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory (opened from bytes); cannot author".into());
        };
        let (Some(id), Some(book)) = (opt_str(id), opt_str(book)) else {
            return out_string("null or invalid argument".into());
        };
        if canon::book_by_id(book).is_none() {
            return out_string(format!("unknown book: {book}"));
        }
        let Some(mut run) = plan::load_plans(&home).0.into_iter().find(|p| p.id == id) else {
            return ptr::null_mut();
        };
        if run.kind != plan::Kind::ConceptStudy {
            return ptr::null_mut();
        }
        if plan::sweep(&mut run, book, chapter as u16) {
            if let Err(e) = plan::write_plan(&home, &run) {
                return out_string(e.to_string());
            }
        }
        ptr::null_mut()
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_plan_stop(engine: *mut PlumblineEngine, id: *const c_char) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else { return out_string("null engine".into()) };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory (opened from bytes); cannot author".into());
        };
        let Some(id) = opt_str(id) else { return out_string("null or invalid argument".into()) };
        match plan::remove_plan(&home, id) {
            Ok(removed) => {
                if removed {
                    crate::record_deleted(&engine.home, vec![plumbline_core::tombstone::plan(id)], "");
                }
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_plan_set_paused(
    engine: *mut PlumblineEngine,
    id: *const c_char,
    paused: bool,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else { return out_string("null engine".into()) };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory (opened from bytes); cannot author".into());
        };
        let Some(id) = opt_str(id) else { return out_string("null or invalid argument".into()) };
        let Some(mut found) = plan::load_plans(&home).0.into_iter().find(|p| p.id == id) else {
            return out_string(format!("no running plan: {id}"));
        };
        if found.paused == paused {
            return ptr::null_mut();
        }
        found.paused = paused;
        match plan::write_plan(&home, &found) {
            Ok(()) => ptr::null_mut(),
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_plan_set_appearance(
    engine: *mut PlumblineEngine,
    id: *const c_char,
    icon: *const c_char,
    color: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else { return out_string("null engine".into()) };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory (opened from bytes); cannot author".into());
        };
        let Some(id) = opt_str(id) else { return out_string("null or invalid argument".into()) };
        let Some(mut found) = plan::load_plans(&home).0.into_iter().find(|p| p.id == id) else {
            return out_string(format!("no running plan: {id}"));
        };
        if let Err(e) = plan::set_appearance(&mut found, opt_str(icon), opt_str(color)) {
            return out_string(e.to_string());
        }
        match plan::write_plan(&home, &found) {
            Ok(()) => ptr::null_mut(),
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_plan_set_name(
    engine: *mut PlumblineEngine,
    id: *const c_char,
    name: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else { return out_string("null engine".into()) };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory (opened from bytes); cannot author".into());
        };
        let Some(id) = opt_str(id) else { return out_string("null or invalid argument".into()) };
        let Some(mut found) = plan::load_plans(&home).0.into_iter().find(|p| p.id == id) else {
            return out_string(format!("no running plan: {id}"));
        };
        plan::set_name(&mut found, opt_str(name));
        match plan::write_plan(&home, &found) {
            Ok(()) => ptr::null_mut(),
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_plan_restart(
    engine: *mut PlumblineEngine,
    id: *const c_char,
    now: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else { return out_string("null engine".into()) };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory (opened from bytes); cannot author".into());
        };
        let (Some(id), Some(now)) = (opt_str(id), opt_str(now)) else {
            return out_string("null or invalid argument".into());
        };
        let Some(mut found) = plan::load_plans(&home).0.into_iter().find(|p| p.id == id) else {
            return out_string(format!("no running plan: {id}"));
        };
        if found.kind != plan::Kind::Schedule {
            return out_string(format!("not a schedule: {id}"));
        }
        let was_finished = every_day_done(engine, &home, &found);
        plan::restart(&mut found, now, &reading::day_of(now), was_finished);
        match plan::write_plan(&home, &found) {
            Ok(()) => ptr::null_mut(),
            Err(e) => out_string(e.to_string()),
        }
    })
}

fn every_day_done(engine: &PlumblineEngine, home: &std::path::Path, p: &Plan) -> bool {
    if !plan_readable(engine, p) {
        return false;
    }
    let sched = schedule_of(p, engine.reading_words(), Some(home));
    let store = reading::load(home).0;
    !sched.is_empty() && plan::next_day(p, &sched, |b, c, after| chapter_read(p, &store, b, c, after)).is_none()
}

fn reads_a_chapter_again(engine: &PlumblineEngine, home: &std::path::Path, p: &Plan) -> bool {
    plan::names_a_chapter_again(&schedule_of(p, engine.reading_words(), Some(home)))
}

fn count_from_today_if_read_or_read_again(engine: &PlumblineEngine, home: &std::path::Path, p: &mut Plan, now: &str) {
    if reads_a_chapter_again(engine, home, p) || every_day_done(engine, home, p) {
        p.count_from = Some(reading::day_of(now));
    }
}

fn lang_stamp() -> Option<String> {
    let code = i18n::stamp();
    (!code.is_empty()).then_some(code)
}
