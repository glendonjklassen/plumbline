use std::ffi::c_char;
use std::ptr;

use plumbline_core::{church, i18n, thread};
use serde::Serialize;

use crate::{guard, opt_str, out_json, wire, PlumblineEngine};

#[no_mangle]
pub unsafe extern "C" fn plumbline_share_url_json(request: *const c_char) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let Some(req) = opt_str(request).and_then(|s| serde_json::from_str::<wire::WireShareRequest>(s).ok()) else {
            return ptr::null_mut();
        };
        let base = req.base.as_deref().map(str::trim).filter(|b| !b.is_empty()).unwrap_or(church::PWA_URL);
        let cleaned = church::clean(&req.church.unwrap_or_default().to_core());
        let opts = church::ShareOpts {
            at: req.at.as_deref(),
            lang: req.lang.as_deref(),
            thread: req.thread.as_deref(),
            devotional: req.devotional.as_deref(),
        };
        out_json(&wire::WireShare {
            url: church::share_url(base, &cleaned, &opts),
            base: base.to_string(),
            has_church: church::has(&cleaned),
            title: church::title(&cleaned),
            site_url: church::safe_url(&cleaned.url),
            church: wire::WireChurch::from_core(&cleaned),
        })
    })
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireShareLang {
    code: String,
    endonym: String,
    exonym: String,
    rtl: bool,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireShareOption {
    id: String,
    label: String,
    target_label: String,
    available: bool,
    gospel: bool,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireShareCaptions {
    scan_app: String,
    scan_target: String,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WireShareOptions {
    lang: String,
    ui_lang: String,
    languages: Vec<WireShareLang>,
    threads: Vec<WireShareOption>,
    devotionals: Vec<WireShareOption>,
    gospel_default: String,
    captions: WireShareCaptions,
}

#[no_mangle]
pub unsafe extern "C" fn plumbline_engine_share_options_json(
    engine: *const PlumblineEngine,
    lang: *const c_char,
    ui_lang: *const c_char,
) -> *mut c_char {
    guard(ptr::null_mut(), || {
        let Some(e) = engine.as_ref() else { return ptr::null_mut() };
        let l = opt_str(lang).map(i18n::Lang::parse).unwrap_or(i18n::Lang::En);
        let ui = opt_str(ui_lang).map(i18n::Lang::parse).unwrap_or(l);
        let code = l.code();
        let loaded: Vec<thread::Thread> = e.study_read().threads.iter().map(|t| t.thread.clone()).collect();
        let gospel_default = thread::gospel_default(&loaded, code)
            .map(|t| t.name.clone())
            .unwrap_or_else(|| thread::GOSPEL_DEFAULT.to_string());
        out_json(&WireShareOptions {
            lang: code.to_string(),
            ui_lang: ui.code().to_string(),
            languages: i18n::Lang::ALL
                .iter()
                .filter(|x| !x.is_menus_only())
                .map(|x| WireShareLang {
                    code: x.code().to_string(),
                    endonym: x.spec().endonym.to_string(),
                    exonym: x.spec().exonym.to_string(),
                    rtl: x.is_rtl(),
                })
                .collect(),
            threads: thread::STOCK_THREADS
                .iter()
                .map(|name| WireShareOption {
                    id: (*name).to_string(),
                    label: (*name).to_string(),
                    target_label: (*name).to_string(),
                    available: true,
                    gospel: loaded.iter().any(|t| t.name == *name && t.gospel_default),
                })
                .collect(),
            devotionals: e
                .devotionals()
                .iter()
                .map(|d| WireShareOption {
                    id: d.id.clone(),
                    label: crate::devotionals::booklet_name(d, ui.code()),
                    target_label: crate::devotionals::booklet_name(d, code),
                    available: d.has_lang(code),
                    gospel: false,
                })
                .collect(),
            gospel_default,
            captions: WireShareCaptions {
                scan_app: i18n::t(l, "present.scanToOpenApp", &[]),
                scan_target: i18n::t(l, "share.scanTarget", &[]),
            },
        })
    })
}
