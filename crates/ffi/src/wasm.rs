use std::ffi::{c_char, c_void};

use crate::{guard, PlumblineEngine, PlumblineMeasureFn};

#[link(wasm_import_module = "plumbline")]
extern "C" {
    fn plumbline_js_measure(ctx: *mut c_void, text: *const c_char) -> f32;
}

extern "C" fn measure_trampoline(ctx: *mut c_void, text: *const c_char) -> f32 {
    unsafe { plumbline_js_measure(ctx, text) }
}

#[no_mangle]
pub extern "C" fn plumbline_web_measure_fnptr() -> PlumblineMeasureFn {
    Some(measure_trampoline)
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_warm_step(engine: *const PlumblineEngine, _step: u32) -> i32 {
    let Some(e) = (unsafe { engine.as_ref() }) else {
        return 0;
    };
    use crate::WARM_SLICE as SLICE;
    guard(0, || e.warm_next(SLICE))
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_defer_builds(engine: *const PlumblineEngine, on: i32) {
    if let Some(e) = unsafe { engine.as_ref() } {
        guard((), || e.set_defer_builds(on != 0));
    }
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_word_usage_blocks_json(
    engine: *const PlumblineEngine,
    word: *const c_char,
    code: *const c_char,
    ref_key: *const c_char,
    token_index: u32,
    scope: *const c_char,
    page: u32,
    flags: u32,
) -> *mut c_char {
    guard(std::ptr::null_mut(), || {
        let Some(e) = (unsafe { engine.as_ref() }) else {
            return std::ptr::null_mut();
        };
        let scope = unsafe { crate::opt_str(scope) }.filter(|s| !s.is_empty()).unwrap_or("all");
        let lens = unsafe { crate::opt_str(code) }.filter(|c| !c.is_empty());
        let refkey = unsafe { crate::opt_str(ref_key) }.filter(|r| !r.is_empty());
        let mut word = unsafe { crate::opt_str(word) }.unwrap_or("").to_string();
        let origin = refkey.map(|r| (r, token_index));
        let mut codes: Vec<String> = Vec::new();
        if let Some((r, t)) = origin {
            if let Some(tok) = plumbline_core::VRef::parse_ref_key(r)
                .and_then(|v| e.corpus.verse(&v))
                .and_then(|verse| verse.tokens.get(t as usize))
            {
                if word.is_empty() {
                    word = tok.word.clone();
                }
                codes = tok.strongs.clone();
            }
        }
        if codes.is_empty() && !word.is_empty() {
            codes = plumbline_core::panel::PanelSource::word_codes(e, &word);
        }
        if let Some(c) = lens {
            if !codes.iter().any(|k| k == c) {
                codes.push(c.to_string());
            }
        }
        let q = plumbline_core::panel::UsageQuery {
            word: &word,
            lens,
            family: lens.is_some() && flags & 1 != 0,
            books: flags & 2 != 0,
            all_codes: flags & 4 != 0,
            scope,
            page,
            origin,
            codes: &codes,
        };
        crate::out_json(&crate::wire::blocks_to_wire(plumbline_core::panel::word_usage_card(e, &q)))
    })
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_thread_blocks2_json(
    engine: *const PlumblineEngine,
    index: u32,
    edit: u32,
) -> *mut c_char {
    guard(std::ptr::null_mut(), || match unsafe { engine.as_ref() } {
        Some(e) => crate::out_json(&crate::wire::blocks_to_wire(plumbline_core::panel::thread_detail(
            e,
            index as usize,
            edit != 0,
        ))),
        None => std::ptr::null_mut(),
    })
}

#[no_mangle]
pub extern "C" fn plumbline_web_alloc(len: usize) -> *mut u8 {
    if len == 0 {
        return std::ptr::null_mut();
    }
    let mut buf = Vec::<u8>::with_capacity(len);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_web_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        drop(Vec::from_raw_parts(ptr, 0, len));
    }
}
