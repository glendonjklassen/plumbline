use std::ffi::c_char;
use std::ptr;

use plumbline_core::devotional::{self, Devotional, Run};
use plumbline_core::i18n;
use serde::Serialize;

use crate::{guard, guard_err, opt_str, out_json, out_string, PlumblineEngine};

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireDevotionals {
    running: Vec<WireDevotionalRunning>,
    catalogue: Vec<WireBooklet>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireBooklet {
    id: String,
    name: String,
    days: u32,
    new_believer: bool,
    translated: bool,
    sections: Vec<WireSection>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireSection {
    from: u32,
    to: u32,
    title: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireDevotionalRunning {
    id: String,
    name: String,
    started: String,
    paused: bool,
    days_total: u32,
    days_done: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    today: Option<WireDevotionalToday>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireDevotionalToday {
    day: u32,
    available: bool,
    title: String,
    scripture: Vec<WireRef>,
    reflection: Vec<String>,
    activity: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    section: Option<WireSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    closing: Vec<String>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireRef {
    book: String,
    chapter: u16,
    verse: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    end: Option<u16>,
}

fn wire_refs(refs: &[devotional::ScriptureRef]) -> Vec<WireRef> {
    refs.iter().map(|r| WireRef { book: r.book.clone(), chapter: r.chapter, verse: r.verse, end: r.end }).collect()
}

fn wire_section(s: &devotional::Section) -> WireSection {
    WireSection { from: s.from, to: s.to, title: s.title.clone() }
}

pub(crate) fn booklet_name(d: &Devotional, lang: &str) -> String {
    d.text(lang).map(|t| t.name.clone()).unwrap_or_else(|| d.id.clone())
}

fn running_state(run: &Run, catalogue: &[Devotional], lang: &str, today: &str) -> Option<WireDevotionalRunning> {
    let d = catalogue.iter().find(|d| d.id == run.id)?;
    let open = devotional::next_day(run, d.days, today);
    Some(WireDevotionalRunning {
        id: run.id.clone(),
        name: booklet_name(d, lang),
        started: run.started.clone(),
        paused: run.paused,
        days_total: d.days,
        days_done: open.as_ref().map(|t| t.days_done).unwrap_or(d.days),
        today: open.and_then(|t| {
            let entry = d.entry(t.day)?;
            let text = entry.text(lang)?;
            Some(WireDevotionalToday {
                day: t.day,
                available: t.available,
                title: text.title.clone(),
                scripture: wire_refs(&entry.scripture),
                reflection: text.reflection.clone(),
                activity: text.activity.clone(),
                section: d.section(t.day).map(wire_section),
                closing: if t.day == d.days {
                    d.text(lang).map(|b| b.closing.clone()).unwrap_or_default()
                } else {
                    Vec::new()
                },
            })
        }),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_devotionals_json(
    engine: *const PlumblineEngine,
    lang: *const c_char,
    today: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let Some(e) = engine.as_ref() else { return ptr::null_mut() };
        let catalogue = e.devotionals();
        let lang = opt_str(lang).unwrap_or(devotional::BASE_LANG);
        let today = opt_str(today).unwrap_or_default();
        let runs = e.home.as_ref().map(|h| devotional::load_runs(h).0).unwrap_or_default();
        out_json(&WireDevotionals {
            running: runs.iter().filter_map(|r| running_state(r, catalogue, lang, today)).collect(),
            catalogue: catalogue
                .iter()
                .filter(|d| d.has_lang(lang))
                .map(|d| WireBooklet {
                    id: d.id.clone(),
                    name: booklet_name(d, lang),
                    days: d.days,
                    new_believer: d.new_believer,
                    translated: d.has_lang(lang),
                    sections: d.sections.iter().map(wire_section).collect(),
                })
                .collect(),
        })
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_devotional_day_json(
    engine: *const PlumblineEngine,
    id: *const c_char,
    day: u32,
    lang: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let Some(e) = engine.as_ref() else { return ptr::null_mut() };
        let Some(id) = opt_str(id) else { return ptr::null_mut() };
        let lang = opt_str(lang).unwrap_or(devotional::BASE_LANG);
        let Some(d) = e.devotionals().iter().find(|d| d.id == id) else { return ptr::null_mut() };
        let Some(entry) = d.entry(day) else { return ptr::null_mut() };
        let Some(text) = entry.text(lang) else { return ptr::null_mut() };
        out_json(&WireDevotionalToday {
            day,
            available: true,
            title: text.title.clone(),
            scripture: wire_refs(&entry.scripture),
            reflection: text.reflection.clone(),
            activity: text.activity.clone(),
            section: d.section(day).map(wire_section),
            closing: if day == d.days {
                d.text(lang).map(|b| b.closing.clone()).unwrap_or_default()
            } else {
                Vec::new()
            },
        })
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_devotional_start(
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
        if !engine.devotionals().iter().any(|d| d.id == id) {
            return out_string(format!("unknown devotional: {id}"));
        }
        if devotional::load_runs(&home).0.iter().any(|r| r.id == id) {
            return ptr::null_mut();
        }
        let lang = i18n::stamp();
        let run = Run::new(id, now, (!lang.is_empty()).then_some(lang.as_str()));
        match devotional::write_run(&home, &run) {
            Ok(()) => ptr::null_mut(),
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_devotional_stop(
    engine: *mut PlumblineEngine,
    id: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else { return out_string("null engine".into()) };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory (opened from bytes); cannot author".into());
        };
        let Some(id) = opt_str(id) else { return out_string("null or invalid argument".into()) };
        match devotional::remove_run(&home, id) {
            Ok(removed) => {
                if removed {
                    crate::record_deleted(&engine.home, vec![plumbline_core::tombstone::devotional(id)], "");
                }
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_devotional_done(
    engine: *mut PlumblineEngine,
    id: *const c_char,
    day: u32,
    today: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else { return out_string("null engine".into()) };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory (opened from bytes); cannot author".into());
        };
        let (Some(id), Some(today)) = (opt_str(id), opt_str(today)) else {
            return out_string("null or invalid argument".into());
        };
        let Some(days) = engine.devotionals().iter().find(|d| d.id == id).map(|d| d.days) else {
            return out_string(format!("unknown devotional: {id}"));
        };
        if day < 1 || day > days {
            return out_string(format!("{id} has no day {day}"));
        }
        let Some(mut run) = devotional::load_runs(&home).0.into_iter().find(|r| r.id == id) else {
            return out_string(format!("no running devotional: {id}"));
        };
        if !devotional::mark_done(&mut run, day, today) {
            return ptr::null_mut();
        }
        match devotional::write_run(&home, &run) {
            Ok(()) => ptr::null_mut(),
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_devotional_set_paused(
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
        let Some(mut run) = devotional::load_runs(&home).0.into_iter().find(|r| r.id == id) else {
            return out_string(format!("no running devotional: {id}"));
        };
        if run.paused == paused {
            return ptr::null_mut();
        }
        run.paused = paused;
        match devotional::write_run(&home, &run) {
            Ok(()) => ptr::null_mut(),
            Err(e) => out_string(e.to_string()),
        }
    })
}
