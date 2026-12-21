use std::ffi::c_char;
use std::ptr;

use plumbline_core::{memory, prayer, reading, standing};
use serde::Serialize;

use crate::{guard, opt_str, out_json, PlumblineEngine};

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub(crate) struct WireActivity {
    windows: Vec<standing::Activity>,
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_activity_json(
    engine: *const PlumblineEngine,
    today: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(today)) = (engine.as_ref(), opt_str(today)) else {
            return ptr::null_mut();
        };
        let home = e.home.as_ref();
        let since = home.and_then(reading::since);
        let reads = home
            .and_then(|h| reading::pace(&reading::ledger(h, e.reading_words()), today, since.as_deref()))
            .map(|p| p.windows)
            .unwrap_or_default();
        let cards = home.map(|h| memory::load_cards(h).0).unwrap_or_default();
        let mems = memory::pace(&cards, today, since.as_deref()).unwrap_or_default();
        let prayers = home.map(|h| prayer::load(h).0).unwrap_or_default();
        let prays = prayer::pace(&prayers, today, since.as_deref()).unwrap_or_default();
        out_json(&WireActivity { windows: standing::activity(&reads, &mems, &prays, memory::known(&cards)) })
    })
}
