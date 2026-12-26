use std::ffi::c_char;
use std::path::PathBuf;
use std::ptr;

use plumbline_core::{prayer, store, tombstone};
use serde::Serialize;

use crate::{guard, guard_err, opt_str, out_json, out_string, record_deleted, PlumblineEngine};

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WirePrayer {
    id: String,
    title: String,
    kind: &'static str,
    created: String,
    prayed_days: usize,
    prayed_today: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    last_prayed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    answered: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    answer: Option<String>,
    ongoing: bool,
    pinned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    years_ago: Option<u32>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireKind {
    id: &'static str,
    answerable: bool,
    example: &'static str,
    example_label: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub(crate) struct WirePassage {
    label: String,
    verses: Vec<String>,
}

fn passage(first: &str, to: Option<u8>) -> WirePassage {
    let (head, verse) = first.rsplit_once(':').unwrap_or((first, ""));
    let from: u8 = verse.parse().unwrap_or(1);
    WirePassage {
        label: label(first, to),
        verses: (from..=to.unwrap_or(from)).map(|v| format!("{head}:{v}")).collect(),
    }
}

fn label(first: &str, to: Option<u8>) -> String {
    match to {
        Some(to) => format!("{first}\u{2013}{to}"),
        None => first.to_string(),
    }
}

#[derive(Serialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub(crate) struct WirePrayers {
    praying: Vec<WirePrayer>,
    answered: Vec<WirePrayer>,
    kinds: Vec<WireKind>,
    confession: Vec<WirePassage>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub(crate) struct WirePrayerPace {
    windows: Vec<prayer::PrayerWindow>,
    recent: Vec<u8>,
}

fn wire(p: &prayer::Prayer, today: &str) -> WirePrayer {
    WirePrayer {
        id: p.id.clone(),
        title: p.title.clone(),
        kind: prayer::kind_of(&p.kind).id,
        created: p.created.clone(),
        prayed_days: p.prayed.len(),
        prayed_today: p.prayed.iter().any(|d| d == today),
        last_prayed: p.prayed.last().cloned(),
        answered: p.answered.clone(),
        answer: p.answer.clone(),
        ongoing: p.ongoing,
        pinned: p.pinned,
        years_ago: prayer::answered_years_ago(p, today),
    }
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_prayers_json(
    engine: *const PlumblineEngine,
    today: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let Some(e) = engine.as_ref() else { return ptr::null_mut() };
        let today = opt_str(today).unwrap_or("");
        let kinds = prayer::KINDS
            .iter()
            .map(|k| WireKind {
                id: k.id,
                answerable: k.answerable,
                example: k.example,
                example_label: label(k.example, k.example_to),
            })
            .collect();
        let confession = prayer::CONFESSION.iter().map(|(first, to)| passage(first, *to)).collect();
        let mut out = WirePrayers { kinds, confession, ..WirePrayers::default() };
        let all = e.home.as_ref().map(|h| prayer::load(h).0).unwrap_or_default();
        for lp in &all {
            let p = &lp.prayer;
            let list = if p.answered.is_some() { &mut out.answered } else { &mut out.praying };
            list.push(wire(p, today));
        }
        out.praying.reverse();
        out.praying.sort_by_key(|p| !p.pinned);
        out.answered.reverse();
        out.answered.sort_by(|a, b| b.answered.cmp(&a.answered));
        out_json(&out)
    })
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub(crate) struct WirePrayersToday {
    ids: Vec<String>,
    total: usize,
    cap: u32,
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_prayers_today_json(
    engine: *const PlumblineEngine,
    today: *const c_char,
    cap: u32,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let Some(e) = engine.as_ref() else { return ptr::null_mut() };
        let all = e.home.as_ref().map(|h| prayer::load(h).0).unwrap_or_default();
        let total = all.iter().filter(|p| p.prayer.answered.is_none()).count();
        let ids = prayer::today(&all, opt_str(today).unwrap_or(""), cap).iter().map(|p| p.id.clone()).collect();
        out_json(&WirePrayersToday { ids, total, cap })
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_prayer_pace_json(
    engine: *const PlumblineEngine,
    today: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let Some(e) = engine.as_ref() else { return ptr::null_mut() };
        let all = e.home.as_ref().map(|h| prayer::load(h).0).unwrap_or_default();
        let since = e.home.as_ref().and_then(plumbline_core::reading::since);
        let windows = opt_str(today).and_then(|t| prayer::pace(&all, t, since.as_deref())).unwrap_or_default();
        let recent = opt_str(today).and_then(|t| prayer::recent(&all, t)).unwrap_or_default();
        out_json(&WirePrayerPace { windows, recent })
    })
}

unsafe fn authoring<'a, const N: usize>(
    engine: *mut PlumblineEngine,
    args: [*const c_char; N],
) -> Result<(&'a mut PlumblineEngine, PathBuf, [&'a str; N]), *mut c_char> {
    let Some(engine) = engine.as_mut() else { return Err(out_string("null engine".into())) };
    let Some(home) = engine.home.clone() else {
        return Err(out_string("engine has no home directory (opened from bytes); cannot author".into()));
    };
    let mut out = [""; N];
    for (slot, arg) in out.iter_mut().zip(args) {
        match opt_str(arg) {
            Some(s) => *slot = s,
            None => return Err(out_string("null or invalid argument".into())),
        }
    }
    Ok((engine, home, out))
}

