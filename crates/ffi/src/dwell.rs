use std::ffi::c_char;
use std::ptr;

use plumbline_core::{canon, config, reading};

use crate::{guard, opt_str, out_json, wire, PlumblineEngine};

pub(crate) fn reader_rate() -> f32 {
    reading::words_per_minute(config::load().0.reading_words_per_minute)
}

#[no_mangle]
pub extern "C" fn plumbline_reading_spec_json() -> *mut c_char {
    guard(ptr::null_mut(), || out_json(&reading::spec(reader_rate())))
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_reading_tick_json(
    engine: *mut PlumblineEngine,
    book: *const c_char,
    chapter: u32,
    reached: u32,
    step_seconds: f32,
    interacted: bool,
    now: *const c_char,
    first: u32,
    through_chapter: u32,
    through_verse: u32,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(now)) = (engine.as_mut(), opt_str(now)) else {
            return ptr::null_mut();
        };
        let target =
            opt_str(book).filter(|b| canon::book_by_id(b).is_some()).map(|b| (b, chapter.min(u16::MAX as u32) as u16));
        let reached = reached.min(u16::MAX as u32) as u16;
        let first = if first > reached as u32 { 0 } else { first as u16 };
        let narrow = |n: u32| n.min(u16::MAX as u32) as u16;
        let screen = target.map_or_else(Vec::new, |(book, chapter)| {
            reading::screen(
                &e.corpus,
                book,
                chapter,
                first,
                reached,
                narrow(through_chapter),
                narrow(through_verse),
                reader_rate(),
            )
        });
        let Ok(mut tracker) = e.dwell.lock() else { return ptr::null_mut() };
        let Some(report) = tracker.tick_screen(target.map(|(book, _)| book), &screen, interacted, step_seconds) else {
            return ptr::null_mut();
        };
        drop(tracker);

        let Some(home) = e.home.clone() else { return ptr::null_mut() };
        let _ = reading::ensure_since(&home, now);
        let words = e.reading_words.get_or_init(|| reading::ChapterWords::build(&e.corpus));
        let rate = reader_rate();
        match reading::record_spans(&home, &e.corpus, words, &report.book, report.chapter, &report.spans, now, rate) {
            Ok(recorded) => {
                if recorded.completed {
                    if let Ok(mut tracker) = e.dwell.lock() {
                        tracker.finish(&recorded.book, recorded.chapter);
                    }
                    e.note_read(&recorded.book, recorded.chapter, &reading::day_of(now), recorded.first_pass);
                }
                out_json(&wire::WireReadingRecorded { recorded })
            }
            Err(_) => ptr::null_mut(),
        }
    })
}
