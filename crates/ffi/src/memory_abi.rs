use super::*;

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_memory_grade(
    engine: *mut PlumblineEngine,
    verse_ref: *const c_char,
    grade: *const c_char,
    now: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        };
        let (Some(vr), Some(grade_s), Some(now)) = (opt_str(verse_ref), opt_str(grade), opt_str(now)) else {
            return out_string("null or invalid argument".to_string());
        };
        let Some(vref) = VRef::parse_ref_key(vr) else {
            return out_string("bad ref".to_string());
        };
        let Some(g) = memory::Grade::parse(grade_s) else {
            return out_string(format!("unknown grade: {grade_s}"));
        };
        let (cards, _) = memory::load_cards(&home);
        match memory::grade_verse(&home, &cards, &vref, canon::TOKENIZATION_VERSION, g, now) {
            Ok(_) => ptr::null_mut(),
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_memory_add(
    engine: *mut PlumblineEngine,
    verse_ref: *const c_char,
    now: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory; cannot author".to_string());
        };
        let (Some(vr), Some(now)) = (opt_str(verse_ref), opt_str(now)) else {
            return out_string("null or invalid argument".to_string());
        };
        let Some(vref) = VRef::parse_ref_key(vr) else {
            return out_string("bad ref".to_string());
        };
        let (cards, _) = memory::load_cards(&home);
        if cards.contains_key(&vref) {
            return ptr::null_mut();
        }
        if !engine.has_text(&vref) {
            if let Some(why) = engine.own_note(&vref) {
                return out_string(why);
            }
        }
        let card = memory::Card::new(vref, canon::TOKENIZATION_VERSION, now);
        match memory::write_card(&home, &card) {
            Ok(()) => ptr::null_mut(),
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_memory_add_passage(
    engine: *mut PlumblineEngine,
    start_ref: *const c_char,
    through_ref: *const c_char,
    now: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory; cannot author".to_string());
        };
        let (Some(sr), Some(tr), Some(now)) = (opt_str(start_ref), opt_str(through_ref), opt_str(now)) else {
            return out_string("null or invalid argument".to_string());
        };
        let (Some(start), Some(through)) = (VRef::parse_ref_key(sr), VRef::parse_ref_key(tr)) else {
            return out_string("bad ref".to_string());
        };
        if engine.corpus.verse(&start).is_none() || engine.corpus.verse(&through).is_none() {
            return out_string("no such verse".to_string());
        }
        let (cards, _) = memory::load_cards(&home);
        match memory::passage::add(&home, &cards, &start, &through, canon::TOKENIZATION_VERSION, now) {
            Ok(()) => ptr::null_mut(),
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_memory_remove(
    engine: *mut PlumblineEngine,
    verse_ref: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = engine.as_mut() else {
            return out_string("null engine".to_string());
        };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory; cannot author".to_string());
        };
        let Some(vref) = opt_str(verse_ref).and_then(VRef::parse_ref_key) else {
            return out_string("bad ref".to_string());
        };
        let (cards, _) = memory::load_cards(&home);
        let plan = memory::passage::removal(&cards, &vref);
        let mut keys = Vec::new();
        let mut failed = None;
        for v in &plan.delete {
            match memory::remove_card(&home, v) {
                Ok(()) => keys.push(tombstone::card(&file_name_of(&memory::card_file(&home, v)))),
                Err(e) => {
                    failed = Some(e.to_string());
                    break;
                }
            }
        }
        if let (None, Some(card)) = (&failed, &plan.rewrite) {
            failed = memory::write_card(&home, card).err().map(|e| e.to_string());
        }
        record_deleted(&engine.home, keys, "");
        failed.map_or(ptr::null_mut(), out_string)
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_memory_card_json(
    engine: *const PlumblineEngine,
    verse_ref: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(vref)) = (engine.as_ref(), opt_str(verse_ref).and_then(VRef::parse_ref_key)) else {
            return ptr::null_mut();
        };
        let Some(home) = e.home.as_ref() else { return ptr::null_mut() };
        let (cards, _) = memory::load_cards(home);
        match cards.get(&vref) {
            Some(c) => out_json(&wire::memory_card_to_wire(c)),
            None => ptr::null_mut(),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_memory_due_json(
    engine: *const PlumblineEngine,
    now: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(now)) = (engine.as_ref(), opt_str(now)) else {
            return ptr::null_mut();
        };
        let cards = e.home.as_ref().map(|h| memory::load_cards(h).0).unwrap_or_default();
        let refs = memory::due_queue(&cards, now).iter().map(VRef::ref_key).collect();
        out_json(&wire::WireMemoryDue { refs })
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_memory_coverage_json(
    engine: *const PlumblineEngine,
    now: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(now)) = (engine.as_ref(), opt_str(now)) else {
            return ptr::null_mut();
        };
        let cards = e.home.as_ref().map(|h| memory::load_cards(h).0).unwrap_or_default();
        out_json(&wire::WireMemoryCoverage {
            verses: memory::coverage(&cards, now),
            cards: memory::card_list(&cards, now)
                .into_iter()
                .map(|card| wire::WireMemoryRow {
                    opening: VRef::parse_ref_key(&card.ref_key)
                        .and_then(|v| e.corpus.verse(&v).map(|verse| wire::opening_words(&verse.body())))
                        .unwrap_or_default(),
                    card,
                })
                .collect(),
            sections: memory::coverage_by_section(&cards),
            log: memory::review_log(&cards, now),
        })
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_memory_activity_json(engine: *const PlumblineEngine) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let Some(e) = engine.as_ref() else { return ptr::null_mut() };
        let cards = e.home.as_ref().map(|h| memory::load_cards(h).0).unwrap_or_default();
        out_json(&wire::WireMemoryActivity { days: memory::activity_by_day(&cards) })
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_memory_drill_json(
    engine: *const PlumblineEngine,
    verse_ref: *const c_char,
    level: u32,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(vref)) = (engine.as_ref(), opt_str(verse_ref).and_then(VRef::parse_ref_key)) else {
            return ptr::null_mut();
        };
        let Some(text) = e.corpus.verse(&vref).map(|v| v.body()) else { return ptr::null_mut() };
        let (passage, lead_in) = memory_today::passage_context(e, &vref);
        let level = level.min(u8::MAX as u32) as u8;
        out_json(&wire::WireMemoryDrill {
            reference: vref.ref_key(),
            label: vref.ref_key(),
            verses: 1,
            passage,
            lead_in,
            first_letters: memory::first_letters(&text),
            blanked: memory::blank_out(&text, level),
            text,
            level,
            max_level: memory::MAX_BLANK_LEVEL,
        })
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_memory_score_json(
    engine: *const PlumblineEngine,
    verse_ref: *const c_char,
    typed: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(vref), Some(typed)) =
            (engine.as_ref(), opt_str(verse_ref).and_then(VRef::parse_ref_key), opt_str(typed))
        else {
            return ptr::null_mut();
        };
        let Some(actual) = e.corpus.verse(&vref).map(|v| v.body()) else { return ptr::null_mut() };
        out_json(&memory::score_recall(typed, &actual))
    })
}
