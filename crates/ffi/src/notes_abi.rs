use std::ffi::c_char;
use std::ptr;

use plumbline_core::{store, tombstone, usernote, VRef};

use crate::{guard, guard_err, load_study, opt_str, out_json, out_string, record_deleted, wire, PlumblineEngine};

fn wire_note(ln: &usernote::LoadedNote) -> wire::WireUserNote {
    wire::WireUserNote {
        id: ln.note.id.clone(),
        verse: ln.note.vref.ref_key(),
        display: ln.note.vref.display(),
        text: ln.note.text.clone(),
        created: ln.note.created.clone(),
        updated: ln.note.updated.clone(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_user_notes_json(engine: *const PlumblineEngine) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let Some(e) = (unsafe { engine.as_ref() }) else { return ptr::null_mut() };
        let study = e.study_read();
        out_json(&wire::WireUserNotes { notes: study.user_notes.iter().map(wire_note).collect() })
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_user_note_json(
    engine: *const PlumblineEngine,
    id: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(id)) = (unsafe { engine.as_ref() }, unsafe { opt_str(id) }) else {
            return ptr::null_mut();
        };
        match e.study_read().user_notes.iter().find(|n| n.note.id == id) {
            Some(ln) => out_json(&wire_note(ln)),
            None => ptr::null_mut(),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_user_note_add(
    engine: *mut PlumblineEngine,
    ref_key: *const c_char,
    text: *const c_char,
    stamp: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = (unsafe { engine.as_mut() }) else { return out_string("null engine".to_string()) };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        };
        let args = unsafe { (opt_str(ref_key), opt_str(text), opt_str(stamp)) };
        let (Some(rk), Some(text), Some(stamp)) = args else {
            return out_string("null or invalid argument".to_string());
        };
        let Some(v) = VRef::parse_ref_key(rk) else { return out_string(format!("bad ref: {rk}")) };
        let mut study = engine.study_write();
        match usernote::add_note(&home, &v, text, &store::new_id(), stamp) {
            Ok(_) => {
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_user_note_edit(
    engine: *mut PlumblineEngine,
    id: *const c_char,
    text: *const c_char,
    stamp: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = (unsafe { engine.as_mut() }) else { return out_string("null engine".to_string()) };
        let Some(home) = engine.home.clone() else {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        };
        let args = unsafe { (opt_str(id), opt_str(text), opt_str(stamp)) };
        let (Some(id), Some(text), Some(stamp)) = args else {
            return out_string("null or invalid argument".to_string());
        };
        let mut study = engine.study_write();
        let prior = study.user_notes.iter().find(|n| n.note.id == id).map(|n| n.note.updated.clone());
        match usernote::edit_note(&home, &study.user_notes, id, text, stamp) {
            Ok(written) => {
                if written.is_none() {
                    let after = prior.unwrap_or_default().max(stamp.to_string());
                    record_deleted(&engine.home, vec![tombstone::note(id)], &after);
                }
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_user_note_delete(
    engine: *mut PlumblineEngine,
    id: *const c_char,
) -> *mut c_char {
    guard_err(|| {
        let Some(engine) = (unsafe { engine.as_mut() }) else { return out_string("null engine".to_string()) };
        if engine.home.is_none() {
            return out_string("engine has no home directory (opened from bytes); cannot author".to_string());
        }
        let Some(id) = (unsafe { opt_str(id) }) else { return out_string("null or invalid argument".to_string()) };
        let mut study = engine.study_write();
        let prior = study.user_notes.iter().find(|n| n.note.id == id).map(|n| n.note.updated.clone());
        match usernote::delete_note(&study.user_notes, id) {
            Ok(removed) => {
                if removed {
                    record_deleted(&engine.home, vec![tombstone::note(id)], prior.as_deref().unwrap_or(""));
                }
                *study = load_study(&engine.home);
                ptr::null_mut()
            }
            Err(e) => out_string(e.to_string()),
        }
    })
}
