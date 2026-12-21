use std::ffi::c_char;
use std::ptr;

use plumbline_core::memory;
use plumbline_core::VRef;
use serde::Serialize;

use crate::{guard, opt_str, out_json, wire, PlumblineEngine};

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireMemoryRun {
    #[serde(rename = "ref")]
    reference: String,
    label: String,
    total: u32,
    learned: u32,
    due: Vec<String>,
    fresh: Vec<String>,
    all: Vec<String>,
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_memory_run_json(
    engine: *const PlumblineEngine,
    verse_ref: *const c_char,
    now: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(vref), Some(now)) =
            (engine.as_ref(), opt_str(verse_ref).and_then(VRef::parse_ref_key), opt_str(now))
        else {
            return ptr::null_mut();
        };
        let cards = e.home.as_ref().map(|h| memory::load_cards(h).0).unwrap_or_default();
        let Some(run) = memory::passage::Deck::new(&cards).run(&vref, now) else { return ptr::null_mut() };
        let keys = |refs: &[VRef]| -> Vec<String> {
            refs.iter().filter(|r| e.corpus.verse(r).is_some()).map(VRef::ref_key).collect()
        };
        out_json(&WireMemoryRun {
            reference: run.head.ref_key(),
            total: run.verses.len() as u32,
            learned: run.learned,
            due: keys(&run.due),
            fresh: keys(&run.fresh),
            all: keys(&run.verses),
            label: run.label,
        })
    })
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub(crate) struct WireMemoryNext {
    again: u32,
    hard: u32,
    good: u32,
    easy: u32,
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_memory_next_json(
    engine: *const PlumblineEngine,
    verse_ref: *const c_char,
    now: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(vref), Some(now)) =
            (engine.as_ref(), opt_str(verse_ref).and_then(VRef::parse_ref_key), opt_str(now))
        else {
            return ptr::null_mut();
        };
        let cards = e.home.as_ref().map(|h| memory::load_cards(h).0).unwrap_or_default();
        let card = memory::passage::spread(&cards)
            .remove(&vref)
            .unwrap_or_else(|| memory::Card::new(vref, plumbline_core::canon::TOKENIZATION_VERSION, now));
        let [again, hard, good, easy] = memory::next_intervals(&card, now);
        out_json(&WireMemoryNext { again, hard, good, easy })
    })
}

pub(crate) fn passage_context(e: &PlumblineEngine, vref: &VRef) -> (Option<String>, Option<wire::WireMemoryLeadIn>) {
    let cards = e.home.as_ref().map(|h| memory::load_cards(h).0).unwrap_or_default();
    let deck = memory::passage::Deck::new(&cards);
    let Some(slot) = deck.slots().iter().find(|s| s.verses.len() > 1 && s.verses.contains(vref)) else {
        return (None, None);
    };
    let at = slot.verses.iter().position(|v| v == vref).unwrap_or(0);
    let lead_in = slot.verses[..at].iter().rev().find_map(|v| {
        e.corpus.verse(v).map(|verse| wire::WireMemoryLeadIn { reference: v.ref_key(), text: verse.body() })
    });
    (Some(slot.label.clone()), lead_in)
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireMemoryToday {
    refs: Vec<String>,
    due_total: u32,
    reviewed_today: u32,
    cap: u32,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub(crate) struct WireMemoryPace {
    windows: Vec<memory::MemoryWindow>,
    recent: Vec<u8>,
    known: u32,
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_memory_pace_json(
    engine: *const PlumblineEngine,
    now: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(now)) = (engine.as_ref(), opt_str(now)) else {
            return ptr::null_mut();
        };
        let cards = e.home.as_ref().map(|h| memory::load_cards(h).0).unwrap_or_default();
        let since = e.home.as_ref().and_then(plumbline_core::reading::since);
        out_json(&WireMemoryPace {
            windows: memory::pace(&cards, now, since.as_deref()).unwrap_or_default(),
            recent: memory::recent(&cards, now).unwrap_or_default(),
            known: memory::known(&cards),
        })
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_memory_today_json(
    engine: *const PlumblineEngine,
    now: *const c_char,
    cap: u32,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(now)) = (engine.as_ref(), opt_str(now)) else {
            return ptr::null_mut();
        };
        let cards = e.home.as_ref().map(|h| memory::load_cards(h).0).unwrap_or_default();
        let q = memory::today_queue(&cards, now, cap);
        out_json(&WireMemoryToday {
            refs: q.refs.iter().map(VRef::ref_key).collect(),
            due_total: q.due_total as u32,
            reviewed_today: q.reviewed_today as u32,
            cap: q.cap,
        })
    })
}