fn done(result: Result<(), plumbline_core::Error>) -> *mut c_char {
    match result {
        Ok(()) => ptr::null_mut(),
        Err(e) => out_string(e.to_string()),
    }
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_prayer_add(
    engine: *mut PlumblineEngine,
    title: *const c_char,
    kind: *const c_char,
    stamp: *const c_char,
) -> *mut c_char {
    guard_err(|| match authoring(engine, [title, kind, stamp]) {
        Ok((_, home, [title, kind, stamp])) => {
            done(prayer::add(&home, title, kind, &store::new_id(), stamp).map(|_| ()))
        }
        Err(e) => e,
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_prayer_edit(
    engine: *mut PlumblineEngine,
    id: *const c_char,
    title: *const c_char,
    kind: *const c_char,
    stamp: *const c_char,
) -> *mut c_char {
    guard_err(|| match authoring(engine, [id, title, kind, stamp]) {
        Ok((_, home, [id, title, kind, stamp])) => done(prayer::edit(&home, id, title, kind, stamp)),
        Err(e) => e,
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_prayer_prayed(
    engine: *mut PlumblineEngine,
    id: *const c_char,
    day: *const c_char,
) -> *mut c_char {
    guard_err(|| match authoring(engine, [id, day]) {
        Ok((_, home, [id, day])) => done(prayer::mark_prayed(&home, id, day)),
        Err(e) => e,
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_prayer_answer(
    engine: *mut PlumblineEngine,
    id: *const c_char,
    comment: *const c_char,
    day: *const c_char,
    stamp: *const c_char,
) -> *mut c_char {
    guard_err(|| match authoring(engine, [id, comment, day, stamp]) {
        Ok((_, home, [id, comment, day, stamp])) => done(prayer::answer(&home, id, Some(comment), day, stamp)),
        Err(e) => e,
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_prayer_ongoing(
    engine: *mut PlumblineEngine,
    id: *const c_char,
    stamp: *const c_char,
) -> *mut c_char {
    guard_err(|| match authoring(engine, [id, stamp]) {
        Ok((_, home, [id, stamp])) => done(prayer::set_ongoing(&home, id, stamp)),
        Err(e) => e,
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_prayer_pin(
    engine: *mut PlumblineEngine,
    id: *const c_char,
    pinned: u32,
    stamp: *const c_char,
) -> *mut c_char {
    guard_err(|| match authoring(engine, [id, stamp]) {
        Ok((_, home, [id, stamp])) => done(prayer::set_pinned(&home, id, pinned != 0, stamp)),
        Err(e) => e,
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_prayer_reopen(
    engine: *mut PlumblineEngine,
    id: *const c_char,
    stamp: *const c_char,
) -> *mut c_char {
    guard_err(|| match authoring(engine, [id, stamp]) {
        Ok((_, home, [id, stamp])) => done(prayer::reopen(&home, id, stamp)),
        Err(e) => e,
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_prayer_delete(
    engine: *mut PlumblineEngine,
    id: *const c_char,
) -> *mut c_char {
    guard_err(|| match authoring(engine, [id]) {
        Ok((engine, home, [id])) => match prayer::delete(&home, id) {
            Ok(Some(updated)) => {
                record_deleted(&engine.home, vec![tombstone::prayer(id)], &updated);
                ptr::null_mut()
            }
            Ok(None) => ptr::null_mut(),
            Err(e) => out_string(e.to_string()),
        },
        Err(e) => e,
    })
}
