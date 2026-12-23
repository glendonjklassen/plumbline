use std::ffi::c_char;
use std::ptr;

use plumbline_core::sword::{self, Canons, ImportError, Maps};
use serde::Serialize;

use crate::{guard, opt_str, out_json, PlumblineEngine};

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireOwnError {
    kind: &'static str,
    detail: String,
    message: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireOwnBible {
    name: String,
    short: String,
    lang: String,
    versification: String,
    books: Vec<String>,
    old_testament: bool,
    verses: u32,
    outside: u32,
    renumbered: u32,
    joined: u32,
    strongs: bool,
    license: String,
    copyright: String,
}

fn summary(m: &sword::OwnBible) -> WireOwnBible {
    WireOwnBible {
        name: m.name.clone(),
        short: m.short.clone(),
        lang: m.lang.clone(),
        versification: m.versification.clone(),
        books: m.books.clone(),
        old_testament: m.has_old_testament(),
        verses: m.verses,
        outside: m.outside,
        renumbered: m.printed.len() as u32,
        joined: m.joined.len() as u32,
        strongs: m.strongs,
        license: m.license.clone(),
        copyright: m.copyright.clone(),
    }
}

fn failure(e: &ImportError) -> *mut c_char {
    out_json(&WireOwnError { kind: e.code(), detail: e.detail().to_string(), message: e.to_string() })
}

fn run(archive: &[u8], canons: Option<&str>, maps: Option<&str>) -> Result<Vec<u8>, ImportError> {
    let canons = Canons::parse(canons.ok_or(ImportError::Tables)?)?;
    let maps = Maps::parse(maps.ok_or(ImportError::Tables)?)?;
    let got = sword::import(archive, &canons, &maps)?;
    let meta = serde_json::to_vec(&got.meta).map_err(|_| ImportError::Tables)?;
    let mut out = Vec::with_capacity(4 + meta.len() + got.cache.len());
    out.extend_from_slice(&(meta.len() as u32).to_le_bytes());
    out.extend_from_slice(&meta);
    out.extend_from_slice(&got.cache);
    Ok(out)
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_own_import(
    archive: *const u8,
    archive_len: usize,
    canons_json: *const c_char,
    maps_json: *const c_char,
    out_len: *mut usize,
    out_err: *mut *mut c_char,
) -> *mut u8 {
    guard(ptr::null_mut(), || {
        if !out_err.is_null() {
            unsafe { *out_err = ptr::null_mut() };
        }
        if out_len.is_null() {
            return ptr::null_mut();
        }
        let bytes: &[u8] = if archive.is_null() || archive_len == 0 {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(archive, archive_len) }
        };
        match run(bytes, unsafe { opt_str(canons_json) }, unsafe { opt_str(maps_json) }) {
            Ok(v) => {
                let b = v.into_boxed_slice();
                unsafe { *out_len = b.len() };
                Box::into_raw(b) as *mut u8
            }
            Err(e) => {
                if !out_err.is_null() {
                    unsafe { *out_err = failure(&e) };
                }
                ptr::null_mut()
            }
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_own_summary_json(meta_json: *const c_char) -> *mut c_char {
    guard(ptr::null_mut(), || match unsafe { opt_str(meta_json) }.and_then(sword::OwnBible::parse) {
        Some(m) => out_json(&summary(&m)),
        None => ptr::null_mut(),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_own_json(engine: *const PlumblineEngine) -> *mut c_char {
    guard(ptr::null_mut(), || match unsafe { engine.as_ref() }.and_then(|e| e.own.as_ref()) {
        Some(m) => out_json(&summary(m)),
        None => ptr::null_mut(),
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_verse_note(
    engine: *const PlumblineEngine,
    verse_ref: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let (Some(e), Some(r)) = (unsafe { engine.as_ref() }, unsafe { opt_str(verse_ref) }) else {
            return ptr::null_mut();
        };
        match plumbline_core::VRef::parse_ref_key(r).and_then(|v| e.own_note(&v)) {
            Some(note) => crate::out_string(note),
            None => ptr::null_mut(),
        }
    })
}
