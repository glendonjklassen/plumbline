use super::*;
use crate::hymn_favourites::*;
use crate::memory_abi::*;
use crate::plans::*;
use crate::reading_map::*;
use crate::share::*;
use serde_json::Value;
use std::ffi::{CStr, CString};

static LANG: std::sync::RwLock<()> = std::sync::RwLock::new(());

const KJV: &str = concat!(
    r#"{"format":"x","tokenization":"kjv1769-tok2","verses":2}"#,
    "\n",
    r#"{"b":"John","c":3,"t":[["","For","",[],0],["","God","",["G2316"],0],["","so","",[],0],["","loved","",["G25"],0],["","the","",[],1],["","world",".",[],0]],"v":16}"#,
    "\n",
    r#"{"b":"John","c":3,"t":[["","He","",[],8],["","that","",[],0],["","believeth","",["G4100"],0]],"v":18}"#,
);

const STRONGS: &str = r#"{
  "G2316":{"lemma":"θεός","xlit":"theos","pron":"theh'-os","strongs_def":"a deity","kjv_def":"God"},
  "G25":{"lemma":"ἀγαπάω","strongs_def":"to love"},
  "G4100":{"lemma":"πιστεύω","kjv_def":"believe"}
}"#;

extern "C" fn mono_measure(_ctx: *mut c_void, text: *const c_char) -> f32 {
    if text.is_null() {
        return 0.0;
    }
    let s = unsafe { CStr::from_ptr(text) }.to_str().unwrap_or("");
    s.chars().count() as f32 * 10.0
}

unsafe fn take(p: *mut c_char) -> Option<String> {
    if p.is_null() {
        return None;
    }
    let s = CStr::from_ptr(p).to_str().unwrap().to_owned();
    plumbline_string_free(p);
    Some(s)
}

unsafe fn open() -> *mut PlumblineEngine {
    let mut err: *mut c_char = ptr::null_mut();
    let e = plumbline_engine_open_from_bytes(KJV.as_ptr(), KJV.len(), STRONGS.as_ptr(), STRONGS.len(), &mut err);
    assert!(err.is_null(), "unexpected open error: {:?}", take(err));
    assert!(!e.is_null(), "engine should open");
    e
}

fn cfg() -> PlumblineLayoutConfig {
    PlumblineLayoutConfig {
        width: 10_000.0,
        line_height: 20.0,
        space_width: 5.0,
        verse_num_gap: 4.0,
        para_indent: 16.0,
        para_spacing: 8.0,
        verse_break: 0,
        verse_numbers: 1,
        chapter_label: 0,
    }
}

#[test]
fn the_setting_for_the_reader_s_own_bible_crosses_the_wire_whole() {
    let language = |code: &str| {
        let w: wire::WireConfigState = serde_json::from_value(serde_json::json!({ "language": code })).unwrap();
        wire::config_from_wire(&w).language
    };
    assert_eq!(language("de"), "de");
    assert_eq!(language("own:de"), "own:de");
    assert_eq!(language("own:it"), "");
    assert_eq!(language("it"), "");
}

#[test]
fn version_roundtrips_through_c_abi() {
    let s = unsafe { take(plumbline_version()) }.unwrap();
    assert_eq!(s, env!("CARGO_PKG_VERSION"));
}

#[test]
fn open_from_bytes_reports_errors() {
    unsafe {
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open_from_bytes([0xff, 0xfe].as_ptr(), 2, STRONGS.as_ptr(), STRONGS.len(), &mut err);
        assert!(e.is_null());
        assert!(take(err).unwrap().contains("UTF-8"));

        let mut err2: *mut c_char = ptr::null_mut();
        let e2 = plumbline_engine_open_from_bytes(KJV.as_ptr(), KJV.len(), b"{not json".as_ptr(), 9, &mut err2);
        assert!(e2.is_null());
        assert!(take(err2).unwrap().contains("strongs.json"));
    }
}

#[test]
fn toc_and_chapter_count() {
    unsafe {
        let e = open();
        let toc: Value = serde_json::from_str(&take(plumbline_engine_toc_json(e)).unwrap()).unwrap();
        let books = toc["books"].as_array().unwrap();
        assert_eq!(books.len(), 66, "canon has 66 books");
        let john = books.iter().find(|b| b["id"] == "John").unwrap();
        assert_eq!(john["name"], "John");
        assert_eq!(john["chapters"], 3, "our corpus has John up to chapter 3");

        let c = plumbline_engine_chapter_count(e, c"John".as_ptr());
        assert_eq!(c, 3);
        assert_eq!(plumbline_engine_chapter_count(e, c"Nope".as_ptr()), 1);
        plumbline_engine_free(e);
    }
}

#[test]
fn layout_then_hit_test_a_word() {
    unsafe {
        let e = open();
        let dl = plumbline_engine_layout_chapter(e, c"John".as_ptr(), 3, cfg(), Some(mono_measure), ptr::null_mut());
        assert!(!dl.is_null());
        assert!(plumbline_layout_item_count(dl) > 0);
        assert!(plumbline_layout_height(dl) >= 20.0);

        let list: Value = serde_json::from_str(&take(plumbline_layout_to_json(dl)).unwrap()).unwrap();
        let items = list["items"].as_array().unwrap();
        let god =
            items.iter().find(|it| it["kind"] == "word" && it["text"] == "God").expect("word 'God' should be laid out");
        assert_eq!(god["verse"], "John 3:16");
        assert_eq!(god["tokenIndex"], 1);
        assert_eq!(god["strongs"][0], "G2316");
        assert!(god.as_object().unwrap().contains_key("verseNumber"));
        assert!(god["verseNumber"].is_null());

        let cx = god["x"].as_f64().unwrap() as f32 + god["w"].as_f64().unwrap() as f32 / 2.0;
        let cy = god["y"].as_f64().unwrap() as f32 + god["h"].as_f64().unwrap() as f32 / 2.0;
        let hit: Value = serde_json::from_str(&take(plumbline_layout_hit_test_json(dl, cx, cy)).unwrap()).unwrap();
        assert_eq!(hit["verse"], "John 3:16");
        assert_eq!(hit["tokenIndex"], 1);
        assert_eq!(hit["strongs"][0], "G2316");

        let num = items.iter().find(|it| it["kind"] == "verseNumber").unwrap();
        assert!(num.as_object().unwrap().contains_key("verse"));
        assert!(num["verse"].is_null());
        let nx = num["x"].as_f64().unwrap() as f32 + 1.0;
        let ny = num["y"].as_f64().unwrap() as f32 + 1.0;
        assert!(plumbline_layout_hit_test_json(dl, nx, ny).is_null());

        let ys: std::collections::BTreeSet<i64> = items.iter().map(|it| it["y"].as_f64().unwrap() as i64).collect();
        assert!(ys.len() > 1, "paragraph break should add a line");

        plumbline_layout_free(dl);
        plumbline_engine_free(e);
    }
}

const GREEK: &str = concat!(
    r#"{"format":"x","tokenization":"tr1894-tok1","verses":1}"#,
    "\n",
    r#"{"b":"John","c":3,"t":[["","ἠγάπησεν","",["G25"],0],["","ὁ","",["G3588"],0],["","Θεὸς","",["G2316"],0]],"v":16}"#,
);

const ALIGNED: &str = concat!(
    r#"{"format":"plumbline-alignment-v1","original":"tr1894-tok1","bible":"kjv1769-tok2","verses":1}"#,
    "\n",
    r#"{"b":"John","c":3,"v":16,"groups":[{"g":[0],"e":[2,3],"h":[3]},{"g":[1,2],"e":[1]}]}"#,
);

#[test]
fn an_aligned_verse_says_which_words_help_and_which_have_nothing_opposite() {
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-parts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("tr1894.jsonl"), GREEK).unwrap();
        let home_c = std::ffi::CString::new(home.to_str().unwrap()).unwrap();
        let e = open();
        let m: PlumblineMeasureFn = Some(mono_measure);
        let parts_of = |greek: *const PlumblineEngine| {
            let dl = plumbline_engine_layout_rows(
                e,
                greek,
                c"John".as_ptr(),
                3,
                cfg(),
                c"bible,greek".as_ptr(),
                0,
                m,
                ptr::null_mut(),
                100,
                100,
            );
            let list: Value = serde_json::from_str(&take(plumbline_layout_to_json(dl)).unwrap()).unwrap();
            plumbline_layout_free(dl);
            let word = |text: &str| {
                list["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|it| it["kind"] == "word" && it["text"] == text)
                    .and_then(|it| it.get("part").cloned())
                    .unwrap_or(Value::Null)
            };
            [word("For"), word("so"), word("loved"), word("God"), word("ὁ"), word("Θεὸς")]
        };
        let mut err: *mut c_char = ptr::null_mut();

        let plain = plumbline_engine_open_original(home_c.as_ptr(), c"grc".as_ptr(), &mut err);
        assert_eq!(parts_of(plain), [const { Value::Null }; 6], "a verse matched by number names no parts");
        plumbline_engine_free(plain);

        std::fs::write(home.join("data").join("tr1894-kjv1769.jsonl"), ALIGNED).unwrap();
        let aligned = plumbline_engine_open_original(home_c.as_ptr(), c"grc".as_ptr(), &mut err);
        assert_eq!(
            parts_of(aligned),
            [
                serde_json::json!("alone"),
                serde_json::json!("helper"),
                Value::Null,
                Value::Null,
                serde_json::json!("helper"),
                Value::Null
            ],
            "the unpaired word is alone, the helper and the article help, and the head words carry no key"
        );
        plumbline_engine_free(aligned);
        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn an_alignment_beside_the_greek_replaces_the_matching_by_number_for_the_verses_it_holds() {
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-aligned-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("tr1894.jsonl"), GREEK).unwrap();
        let home_c = std::ffi::CString::new(home.to_str().unwrap()).unwrap();
        let e = open();
        let m: PlumblineMeasureFn = Some(mono_measure);
        let links_of = |greek: *const PlumblineEngine| {
            let dl = plumbline_engine_layout_rows(
                e,
                greek,
                c"John".as_ptr(),
                3,
                cfg(),
                c"bible,greek".as_ptr(),
                0,
                m,
                ptr::null_mut(),
                100,
                100,
            );
            let list: Value = serde_json::from_str(&take(plumbline_layout_to_json(dl)).unwrap()).unwrap();
            plumbline_layout_free(dl);
            let word = |text: &str| {
                list["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|it| it["kind"] == "word" && it["text"] == text)
                    .and_then(|it| it.get("links").cloned())
                    .unwrap_or(Value::Null)
            };
            [word("so"), word("loved"), word("God"), word("ὁ"), word("Θεὸς")]
        };
        let mut err: *mut c_char = ptr::null_mut();

        let plain = plumbline_engine_open_original(home_c.as_ptr(), c"grc".as_ptr(), &mut err);
        assert_eq!(
            links_of(plain),
            [
                Value::Null,
                serde_json::json!([1]),
                serde_json::json!([3]),
                serde_json::json!([2]),
                serde_json::json!([3])
            ],
            "with no alignment file the words are matched by number"
        );
        plumbline_engine_free(plain);

        std::fs::write(home.join("data").join("tr1894-kjv1769.jsonl"), ALIGNED).unwrap();
        let aligned = plumbline_engine_open_original(home_c.as_ptr(), c"grc".as_ptr(), &mut err);
        let both = serde_json::json!([2, 3]);
        assert_eq!(
            links_of(aligned),
            [serde_json::json!([1]), serde_json::json!([1]), both.clone(), both.clone(), both],
            "the helper word joins its verb and the article joins its noun"
        );
        plumbline_engine_free(aligned);

        std::fs::write(home.join("data").join("tr1894-kjv1769.jsonl"), ALIGNED.replace("[1,2]", "[1]")).unwrap();
        let unfit = plumbline_engine_open_original(home_c.as_ptr(), c"grc".as_ptr(), &mut err);
        assert_eq!(
            links_of(unfit)[2],
            serde_json::json!([3]),
            "a verse that does not fit the text is matched by number"
        );
        plumbline_engine_free(unfit);

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn the_greek_is_laid_out_with_the_bible_and_each_word_names_its_partner() {
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-rows-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("tr1894.jsonl"), GREEK).unwrap();
        let home_c = std::ffi::CString::new(home.to_str().unwrap()).unwrap();
        let mut err: *mut c_char = ptr::null_mut();
        assert!(plumbline_engine_open_original(home_c.as_ptr(), c"xx".as_ptr(), &mut err).is_null());
        assert!(take(err).is_some(), "an original this build does not ship opens without saying why");
        let greek = plumbline_engine_open_original(home_c.as_ptr(), c"grc".as_ptr(), &mut err);
        assert!(!greek.is_null(), "{:?}", take(err));

        let e = open();
        let m: PlumblineMeasureFn = Some(mono_measure);
        let lay = |rows: &std::ffi::CStr, marked: u32| {
            let dl = plumbline_engine_layout_rows(
                e,
                greek,
                c"John".as_ptr(),
                3,
                cfg(),
                rows.as_ptr(),
                marked,
                m,
                ptr::null_mut(),
                100,
                100,
            );
            assert!(!dl.is_null());
            let list: Value = serde_json::from_str(&take(plumbline_layout_to_json(dl)).unwrap()).unwrap();
            plumbline_layout_free(dl);
            list
        };

        let list = lay(c"bible,greek,roman", 16);
        let items = list["items"].as_array().unwrap();
        let find = |row: &str, text: &str| {
            items
                .iter()
                .find(|it| {
                    it["kind"] == "word"
                        && it["text"] == text
                        && it.get("row").and_then(Value::as_str).unwrap_or("bible") == row
                })
                .unwrap_or_else(|| panic!("no {row} word {text}"))
        };
        assert_eq!(find("greek", "ἠγάπησεν")["links"], serde_json::json!([1]));
        assert_eq!(find("roman", "eegápeesen")["links"], serde_json::json!([1]));
        assert_eq!(find("bible", "loved")["links"], serde_json::json!([1]));
        assert_eq!(find("bible", "God")["links"], serde_json::json!([3]));
        assert!(find("bible", "so").get("links").is_none(), "a word with no partner carries no links key");
        assert!(find("bible", "loved").get("row").is_none(), "the Bible's row is the absent key");
        assert!(list["markScale"].as_f64().unwrap() > 0.0);
        let marks: Vec<&str> =
            items.iter().filter(|it| it["kind"] == "mark").map(|it| it["text"].as_str().unwrap()).collect();
        assert_eq!(marks, ["1", "2", "3", "3", "1"], "the marked verse numbers its Greek words and their partners");
        assert!(
            items.iter().any(|it| it["verse"] == "John 3:18" && it["text"] == "believeth"),
            "a verse the Greek lacks still shows its Bible"
        );

        let sized = plumbline_engine_layout_rows(
            e,
            greek,
            c"John".as_ptr(),
            3,
            cfg(),
            c"bible,greek,roman".as_ptr(),
            0,
            m,
            ptr::null_mut(),
            80,
            20,
        );
        let sized_list: Value = serde_json::from_str(&take(plumbline_layout_to_json(sized)).unwrap()).unwrap();
        plumbline_layout_free(sized);
        assert_eq!(sized_list["greekScale"].as_f64().unwrap() as f32, 0.8);
        assert_eq!(sized_list["romanScale"].as_f64().unwrap() as f32, 0.5, "a size under the smallest is held to it");
        assert!(list.get("greekScale").is_none(), "full size is the absent key");

        let unmarked = lay(c"bible,greek", 0);
        assert!(unmarked["items"].as_array().unwrap().iter().all(|it| it["kind"] != "mark"));

        let plain = lay(c"bible", 16);
        assert!(plain.get("markScale").is_none());
        assert!(plain["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|it| it.get("row").is_none() && it.get("links").is_none()));
        let no_greek = plumbline_engine_layout_rows(
            e,
            ptr::null(),
            c"John".as_ptr(),
            3,
            cfg(),
            c"greek".as_ptr(),
            0,
            m,
            ptr::null_mut(),
            100,
            100,
        );
        assert!(!no_greek.is_null(), "rows asked for without the Greek open fall back to the plain page");
        plumbline_layout_free(no_greek);

        let copied = take(plumbline_engine_copy_text(greek, c"John 3:16".as_ptr(), c"verseRef".as_ptr())).unwrap();
        assert!(copied.contains("ἠγάπησεν") && copied.ends_with("John 3:16"), "{copied}");
        assert!(!copied.contains('\n') && !copied.contains("eegápeesen"), "{copied}");
        assert!(plumbline_engine_copy_text(greek, c"Gen 1:1".as_ptr(), c"verseRef".as_ptr()).is_null());

        plumbline_engine_free(greek);
        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn layout_absent_or_out_of_range_chapter_is_null() {
    unsafe {
        let e = open();
        let m: PlumblineMeasureFn = Some(mono_measure);
        assert!(plumbline_engine_layout_chapter(e, c"John".as_ptr(), 1, cfg(), m, ptr::null_mut()).is_null());
        assert!(plumbline_engine_layout_chapter(e, c"Nope".as_ptr(), 3, cfg(), m, ptr::null_mut()).is_null());
        assert!(plumbline_engine_layout_chapter(e, c"John".as_ptr(), 65539, cfg(), m, ptr::null_mut()).is_null());
        plumbline_engine_free(e);
    }
}

#[test]
fn null_measure_yields_null_layout() {
    unsafe {
        let e = open();
        let dl = plumbline_engine_layout_chapter(e, c"John".as_ptr(), 3, cfg(), None, ptr::null_mut());
        assert!(dl.is_null(), "a null measure callback must fail cleanly");
        plumbline_engine_free(e);
    }
}

#[test]
fn strongs_entry_and_occurrences() {
    unsafe {
        let e = open();

        let entry: Value =
            serde_json::from_str(&take(plumbline_engine_strongs_json(e, c"G2316".as_ptr())).unwrap()).unwrap();
        assert_eq!(entry["code"], "G2316");
        assert_eq!(entry["lemma"], "θεός");
        assert_eq!(entry["pron"], "theh'-os");
        for prose in ["kjv", "def", "deriv"] {
            assert_eq!(entry[prose], Value::Null, "the dictionary's {prose} was sent to the shell");
        }

        assert!(plumbline_engine_strongs_json(e, c"H9999".as_ptr()).is_null());

        let occ: Value =
            serde_json::from_str(&take(plumbline_engine_strongs_occurrences_json(e, c"G2316".as_ptr())).unwrap())
                .unwrap();
        assert_eq!(occ["code"], "G2316");
        assert_eq!(occ["total"], 1);
        assert_eq!(occ["capped"], false);
        assert_eq!(occ["verses"][0], "John 3:16");

        plumbline_engine_free(e);
    }
}

#[test]
fn word_codes_are_the_reverse_lens() {
    unsafe {
        let e = open();

        let w: Value =
            serde_json::from_str(&take(plumbline_engine_word_codes_json(e, c"God".as_ptr())).unwrap()).unwrap();
        assert_eq!(w["word"], "God");
        let codes = w["codes"].as_array().unwrap();
        assert_eq!(codes.len(), 1);
        assert_eq!(codes[0]["code"], "G2316");
        assert_eq!(codes[0]["count"], 1);

        let the: Value =
            serde_json::from_str(&take(plumbline_engine_word_codes_json(e, c"the".as_ptr())).unwrap()).unwrap();
        assert_eq!(the["codes"].as_array().unwrap().len(), 0);

        plumbline_engine_free(e);
    }
}

#[test]
fn verse_and_token_lookup() {
    unsafe {
        let e = open();
        let verse: Value =
            serde_json::from_str(&take(plumbline_engine_verse_json(e, c"John 3:16".as_ptr())).unwrap()).unwrap();
        assert_eq!(verse["reference"], "John 3:16");
        assert!(verse["body"].as_str().unwrap().contains("God"));
        assert_eq!(verse["tokens"].as_array().unwrap().len(), 6);

        let tok: Value =
            serde_json::from_str(&take(plumbline_engine_token_json(e, c"John 3:16".as_ptr(), 4)).unwrap()).unwrap();
        assert_eq!(tok["word"], "the");
        assert_eq!(tok["flags"], PLUMBLINE_FLAG_ADDED);

        assert!(plumbline_engine_token_json(e, c"John 3:16".as_ptr(), 99).is_null());
        assert!(plumbline_engine_verse_json(e, c"garbage".as_ptr()).is_null());
        assert!(plumbline_engine_verse_json(e, c"John 9:9".as_ptr()).is_null());

        plumbline_engine_free(e);
    }
}

#[test]
fn search_word_reference_and_bare_strongs() {
    unsafe {
        let e = open();

        let hits: Value =
            serde_json::from_str(&take(plumbline_engine_search_json(e, c"loved".as_ptr())).unwrap()).unwrap();
        assert_eq!(hits["kind"], "hits");
        assert!(hits["total"].as_u64().unwrap() >= 1);
        assert_eq!(hits["hits"][0]["verse"], "John 3:16");

        let goto: Value =
            serde_json::from_str(&take(plumbline_engine_search_json(e, c"John 3".as_ptr())).unwrap()).unwrap();
        assert_eq!(goto["kind"], "goto");
        assert_eq!(goto["book"], "John");
        assert_eq!(goto["chapter"], 3);
        assert_eq!(goto["verse"], Value::Null);

        let tagged: Value =
            serde_json::from_str(&take(plumbline_engine_search_json(e, c"G2316".as_ptr())).unwrap()).unwrap();
        assert_eq!(tagged["kind"], "hits");
        assert_eq!(tagged["hits"][0]["verse"], "John 3:16");

        assert!(plumbline_engine_search_json(e, c"   ".as_ptr()).is_null());

        plumbline_engine_free(e);
    }
}

#[test]
fn search_match_token_selects_the_rows_and_the_counts_stay() {
    unsafe {
        let e = open();
        let ask = |m: &str| -> Value {
            let m = CString::new(m).unwrap();
            serde_json::from_str(
                &take(plumbline_engine_search_scoped_json(e, c"loved".as_ptr(), c"all".as_ptr(), m.as_ptr())).unwrap(),
            )
            .unwrap()
        };
        let exact = ask("exact");
        let forms = ask("forms");
        let similar = ask("similar");
        let garbage = ask("nearest");
        for (name, v) in [("exact", &exact), ("forms", &forms), ("similar", &similar)] {
            assert_eq!(v["kind"], "hits", "{name}");
            assert_eq!(v["total"], v["counts"][name], "{name}: total is its own setting's count");
            assert_eq!(v["counts"], exact["counts"], "{name}: the counts do not move with the setting");
        }
        assert_eq!(garbage["total"], forms["total"]);
        let n = |v: &Value, k: &str| v["counts"][k].as_u64().unwrap();
        assert!(n(&exact, "exact") <= n(&exact, "forms") && n(&exact, "forms") <= n(&exact, "similar"));
        assert!(n(&exact, "exact") >= 1, "John 3:16 has the word itself");

        let panel: Value = serde_json::from_str(
            &take(plumbline_engine_search_blocks_scoped_json(e, c"loved".as_ptr(), c"all".as_ptr(), c"exact".as_ptr()))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(json_keys(&panel), ["blocks", "counts"]);
        assert_eq!(panel["counts"], exact["counts"]);
        let goto: Value = serde_json::from_str(
            &take(plumbline_engine_search_blocks_scoped_json(
                e,
                c"John 3".as_ptr(),
                c"all".as_ptr(),
                c"exact".as_ptr(),
            ))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(json_keys(&goto), ["blocks"]);

        plumbline_engine_free(e);
    }
}

#[test]
fn null_and_freed_handles_are_safe() {
    unsafe {
        assert!(plumbline_engine_toc_json(ptr::null()).is_null());
        assert_eq!(plumbline_engine_chapter_count(ptr::null(), c"John".as_ptr()), 0);
        assert!(plumbline_layout_to_json(ptr::null()).is_null());
        assert_eq!(plumbline_layout_height(ptr::null()), 0.0);
        assert!(plumbline_layout_hit_test_json(ptr::null(), 0.0, 0.0).is_null());
        plumbline_engine_free(ptr::null_mut());
        plumbline_layout_free(ptr::null_mut());
        plumbline_string_free(ptr::null_mut());
    }
}

#[test]
fn a_sermon_outline_round_trips_via_abi() {
    use std::ffi::CString;
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-sermon-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), KJV).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();
        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open(home_c.as_ptr(), &mut err);
        assert!(err.is_null());
        let c = |s: &str| CString::new(s).unwrap();
        let stamp = c("2026-01-01T00:00:00Z");

        let shape = c(r#"[{"kind":"heading","text":"Me"},{"kind":"point","text":"why"}]"#);
        assert!(plumbline_engine_thread_create(e, c("Grace").as_ptr(), shape.as_ptr(), stamp.as_ptr()).is_null());
        assert!(!plumbline_engine_thread_create(e, c("grace").as_ptr(), shape.as_ptr(), stamp.as_ptr()).is_null());
        let threads: Value = serde_json::from_str(&take(plumbline_engine_threads_json(e)).unwrap()).unwrap();
        let t = &threads["threads"][0];
        assert_eq!(t["name"], "Grace");
        assert_eq!(t["entries"].as_array().unwrap().len(), 0);
        assert_eq!(t["outline"][0]["kind"], "heading");
        assert_eq!(t["outline"][1]["text"], "why");
        assert_eq!(t["outline"][1]["entry"], Value::Null);

        assert!(plumbline_engine_thread_add(
            e,
            c("Grace").as_ptr(),
            c("John 3:18").as_ptr(),
            ptr::null(),
            stamp.as_ptr()
        )
        .is_null());
        let later = c("2026-01-02T00:00:00Z");
        assert!(!plumbline_engine_thread_add_range(
            e,
            c("Grace").as_ptr(),
            c("John 3:16").as_ptr(),
            99,
            ptr::null(),
            later.as_ptr()
        )
        .is_null());
        assert!(plumbline_engine_thread_add_range(
            e,
            c("Grace").as_ptr(),
            c("John 3:16").as_ptr(),
            18,
            ptr::null(),
            later.as_ptr()
        )
        .is_null());
        let threads: Value = serde_json::from_str(&take(plumbline_engine_threads_json(e)).unwrap()).unwrap();
        let t = &threads["threads"][0];
        assert_eq!(t["outline"][2]["kind"], "passage");
        assert_eq!(t["outline"][2]["entry"], 0);
        assert_eq!(t["outline"][3]["entry"], 1);
        assert_eq!(t["entries"][1]["verse"], "John 3:16");
        assert_eq!(t["entries"][1]["end"], 18);

        let shaped = c(concat!(
            r#"[{"kind":"heading","text":"Bible"},"#,
            r#"{"kind":"passage","ref":"John 3:16","added":"2026-01-02T00:00:00Z"},"#,
            r#"{"kind":"point","text":"then"},"#,
            r#"{"kind":"passage","ref":"John 3:18","added":"2026-01-01T00:00:00Z"}]"#
        ));
        assert!(plumbline_engine_thread_set_outline(e, c("Grace").as_ptr(), shaped.as_ptr()).is_null());
        let threads: Value = serde_json::from_str(&take(plumbline_engine_threads_json(e)).unwrap()).unwrap();
        let t = &threads["threads"][0];
        assert_eq!(t["entries"][0]["verse"], "John 3:16", "entries follow the outline");
        assert_eq!(t["outline"][1]["entry"], 0);
        assert_eq!(t["outline"][3]["entry"], 1);
        assert!(!plumbline_engine_thread_set_outline(e, c("Grace").as_ptr(), c("not json").as_ptr()).is_null());

        let q: Value =
            serde_json::from_str(&take(plumbline_engine_passage_query_json(e, c("John 3:16").as_ptr())).unwrap())
                .unwrap();
        assert_eq!(q["verse"], "John 3:16");
        assert_eq!(q["end"], Value::Null);
        let q: Value =
            serde_json::from_str(&take(plumbline_engine_passage_query_json(e, c("Nope 9:9").as_ptr())).unwrap())
                .unwrap();
        assert_eq!(q["verse"], Value::Null);

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn authoring_round_trip_via_abi() {
    use std::ffi::CString;
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-author-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), KJV).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();

        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open(home_c.as_ptr(), &mut err);
        assert!(err.is_null());
        assert!(!e.is_null());

        let c = |s: &str| CString::new(s).unwrap();
        let stamp = c("2026-01-01T00:00:00Z");

        assert!(plumbline_engine_tag_add(
            e,
            c("Messianic").as_ptr(),
            c("verse").as_ptr(),
            c("John 3:16").as_ptr(),
            ptr::null(),
            stamp.as_ptr()
        )
        .is_null());
        assert!(plumbline_engine_tag_add(
            e,
            c("Messianic").as_ptr(),
            c("concept").as_ptr(),
            c("G2316").as_ptr(),
            ptr::null(),
            stamp.as_ptr()
        )
        .is_null());
        assert!(plumbline_engine_thread_add(
            e,
            c("Road").as_ptr(),
            c("John 3:16").as_ptr(),
            ptr::null(),
            stamp.as_ptr()
        )
        .is_null());
        assert!(plumbline_engine_weave_add_link(
            e,
            c("Links").as_ptr(),
            c("John 3:16").as_ptr(),
            c("John 3:18").as_ptr(),
            stamp.as_ptr()
        )
        .is_null());

        let tags: Value = serde_json::from_str(&take(plumbline_engine_tags_json(e)).unwrap()).unwrap();
        assert_eq!(tags["tags"][0]["name"], "Messianic");
        assert_eq!(tags["tags"][0]["members"].as_array().unwrap().len(), 2);
        assert_eq!(tags["tags"][0]["members"][0]["verse"], "John 3:16");
        assert_eq!(tags["tags"][0]["members"][1]["strongs"], "G2316");

        let threads: Value = serde_json::from_str(&take(plumbline_engine_threads_json(e)).unwrap()).unwrap();
        assert_eq!(threads["threads"][0]["name"], "Road");
        assert_eq!(threads["threads"][0]["entries"][0]["verse"], "John 3:16");

        let xrefs: Value =
            serde_json::from_str(&take(plumbline_engine_verse_xrefs_json(e, c("John 3:16").as_ptr())).unwrap())
                .unwrap();
        assert_eq!(xrefs["partners"][0]["verse"], "John 3:18");
        assert_eq!(xrefs["partners"][0]["weave"], "Links");

        assert!(plumbline_engine_thread_set_notes(e, c("Road").as_ptr(), c("the gospel road").as_ptr()).is_null());
        assert!(plumbline_engine_thread_entry_set_note(e, c("Road").as_ptr(), 0, c("start here").as_ptr()).is_null());
        assert!(plumbline_engine_weave_set_notes(e, c("Links").as_ptr(), c("belief and judgment").as_ptr()).is_null());
        let threads: Value = serde_json::from_str(&take(plumbline_engine_threads_json(e)).unwrap()).unwrap();
        assert_eq!(threads["threads"][0]["notes"], "the gospel road");
        assert_eq!(threads["threads"][0]["entries"][0]["note"], "start here");
        assert!(plumbline_engine_thread_entry_set_note(e, c("Road").as_ptr(), 0, ptr::null()).is_null());
        assert!(take(plumbline_engine_weave_set_notes(e, c("Nope").as_ptr(), c("x").as_ptr()))
            .unwrap()
            .contains("weave"));
        assert!(take(plumbline_engine_thread_entry_set_note(e, c("Road").as_ptr(), 9, ptr::null()))
            .unwrap()
            .contains("entry"));

        assert!(take(plumbline_engine_tag_add(
            e,
            c("X").as_ptr(),
            c("bogus").as_ptr(),
            c("v").as_ptr(),
            ptr::null(),
            stamp.as_ptr()
        ))
        .unwrap()
        .contains("kind"));
        let bytes_engine = open();
        assert!(take(plumbline_engine_tag_add(
            bytes_engine,
            c("X").as_ptr(),
            c("verse").as_ptr(),
            c("John 3:16").as_ptr(),
            ptr::null(),
            stamp.as_ptr()
        ))
        .unwrap()
        .contains("home"));
        plumbline_engine_free(bytes_engine);

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn a_plan_that_reads_a_chapter_again_asks_for_a_reading_after_the_earlier_day() {
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-plan-again-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), KJV).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();
        std::fs::write(
            home.join("data").join("ot-nt4-365.json"),
            r#"{"format":"plumbline-plan-table-v1","id":"ot-nt4-365","days":2,"segments":[["John",1,3]],"tracks":[{"segments":[["John",1,2]]},{"segments":[["John",3,3]],"times":2}]}"#,
        )
        .unwrap();

        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let e = plumbline_engine_open(home_c.as_ptr(), ptr::null_mut());
        assert!(!e.is_null());
        let c = |s: &str| CString::new(s).unwrap();
        let plans = |at: &CString| -> Value {
            serde_json::from_str(&take(plumbline_engine_plans_json(e, at.as_ptr())).unwrap()).unwrap()
        };
        let read = |chapter: u32, on: &str| {
            assert!(plumbline_engine_reading_mark_read(e, c("John").as_ptr(), chapter, c(on).as_ptr()).is_null());
        };
        let reads = |v: &Value| -> Vec<(u64, bool)> {
            v["running"][0]["today"]["chapters"]
                .as_array()
                .unwrap()
                .iter()
                .map(|ch| (ch["chapter"].as_u64().unwrap(), ch["read"].as_bool().unwrap()))
                .collect()
        };

        read(3, "2026-08-07");
        let first = c("2026-08-08T12:00:00Z");
        assert!(plumbline_engine_plan_start(e, c("ot-nt4-365").as_ptr(), first.as_ptr()).is_null());
        let v = plans(&first);
        assert_eq!(v["running"][0]["today"]["day"], 1);
        assert_eq!(reads(&v), vec![(1, false), (3, false)], "a reading before the plan began is not counted");

        read(1, "2026-08-08");
        read(3, "2026-08-08");
        let v = plans(&first);
        assert_eq!(v["running"][0]["today"]["day"], 2);
        assert_eq!(v["running"][0]["scheduleProgress"], serde_json::json!([1, 2]));
        assert_eq!(reads(&v), vec![(2, false), (3, false)], "the chapter named again is unread again");

        let second = c("2026-08-09T12:00:00Z");
        read(2, "2026-08-09");
        let v = plans(&second);
        assert_eq!(v["running"][0]["today"]["day"], 2, "the day waits for the second reading");
        assert_eq!(reads(&v), vec![(2, true), (3, false)]);

        read(3, "2026-08-09");
        let v = plans(&second);
        assert!(v["running"][0]["today"].is_null(), "every day is read");
        assert_eq!(v["running"][0]["scheduleProgress"], serde_json::json!([2, 2]));
        assert_eq!(v["running"][0]["doneToday"], true);

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn plans_and_concept_study_via_abi() {
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-plans-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), KJV).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();

        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let e = plumbline_engine_open(home_c.as_ptr(), ptr::null_mut());
        assert!(!e.is_null());
        let c = |s: &str| CString::new(s).unwrap();
        let now = c("2026-08-08T12:00:00Z");

        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, now.as_ptr())).unwrap()).unwrap();
        assert_eq!(v["running"].as_array().unwrap().len(), 0);
        assert!(v["builtins"].as_array().unwrap().iter().any(|b| b["id"] == "nt-90"));

        assert!(!v["builtins"].as_array().unwrap().iter().any(|b| b["id"] == "chronological"));
        assert!(take(plumbline_engine_plan_start(e, c("chronological").as_ptr(), now.as_ptr()))
            .unwrap()
            .contains("plan table missing"));
        std::fs::write(
            home.join("data").join("chronological.json"),
            r#"{"format":"plumbline-plan-table-v1","id":"chronological","days":1,"segments":[["John",3,3]]}"#,
        )
        .unwrap();
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, now.as_ptr())).unwrap()).unwrap();
        assert!(v["builtins"].as_array().unwrap().iter().any(|b| b["id"] == "chronological"));
        assert!(plumbline_engine_plan_start(e, c("chronological").as_ptr(), now.as_ptr()).is_null());
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, now.as_ptr())).unwrap()).unwrap();
        let run = v["running"].as_array().unwrap().iter().find(|p| p["id"] == "chronological").unwrap();
        assert_eq!(run["today"]["day"], 1);
        assert_eq!(run["today"]["chapters"][0]["book"], "John");
        assert_eq!(run["today"]["chapters"][0]["chapter"], 3);
        let de = plumbline_core::i18n::Lang::De;
        let want = plumbline_core::reference::VRef::new("John", 3, 1).chapter_display_in(de);
        assert_eq!(run["today"]["chapters"][0]["display"], "John 3", "English reads as it always did");
        let v_de: Value = {
            let _lang = LANG.write().unwrap_or_else(|e| e.into_inner());
            let before = plumbline_core::i18n::active();
            plumbline_core::i18n::set_active(de);
            let v = serde_json::from_str(&take(plumbline_engine_plans_json(e, now.as_ptr())).unwrap()).unwrap();
            plumbline_core::i18n::set_active(before);
            v
        };
        let run_de = v_de["running"].as_array().unwrap().iter().find(|p| p["id"] == "chronological").unwrap();
        assert_eq!(run_de["today"]["chapters"][0]["display"], want);
        assert_eq!(run_de["today"]["chapters"][0]["book"], "John", "the OSIS id is storage and does not localize");
        assert!(plumbline_engine_plan_stop(e, c("chronological").as_ptr()).is_null());

        assert!(plumbline_engine_plan_start(e, c("nt-90").as_ptr(), now.as_ptr()).is_null());
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, now.as_ptr())).unwrap()).unwrap();
        let run = &v["running"][0];
        assert_eq!(run["id"], "nt-90");
        assert_eq!(run["kind"], "schedule");
        assert_eq!(run["today"]["day"], 1);
        assert_eq!(run["today"]["chapters"][0]["read"], false, "unread until the tracker says so");
        assert_eq!(run["doneToday"], false, "nothing read yet, nothing done today");
        assert_eq!(run["paused"], false);
        assert_eq!(run["started"], "2026-08-08T12:00:00Z");

        let yesterday = c("2026-08-07");
        assert!(plumbline_engine_reading_mark_read(e, c("John").as_ptr(), 1, yesterday.as_ptr()).is_null());
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, now.as_ptr())).unwrap()).unwrap();
        assert_eq!(v["running"][0]["today"]["day"], 2);
        assert_eq!(v["running"][0]["doneToday"], false, "yesterday's day is not today's");

        let out: Value = serde_json::from_str(
            &take(plumbline_engine_reading_record_json(e, c("John").as_ptr(), 3, 999, 3600.0, now.as_ptr())).unwrap(),
        )
        .unwrap();
        assert_eq!(out["completed"], true);
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, now.as_ptr())).unwrap()).unwrap();
        assert_eq!(v["running"][0]["today"]["day"], 2, "day 2 is still the one asked for");
        assert_eq!(v["running"][0]["doneToday"], false, "a day ahead of the frontier is not today's reading");

        assert!(plumbline_engine_reading_mark_read(e, c("John").as_ptr(), 2, now.as_ptr()).is_null());
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, now.as_ptr())).unwrap()).unwrap();
        assert_eq!(v["running"][0]["doneToday"], true, "a day's worth was read today");
        assert!(v["running"][0]["today"].is_null(), "and the three-day plan is finished");
        let tomorrow = c("2026-08-09T12:00:00Z");
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, tomorrow.as_ptr())).unwrap()).unwrap();
        assert_eq!(v["running"][0]["doneToday"], false, "yesterday's reading does not quiet today");

        let out: Value = serde_json::from_str(
            &take(plumbline_engine_reading_record_json(e, c("John").as_ptr(), 3, 999, 3600.0, tomorrow.as_ptr()))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(out["completed"], true, "the re-read completes as a pass");
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, tomorrow.as_ptr())).unwrap()).unwrap();
        assert_eq!(v["running"][0]["doneToday"], false, "a re-read of a finished day is not today's reading");
        let file = plumbline_core::plan::load_plans(&home).0.into_iter().find(|p| p.id == "nt-90").unwrap();
        let stamps: Vec<(u32, &str)> = file.done_on.iter().map(|(d, s)| (*d, s.as_str())).collect();
        assert_eq!(stamps, vec![(1, "2026-08-07"), (2, "2026-08-08"), (3, "2026-08-08")]);

        assert!(plumbline_engine_plan_set_paused(e, c("nt-90").as_ptr(), true).is_null());
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, now.as_ptr())).unwrap()).unwrap();
        assert_eq!(v["running"][0]["paused"], true);
        assert!(plumbline_engine_plan_set_paused(e, c("nt-90").as_ptr(), true).is_null());
        assert!(plumbline_engine_plan_set_paused(e, c("nt-90").as_ptr(), false).is_null());
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, now.as_ptr())).unwrap()).unwrap();
        assert_eq!(v["running"][0]["paused"], false);
        assert!(take(plumbline_engine_plan_set_paused(e, c("no-such").as_ptr(), true))
            .unwrap()
            .contains("no running plan"));

        assert_eq!(v["running"][0]["icon"], "cross");
        assert!(v["running"][0].get("color").is_none());
        assert_eq!(v["builtins"].as_array().unwrap().iter().find(|b| b["id"] == "nt-90").unwrap()["icon"], "cross");
        assert!(v["icons"].as_array().unwrap().iter().any(|i| i == "star"));
        assert!(v["colors"].as_array().unwrap().iter().any(|i| i == "rose"));
        assert!(plumbline_engine_plan_set_appearance(e, c("nt-90").as_ptr(), c("star").as_ptr(), c("rose").as_ptr())
            .is_null());
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, now.as_ptr())).unwrap()).unwrap();
        assert_eq!(v["running"][0]["icon"], "star");
        assert_eq!(v["running"][0]["color"], "rose");
        assert!(take(plumbline_engine_plan_set_appearance(e, c("nt-90").as_ptr(), c("dragon").as_ptr(), ptr::null()))
            .unwrap()
            .contains("unknown plan icon"));
        assert!(plumbline_engine_plan_set_appearance(e, c("nt-90").as_ptr(), c("").as_ptr(), ptr::null()).is_null());
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, now.as_ptr())).unwrap()).unwrap();
        assert_eq!(v["running"][0]["icon"], "cross", "cleared back to the built-in's own");
        assert!(v["running"][0].get("color").is_none());
        assert!(take(plumbline_engine_plan_set_appearance(e, c("no-such").as_ptr(), ptr::null(), ptr::null()))
            .unwrap()
            .contains("no running plan"));

        assert_eq!(v["running"][0]["named"], false);
        assert!(plumbline_engine_plan_set_name(e, c("nt-90").as_ptr(), c("Gospel of John").as_ptr()).is_null());
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, now.as_ptr())).unwrap()).unwrap();
        assert_eq!(
            (&v["running"][0]["name"], &v["running"][0]["named"]),
            (&serde_json::json!("Gospel of John"), &serde_json::json!(true))
        );
        assert!(take(plumbline_engine_plan_set_name(e, c("no-such").as_ptr(), c("x").as_ptr()))
            .unwrap()
            .contains("no running plan"));

        let later = c("2026-08-20T12:00:00Z");
        assert!(plumbline_engine_plan_restart(e, c("nt-90").as_ptr(), later.as_ptr()).is_null());
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, later.as_ptr())).unwrap()).unwrap();
        let again = &v["running"][0];
        assert_eq!(again["today"]["day"], 1);
        assert_eq!(again["scheduleProgress"], serde_json::json!([0, 3]));
        assert_eq!(
            (&again["name"], &again["timesFinished"]),
            (&serde_json::json!("Gospel of John"), &serde_json::json!(1))
        );
        assert_eq!(again["today"]["chapters"][0]["read"], false, "read in the run before, not in this one");
        assert!(plumbline_engine_reading_mark_read(e, c("John").as_ptr(), 1, later.as_ptr()).is_null());
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, later.as_ptr())).unwrap()).unwrap();
        assert_eq!(v["running"][0]["scheduleProgress"], serde_json::json!([1, 3]));
        assert_eq!(v["running"][0]["doneToday"], true);
        assert!(plumbline_engine_plan_set_name(e, c("nt-90").as_ptr(), c(" ").as_ptr()).is_null());

        let spans = c(r#"[["John",2,2]]"#);
        let id = take(plumbline_engine_plan_start_custom(e, spans.as_ptr(), 1, later.as_ptr())).unwrap();
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, later.as_ptr())).unwrap()).unwrap();
        let fresh = v["running"].as_array().unwrap().iter().find(|p| p["id"] == id.as_str()).unwrap();
        assert_eq!(fresh["scheduleProgress"], serde_json::json!([0, 1]), "John 2 was read before this plan began");
        assert!(plumbline_engine_plan_stop(e, c(&id).as_ptr()).is_null());

        assert!(take(plumbline_engine_plan_start(e, c("no-such-plan").as_ptr(), now.as_ptr()))
            .unwrap()
            .contains("unknown plan"));

        let id = take(plumbline_engine_concept_study_start(e, c("grace").as_ptr(), now.as_ptr())).unwrap();
        assert_eq!(id, "run-grace");
        assert!(!id.starts_with('!'), "a '!' prefix would mean an error");
        let again = take(plumbline_engine_concept_study_start(e, c("grace").as_ptr(), now.as_ptr())).unwrap();
        assert_eq!(again, "run-grace", "a second start resumes, does not fork");

        assert!(plumbline_engine_concept_study_sweep(e, c(&id).as_ptr(), c("John").as_ptr(), 3).is_null());
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, now.as_ptr())).unwrap()).unwrap();
        let sr = v["running"].as_array().unwrap().iter().find(|p| p["id"] == "run-grace").unwrap();
        assert_eq!(sr["kind"], "conceptStudy");
        assert_eq!(sr["tag"], "grace");
        assert_eq!(sr["sweepProgress"], serde_json::json!([1, 3]));
        assert_eq!(sr["swept"], serde_json::json!({ "John": [3] }));

        assert_eq!(v["running"].as_array().unwrap().len(), 2);

        assert!(plumbline_engine_plan_stop(e, c("run-grace").as_ptr()).is_null());
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, now.as_ptr())).unwrap()).unwrap();
        assert_eq!(v["running"].as_array().unwrap().len(), 1);
        assert_eq!(v["running"][0]["id"], "nt-90");

        assert!(plumbline_engine_plan_stop(e, c("run-grace").as_ptr()).is_null());

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn weave_from_tag_via_abi() {
    use std::ffi::CString;
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-tagweave-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), KJV).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();

        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let e = plumbline_engine_open(home_c.as_ptr(), ptr::null_mut());
        assert!(!e.is_null());
        let c = |s: &str| CString::new(s).unwrap();
        let stamp = c("2026-07-25T00:00:00Z");

        for (kind, value) in [("verse", "John 3:18"), ("verse", "John 3:16"), ("concept", "G4100")] {
            assert!(plumbline_engine_tag_add(
                e,
                c("Belief").as_ptr(),
                c(kind).as_ptr(),
                c(value).as_ptr(),
                ptr::null(),
                stamp.as_ptr()
            )
            .is_null());
        }
        assert!(plumbline_engine_weave_from_tag(e, c("belief").as_ptr(), ptr::null(), ptr::null(), stamp.as_ptr())
            .is_null());

        let weaves: Value = serde_json::from_str(&take(plumbline_engine_weaves_json(e)).unwrap()).unwrap();
        assert_eq!(weaves["weaves"][0]["name"], "Belief");
        let links = weaves["weaves"][0]["links"].as_array().unwrap();
        assert_eq!(links.len(), 1);
        assert_eq!(links[0]["a"], "John 3:16");
        assert_eq!(links[0]["b"], "John 3:18");

        assert!(take(plumbline_engine_weave_from_tag(
            e,
            c("Belief").as_ptr(),
            c(r#"["John 3:16"]"#).as_ptr(),
            c("Solo").as_ptr(),
            stamp.as_ptr()
        ))
        .unwrap()
        .contains("two distinct"));
        assert!(take(plumbline_engine_weave_from_tag(e, c("Nope").as_ptr(), ptr::null(), ptr::null(), stamp.as_ptr()))
            .unwrap()
            .contains("no tag"));

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn suggested_weave_review_via_abi() {
    use std::ffi::CString;
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-review-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), KJV).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();

        let sug = home.join("weaves").join("suggested");
        std::fs::create_dir_all(&sug).unwrap();
        let one = r#"{"format":"overlay-weave-v2","name":"Born again","kind":"prophecy","tokenization":"kjv1769-tok2","notes":"","created":"c","approved":false,"links":[{"a":"John 3:16","b":"John 3:18"}]}"#;
        let two = r#"{"format":"overlay-weave-v2","name":"Only Son","kind":"quotation","tokenization":"kjv1769-tok2","notes":"","created":"c","approved":false,"links":[{"a":"John 3:16","b":"John 3:18"}]}"#;
        std::fs::write(sug.join("born-again.json"), one).unwrap();
        std::fs::write(sug.join("only-son.json"), two).unwrap();

        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open(home_c.as_ptr(), &mut err);
        assert!(err.is_null() && !e.is_null());
        let c = |s: &str| CString::new(s).unwrap();

        let listed: Value = serde_json::from_str(&take(plumbline_engine_suggested_weaves_json(e)).unwrap()).unwrap();
        let items = listed["suggested"].as_array().unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["index"], 0);
        assert_eq!(items[0]["links"][0]["aDisplay"], "John 3:16");

        assert!(plumbline_engine_weave_approve(e, 0).is_null());
        let after: Value = serde_json::from_str(&take(plumbline_engine_suggested_weaves_json(e)).unwrap()).unwrap();
        assert_eq!(after["suggested"].as_array().unwrap().len(), 1);
        let xrefs: Value =
            serde_json::from_str(&take(plumbline_engine_verse_xrefs_json(e, c("John 3:16").as_ptr())).unwrap())
                .unwrap();
        assert!(xrefs["partners"].as_array().unwrap().iter().any(|p| p["verse"] == "John 3:18"));

        assert!(plumbline_engine_weave_reject(e, 0).is_null());
        let empty: Value = serde_json::from_str(&take(plumbline_engine_suggested_weaves_json(e)).unwrap()).unwrap();
        assert!(empty["suggested"].as_array().unwrap().is_empty());

        assert!(take(plumbline_engine_weave_approve(e, 9)).unwrap().contains("index"));
        let bytes_engine = open();
        assert!(take(plumbline_engine_weave_reject(bytes_engine, 0)).unwrap().contains("home"));
        plumbline_engine_free(bytes_engine);

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn parity_endpoints_via_abi() {
    use std::ffi::CString;
    let _lang = LANG.read().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-parity-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), KJV).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();
        std::fs::write(home.join("data").join("kjv-notes.jsonl"), r#"{"b":"John","c":3,"v":16,"note":"Or, begotten"}"#)
            .unwrap();
        std::fs::write(
            home.join("data").join("cross-references.tsv"),
            "John 3:16\tJohn 3:18\t\t5\nJohn 3:16\tJohn 3:18\tJohn 3:18\t2\n",
        )
        .unwrap();
        std::fs::create_dir_all(home.join("weaves")).unwrap();
        std::fs::write(
            home.join("weaves").join("spanned.json"),
            r#"{"format":"overlay-weave-v2","name":"Spanned","kind":"type","tokenization":"kjv1769-tok2","notes":"n","created":"c","approved":true,"links":[{"a":"John 3:16","b":"John 3:18","label":"faith","approved":true,"spanA":[1,3],"spanB":[2,2]},{"a":"Gen 1:1","b":"John 3:16"}]}"#,
        )
        .unwrap();

        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open(home_c.as_ptr(), &mut err);
        assert!(err.is_null() && !e.is_null());
        let c = |s: &str| CString::new(s).unwrap();

        let notes: Value =
            serde_json::from_str(&take(plumbline_engine_verse_notes_json(e, c("John 3:16").as_ptr())).unwrap())
                .unwrap();
        assert_eq!(notes["notes"][0], "Or, begotten");
        assert!(plumbline_engine_verse_notes_json(e, c("John 3:18").as_ptr()).is_null());

        let ws: Value = serde_json::from_str(&take(plumbline_engine_weaves_json(e)).unwrap()).unwrap();
        let w = &ws["weaves"][0];
        assert_eq!(w["name"], "Spanned");
        assert_eq!(w["kind"], "type");
        assert_eq!(w["suggested"], false);
        let links = w["links"].as_array().unwrap();
        let spanned = links.iter().find(|l| !l["spanA"].is_null()).unwrap();
        assert_eq!(spanned["spanA"][0], 1);
        assert_eq!(spanned["spanA"][1], 3);
        assert_eq!(spanned["spanB"][0], 2);
        assert_eq!(spanned["label"], "faith");
        assert_eq!(spanned["resolved"], true);
        let dangling = links.iter().find(|l| l["spanA"].is_null()).unwrap();
        assert_eq!(dangling["resolved"], false);

        assert!(plumbline_engine_weave_add_link_spans(
            e,
            c("Pinned").as_ptr(),
            c("John 3:16").as_ptr(),
            c("John 3:18").as_ptr(),
            3,
            1,
            -1,
            -1,
            c("2026-01-01T00:00:00Z").as_ptr(),
        )
        .is_null());
        let ws: Value = serde_json::from_str(&take(plumbline_engine_weaves_json(e)).unwrap()).unwrap();
        let pinned = ws["weaves"].as_array().unwrap().iter().find(|w| w["name"] == "Pinned").unwrap();
        assert_eq!(pinned["links"][0]["spanA"][0], 1);
        assert_eq!(pinned["links"][0]["spanA"][1], 3);
        assert!(pinned["links"][0]["spanB"].is_null());

        let lp: Value = serde_json::from_str(&take(plumbline_engine_link_pairs_json(e)).unwrap()).unwrap();
        let pairs = lp["pairs"].as_array().unwrap();
        let resolved = pairs.iter().find(|p| p["resolved"] == true).unwrap();
        assert_eq!(resolved["a"], "John 3:16");
        assert_eq!(resolved["aBook"], "John");
        assert_eq!(resolved["aChapter"], 3);
        assert_eq!(resolved["aVerse"], 16);
        assert_eq!(resolved["b"], "John 3:18");
        let dangling = pairs.iter().find(|p| p["resolved"] == false).unwrap();
        assert_eq!(dangling["a"], "Gen 1:1");
        assert_eq!(dangling["aBook"], "Gen");
        assert_eq!(dangling["b"], "John 3:16");

        let cs: Value = serde_json::from_str(&take(plumbline_engine_canon_segments_json(e)).unwrap()).unwrap();
        assert_eq!(cs["otNtDivide"], 39);
        let segs = cs["segments"].as_array().unwrap();
        assert_eq!(segs.len(), 8);
        assert_eq!(segs[0]["label"], "Law");
        assert_eq!(segs[0]["first"], 0);
        assert_eq!(segs[0]["last"], 4);
        assert_eq!(segs[4]["label"], "Gospels");
        assert_eq!(segs[4]["first"], 39);

        let cm: Value = serde_json::from_str(&take(plumbline_engine_chord_map_json(e)).unwrap()).unwrap();
        assert_eq!(cm["otNtDivide"], 39);
        assert_eq!(cm["bookCount"], 66);
        assert_eq!(cm["max"], 1);
        let cpairs = cm["pairs"].as_array().unwrap();
        assert_eq!(cpairs.len(), 2);
        let cross = cpairs.iter().find(|p| p["a"].as_u64() != p["b"].as_u64()).expect("a cross-book pair");
        assert_eq!(cross["a"], 0);
        assert!(cross["b"].as_u64().unwrap() >= 39);
        assert_eq!(cross["count"], 1);
        let selfp = cpairs.iter().find(|p| p["a"].as_u64() == p["b"].as_u64()).expect("a self-pair");
        assert!(selfp["a"].as_u64().unwrap() >= 39);
        assert_eq!(selfp["count"], 1);

        let con: Value =
            serde_json::from_str(&take(plumbline_engine_constellation_json(e, 0, ptr::null())).unwrap()).unwrap();
        assert_eq!(con["nPins"], 0);
        assert_eq!(con["laneCapacity"], 18);
        let lanes = con["lanes"].as_array().unwrap();
        assert!(!lanes.is_empty());
        let spanned = lanes.iter().find(|l| l["name"] == "Spanned").expect("Spanned lane");
        assert_eq!(spanned["edges"].as_array().unwrap().len(), 1);
        let nodes = spanned["nodes"].as_array().unwrap();
        assert_eq!(nodes.len(), 2);
        for n in nodes {
            let x = n["x"].as_f64().unwrap();
            let lf = n["laneFrac"].as_f64().unwrap();
            assert!((0.0..=1.0).contains(&x));
            assert!(lf > 0.13 && lf < 0.87);
            assert_eq!(n["book"], "John");
        }
        let sidx = spanned["weaveIndex"].as_u64().unwrap();
        let pins = CString::new(format!("[{sidx}]")).unwrap();
        let con2: Value =
            serde_json::from_str(&take(plumbline_engine_constellation_json(e, 0, pins.as_ptr())).unwrap()).unwrap();
        assert_eq!(con2["nPins"], 1);
        assert_eq!(con2["lanes"][0]["weaveIndex"], sidx);
        assert_eq!(con2["lanes"][0]["pinned"], true);
        assert!(con2["caption"].as_str().unwrap().starts_with("1 pinned · "));

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn gloss_via_abi() {
    use std::ffi::CString;
    unsafe {
        let e = open();
        let c = |s: &str| CString::new(s).unwrap();

        assert_eq!(take(plumbline_engine_gloss(e, c("G2316").as_ptr())).unwrap(), "God");
        assert_eq!(take(plumbline_engine_gloss(e, c("G25").as_ptr())).unwrap(), "loved");
        assert!(plumbline_engine_gloss(e, c("H9999").as_ptr()).is_null());

        plumbline_engine_free(e);
    }
}

#[test]
fn config_round_trip_via_abi() {
    use std::ffi::CString;
    unsafe {
        let dir = std::env::temp_dir().join(format!("plumbline-ffi-config-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        if cfg!(target_os = "windows") {
            std::env::set_var("APPDATA", &dir);
        } else {
            std::env::set_var("XDG_CONFIG_HOME", &dir);
        }

        let loaded: Value = serde_json::from_str(&take(plumbline_config_load_json()).unwrap()).unwrap();
        assert_eq!(loaded["firstRun"], true);
        assert_eq!(loaded["studyMode"], "simple");

        let saved = r#"{"studyMode":"full","bodySize":21.0,"openPanes":[{"book":"Gen","chapter":15},{"book":"Rom","chapter":4}],"activePane":1}"#;
        let sc = CString::new(saved).unwrap();
        assert!(plumbline_config_save_json(sc.as_ptr()).is_null());
        let loaded: Value = serde_json::from_str(&take(plumbline_config_load_json()).unwrap()).unwrap();
        assert_eq!(loaded["firstRun"], false);
        assert_eq!(loaded["studyMode"], "full");
        assert_eq!(loaded["bodySize"], 21.0);
        assert_eq!(loaded["openPanes"][1]["book"], "Rom");
        assert_eq!(loaded["activePane"], 1);
        assert_eq!(loaded["akjvOverlay"], false);

        let saved = r#"{"studyMode":"full","bodySize":21.0,"akjvOverlay":true}"#;
        let sc = CString::new(saved).unwrap();
        assert!(plumbline_config_save_json(sc.as_ptr()).is_null());
        let loaded: Value = serde_json::from_str(&take(plumbline_config_load_json()).unwrap()).unwrap();
        assert_eq!(loaded["akjvOverlay"], true, "the shells' overlay switch did not survive a save");

        let saved = r#"{"studyMode":"full","bodySize":21.0,"history":[{"book":"Rom","chapter":8,"day":"2026-12-24"},{"book":"Gen","chapter":1,"day":"yesterday"},{"book":"Ps","chapter":23}]}"#;
        let sc = CString::new(saved).unwrap();
        assert!(plumbline_config_save_json(sc.as_ptr()).is_null());
        let loaded: Value = serde_json::from_str(&take(plumbline_config_load_json()).unwrap()).unwrap();
        assert_eq!(loaded["history"][0]["day"], "2026-12-24", "the day a chapter was opened did not survive a save");
        assert_eq!(loaded["history"][1]["day"], Value::Null, "a day that is not a date was kept");
        assert_eq!(loaded["history"][2]["day"], Value::Null);

        let bad = CString::new("{nope").unwrap();
        assert!(take(plumbline_config_save_json(bad.as_ptr())).unwrap().contains("bad config json"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn panel_blocks_via_abi() {
    unsafe {
        let e = open();
        let c = |s: &str| CString::new(s).unwrap();

        fn uris(v: &Value) -> Vec<String> {
            v["blocks"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|b| b["runs"].as_array())
                .flatten()
                .filter_map(|r| r["uri"].as_str().map(str::to_string))
                .collect()
        }

        let ws: Value = serde_json::from_str(
            &take(plumbline_engine_word_study_blocks_json(e, c("John 3:16").as_ptr(), 1)).unwrap(),
        )
        .unwrap();
        assert_eq!(ws["blocks"][0]["kind"], "para");
        assert_eq!(ws["blocks"][0]["runs"][0]["text"], "John 3:16");
        assert_eq!(ws["blocks"][1]["runs"][0]["text"], "God");
        assert!(uris(&ws).contains(&"occ:G2316".to_string()));
        assert!(!ws["blocks"].as_array().unwrap().iter().any(|b| b["kind"] == "section"));

        let cc: Value =
            serde_json::from_str(&take(plumbline_engine_concordance_blocks_json(e, c("G2316").as_ptr())).unwrap())
                .unwrap();
        assert!(uris(&cc).contains(&"go:John:3:16".to_string()));

        let sr: Value =
            serde_json::from_str(&take(plumbline_engine_search_blocks_json(e, c("God").as_ptr())).unwrap()).unwrap();
        assert!(uris(&sr).contains(&"go:John:3:16".to_string()));

        assert!(plumbline_engine_search_blocks_json(e, c("   ").as_ptr()).is_null());

        plumbline_engine_free(e);
    }
}

#[test]
fn route_link_via_abi() {
    use std::ffi::CString;
    unsafe {
        let c = |s: &str| CString::new(s).unwrap();
        let route = |s: &str| -> Option<Value> {
            take(plumbline_route_link_json(c(s).as_ptr())).map(|j| serde_json::from_str(&j).unwrap())
        };

        let go = route("go:1 John:3:16").unwrap();
        assert_eq!(go["verb"], "go");
        assert_eq!(go["book"], "1 John");
        assert_eq!(go["chapter"], 3);
        assert_eq!(go["verse"], 16);

        let occ = route("occ:G25").unwrap();
        assert_eq!(occ["verb"], "occurrences");
        assert_eq!(occ["code"], "G25");

        let untag = route("untag:2:John 3:16").unwrap();
        assert_eq!(untag["verb"], "untag");
        assert_eq!(untag["tag"], 2);
        assert_eq!(untag["refKey"], "John 3:16");

        let edit = route("editentrynote:1:4").unwrap();
        assert_eq!(edit["verb"], "editEntryNote");
        assert_eq!(edit["thread"], 1);
        assert_eq!(edit["entry"], 4);

        let add = route("addnote:John 3:16").unwrap();
        assert_eq!(add["verb"], "addNote");
        assert_eq!(add["refKey"], "John 3:16");
        let note = route("editnote:0123abcd").unwrap();
        assert_eq!(note["verb"], "editNote");
        assert_eq!(note["id"], "0123abcd");
        assert_eq!(route("guide").unwrap()["verb"], "guide");
        assert_eq!(route("about").unwrap()["verb"], "about");

        assert!(plumbline_route_link_json(c("bogus:x").as_ptr()).is_null());
        assert!(plumbline_route_link_json(c("thread:nan").as_ptr()).is_null());
    }
}

#[test]
fn tier0_endpoints_via_abi() {
    use std::ffi::CString;
    let _lang = LANG.read().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let c = |s: &str| CString::new(s).unwrap();
        let light: Value = serde_json::from_str(&take(plumbline_theme_palette_json(ptr::null())).unwrap()).unwrap();
        assert_eq!(light["paper"], "#fcf9f4");
        assert_eq!(light["dark"], false);
        let palette: Value =
            serde_json::from_str(&take(plumbline_theme_palette_json(c("night").as_ptr())).unwrap()).unwrap();
        assert_eq!(palette["paper"], "#000000");
        assert_eq!(palette["dark"], true);
        let guide: Value =
            serde_json::from_str(&take(plumbline_panel_guide_blocks_json(ptr::null())).unwrap()).unwrap();
        let plain = guide["blocks"].as_array().unwrap().len();
        assert!(plain > 0);
        let greek: Value =
            serde_json::from_str(&take(plumbline_panel_guide_blocks_json(c("bible,greek").as_ptr())).unwrap()).unwrap();
        assert!(
            greek["blocks"].as_array().unwrap().len() >= plain + 24,
            "the guide has no alphabet section when the Greek is shown"
        );
        assert!(!take(plumbline_panel_about_blocks_json(ptr::null())).unwrap().is_empty());

        let home = std::env::temp_dir().join(format!("plumbline-ffi-tier0-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), KJV).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();
        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open(home_c.as_ptr(), &mut err);
        assert!(err.is_null());
        assert!(!e.is_null());
        let stamp = c("2026-01-01T00:00:00Z");

        let first = take(plumbline_engine_random_verse(e, 0)).unwrap();
        let picked = VRef::parse_ref_key(&first).expect("a pick is a refKey");
        assert!(take(plumbline_engine_copy_text(e, c(&picked.ref_key()).as_ptr(), c("verse").as_ptr())).is_some());
        assert_ne!(take(plumbline_engine_random_verse(e, 1)).unwrap(), first);
        assert!(plumbline_engine_random_verse(ptr::null(), 0).is_null());
        let plain = take(plumbline_engine_copy_text(e, c("John 3:16").as_ptr(), c("verse").as_ptr())).unwrap();
        assert!(plain.starts_with("For God so loved"));
        let refd = take(plumbline_engine_copy_text(e, c("John 3:16").as_ptr(), c("verseRef").as_ptr())).unwrap();
        assert!(refd.ends_with("— John 3:16"), "{refd}");
        assert!(plumbline_engine_copy_text(e, c("John 3:16").as_ptr(), c("bogus").as_ptr()).is_null());
        let run = take(plumbline_engine_copy_range_text(
            e,
            c("John 3:16").as_ptr(),
            c("John 3:18").as_ptr(),
            c("verseRef").as_ptr(),
        ))
        .unwrap();
        assert!(run.starts_with("For God so loved the world. He that believeth"), "{run}");
        assert!(run.ends_with("— John 3:16\u{2013}18"), "{run}");
        assert!(plumbline_engine_copy_range_text(
            e,
            c("John 3:17").as_ptr(),
            c("John 3:16").as_ptr(),
            c("verseRef").as_ptr()
        )
        .is_null());

        use crate::notes_abi::*;
        let all = || -> Value { serde_json::from_str(&take(plumbline_engine_user_notes_json(e)).unwrap()).unwrap() };
        assert!(all()["notes"].as_array().unwrap().is_empty());
        assert!(plumbline_engine_user_note_add(e, c("John 3:16").as_ptr(), c("golden text").as_ptr(), stamp.as_ptr())
            .is_null());
        assert!(
            plumbline_engine_user_note_add(e, c("John 3:16").as_ptr(), c("Easter").as_ptr(), stamp.as_ptr()).is_null()
        );
        let notes = all()["notes"].as_array().unwrap().clone();
        assert_eq!(notes.len(), 2, "a verse holds more than one note");
        let id = notes[0]["id"].as_str().unwrap().to_string();
        assert_eq!(id.len(), 32);
        let one: Value =
            serde_json::from_str(&take(plumbline_engine_user_note_json(e, c(&id).as_ptr())).unwrap()).unwrap();
        assert_eq!(one["verse"], "John 3:16");
        let edited = c("2026-01-02T00:00:00Z");
        assert!(plumbline_engine_user_note_edit(e, c(&id).as_ptr(), c("golden text, again").as_ptr(), edited.as_ptr())
            .is_null());
        let one: Value =
            serde_json::from_str(&take(plumbline_engine_user_note_json(e, c(&id).as_ptr())).unwrap()).unwrap();
        assert_eq!(one["text"], "golden text, again");
        assert_eq!(all()["notes"].as_array().unwrap().len(), 2, "an edit touches one note");
        assert!(plumbline_engine_user_note_edit(e, c(&id).as_ptr(), c("").as_ptr(), edited.as_ptr()).is_null());
        assert!(plumbline_engine_user_note_json(e, c(&id).as_ptr()).is_null());
        let other = all()["notes"][0]["id"].as_str().unwrap().to_string();
        assert!(plumbline_engine_user_note_delete(e, c(&other).as_ptr()).is_null());
        assert!(all()["notes"].as_array().unwrap().is_empty());
        let records = plumbline_core::tombstone::load(&home);
        assert!(records.contains_key(&plumbline_core::tombstone::note(&id)), "the emptied note was not recorded");
        assert!(records.contains_key(&plumbline_core::tombstone::note(&other)), "the deleted note was not recorded");
        assert!(
            take(plumbline_engine_user_note_add(e, c("John 3:16").as_ptr(), c("  ").as_ptr(), stamp.as_ptr()))
                .is_some(),
            "an empty note is refused"
        );

        {
            let tomb = |k: &str| plumbline_core::tombstone::load(&home).contains_key(k);
            assert!(plumbline_engine_tag_add(
                e,
                c("grace").as_ptr(),
                c("verse").as_ptr(),
                c("John 3:16").as_ptr(),
                ptr::null(),
                stamp.as_ptr()
            )
            .is_null());
            assert!(plumbline_engine_tag_add(
                e,
                c("grace").as_ptr(),
                c("verse").as_ptr(),
                c("John 3:18").as_ptr(),
                ptr::null(),
                stamp.as_ptr()
            )
            .is_null());
            let id =
                plumbline_core::tag::load_tags(&home).0.into_iter().find(|t| t.tag.name == "grace").unwrap().tag.id;
            let ident = plumbline_core::tombstone::identity(id.as_deref(), "grace");
            assert!(plumbline_engine_tag_remove(e, c("grace").as_ptr(), c("verse").as_ptr(), c("John 3:16").as_ptr())
                .is_null());
            assert!(
                tomb(&plumbline_core::tombstone::tag_member(&ident, "verse:John 3:16")),
                "removing a member left no record"
            );
            assert!(plumbline_engine_tag_delete(e, c("grace").as_ptr()).is_null());
            assert!(tomb(&plumbline_core::tombstone::tag(&ident)), "deleting a tag left no record");

            assert!(plumbline_engine_thread_add(
                e,
                c("walk").as_ptr(),
                c("John 3:16").as_ptr(),
                ptr::null(),
                stamp.as_ptr()
            )
            .is_null());
            let tid = plumbline_core::thread::load_threads(&home)
                .0
                .into_iter()
                .find(|t| t.thread.name == "walk")
                .unwrap()
                .thread
                .id;
            assert!(plumbline_engine_thread_remove(e, c("walk").as_ptr()).is_null());
            assert!(
                tomb(&plumbline_core::tombstone::thread(&plumbline_core::tombstone::identity(tid.as_deref(), "walk"))),
                "deleting a thread left no record"
            );
        }

        assert!(plumbline_engine_memory_grade(e, c("John 3:16").as_ptr(), c("good").as_ptr(), stamp.as_ptr()).is_null());
        let card: Value =
            serde_json::from_str(&take(plumbline_engine_memory_card_json(e, c("John 3:16").as_ptr())).unwrap())
                .unwrap();
        assert_eq!(card["ref"], "John 3:16");
        assert_eq!(card["reps"], 1);
        assert_eq!(card["mastery"], "young");
        assert_eq!(card["reviews"].as_array().unwrap().len(), 1);
        assert!(
            !plumbline_engine_memory_grade(e, c("John 3:16").as_ptr(), c("bogus").as_ptr(), stamp.as_ptr()).is_null()
        );

        let drill: Value =
            serde_json::from_str(&take(plumbline_engine_memory_drill_json(e, c("John 3:16").as_ptr(), 0)).unwrap())
                .unwrap();
        assert!(drill["text"].as_str().unwrap().starts_with("For God so loved"));
        assert_eq!(drill["firstLetters"], "F G s l t w.");
        assert!(!drill["blanked"].as_str().unwrap().contains('_'));

        let sc: Value = serde_json::from_str(
            &take(plumbline_engine_memory_score_json(
                e,
                c("John 3:16").as_ptr(),
                c("for god so loved the world").as_ptr(),
            ))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(sc["accuracy"], 1.0);

        let cov: Value =
            serde_json::from_str(&take(plumbline_engine_memory_coverage_json(e, stamp.as_ptr())).unwrap()).unwrap();
        assert_eq!(cov["verses"][0]["ref"], "John 3:16");
        assert_eq!(cov["cards"][0]["ref"], "John 3:16");
        assert!(cov["cards"][0]["opening"].as_str().is_some_and(|w| !w.is_empty()));
        assert!(cov["cards"][0]["interval"].is_u64());
        let gospels = cov["sections"].as_array().unwrap().iter().find(|s| s["label"] == "Gospels").unwrap().clone();
        assert_eq!(gospels["cards"], 1);
        let act: Value = serde_json::from_str(&take(plumbline_engine_memory_activity_json(e)).unwrap()).unwrap();
        assert_eq!(act["days"].as_array().unwrap().len(), 1);

        assert!(plumbline_engine_memory_add(e, c("John 3:18").as_ptr(), stamp.as_ptr()).is_null());
        let seeded: Value =
            serde_json::from_str(&take(plumbline_engine_memory_card_json(e, c("John 3:18").as_ptr())).unwrap())
                .unwrap();
        assert_eq!(seeded["reps"], 0);
        assert_eq!(seeded["mastery"], "new");
        assert!(plumbline_engine_memory_remove(e, c("John 3:18").as_ptr()).is_null());

        assert!(plumbline_engine_memory_remove(e, c("John 3:16").as_ptr()).is_null());
        assert!(plumbline_engine_memory_card_json(e, c("John 3:16").as_ptr()).is_null());

        use crate::memory_today::plumbline_engine_memory_run_json;
        let run = |e, r: &str, at: &CString| -> Value {
            serde_json::from_str(&take(plumbline_engine_memory_run_json(e, c(r).as_ptr(), at.as_ptr())).unwrap())
                .unwrap()
        };
        let drill = |e, r: &str| -> Value {
            serde_json::from_str(&take(plumbline_engine_memory_drill_json(e, c(r).as_ptr(), 0)).unwrap()).unwrap()
        };
        assert!(plumbline_engine_memory_run_json(e, c("John 3:16").as_ptr(), stamp.as_ptr()).is_null());
        assert!(plumbline_engine_memory_add_passage(
            e,
            c("John 3:16").as_ptr(),
            c("John 3:18").as_ptr(),
            stamp.as_ptr()
        )
        .is_null());
        let pc: Value =
            serde_json::from_str(&take(plumbline_engine_memory_card_json(e, c("John 3:16").as_ptr())).unwrap())
                .unwrap();
        assert_eq!(pc["ref"], "John 3:16");
        assert_eq!(pc["label"], "John 3:16\u{2013}18");
        assert_eq!(pc["through"], "John 3:18");
        assert!(plumbline_engine_memory_card_json(e, c("John 3:18").as_ptr()).is_null());

        let r0 = run(e, "John 3:16", &stamp);
        assert_eq!(
            (r0["label"].as_str(), r0["total"].as_u64(), r0["learned"].as_u64()),
            (Some("John 3:16\u{2013}18"), Some(3), Some(0))
        );
        assert_eq!(r0["due"], serde_json::json!([]));
        assert_eq!(r0["fresh"], serde_json::json!(["John 3:16", "John 3:18"]));
        assert_eq!(r0["all"], serde_json::json!(["John 3:16", "John 3:18"]));

        use crate::memory_today::plumbline_engine_memory_next_json;
        let next: Value = serde_json::from_str(
            &take(plumbline_engine_memory_next_json(e, c("John 3:18").as_ptr(), stamp.as_ptr())).unwrap(),
        )
        .unwrap();
        assert_eq!(next, serde_json::json!({"again": 1, "hard": 1, "good": 2, "easy": 4}));
        assert!(plumbline_engine_memory_card_json(e, c("John 3:18").as_ptr()).is_null());

        let d16 = drill(e, "John 3:16");
        assert_eq!(d16["text"], "For God so loved the world.");
        assert_eq!((d16["label"].as_str(), d16["verses"].as_u64()), (Some("John 3:16"), Some(1)));
        assert_eq!(d16["passage"], "John 3:16\u{2013}18");
        assert!(d16["leadIn"].is_null());
        let d18 = drill(e, "John 3:18");
        assert_eq!(d18["text"], "He that believeth");
        assert_eq!(d18["firstLetters"], "H t b");
        assert_eq!(d18["passage"], "John 3:16\u{2013}18");
        assert_eq!(d18["leadIn"], serde_json::json!({"ref": "John 3:16", "text": "For God so loved the world."}));
        let first: Value = serde_json::from_str(
            &take(plumbline_engine_memory_score_json(
                e,
                c("John 3:16").as_ptr(),
                c("For God so loved the world.").as_ptr(),
            ))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(first["accuracy"], 1.0);
        assert_eq!(first["words"].as_array().unwrap().len(), 6);

        let pcov: Value =
            serde_json::from_str(&take(plumbline_engine_memory_coverage_json(e, stamp.as_ptr())).unwrap()).unwrap();
        assert_eq!(pcov["cards"].as_array().unwrap().len(), 1);
        assert_eq!(pcov["cards"][0]["ref"], "John 3:16");
        assert_eq!(pcov["cards"][0]["label"], "John 3:16\u{2013}18");
        assert_eq!((pcov["cards"][0]["verses"].as_u64(), pcov["cards"][0]["learned"].as_u64()), (Some(3), Some(0)));
        assert_eq!(
            pcov["verses"].as_array().unwrap().iter().map(|v| v["ref"].as_str().unwrap()).collect::<Vec<_>>(),
            ["John 3:16", "John 3:17", "John 3:18"]
        );

        assert!(plumbline_engine_memory_grade(e, c("John 3:16").as_ptr(), c("hard").as_ptr(), stamp.as_ptr()).is_null());
        let graded: Value =
            serde_json::from_str(&take(plumbline_engine_memory_card_json(e, c("John 3:16").as_ptr())).unwrap())
                .unwrap();
        assert_eq!((graded["reps"].as_u64(), graded["through"].as_str()), (Some(1), Some("John 3:18")));
        assert!(plumbline_engine_memory_card_json(e, c("John 3:18").as_ptr()).is_null());
        let r1 = run(e, "John 3:16", &stamp);
        assert_eq!((r1["learned"].as_u64(), &r1["fresh"]), (Some(1), &serde_json::json!(["John 3:18"])));
        let due: Value =
            serde_json::from_str(&take(plumbline_engine_memory_due_json(e, stamp.as_ptr())).unwrap()).unwrap();
        assert_eq!(due["refs"], serde_json::json!([]));
        assert!(plumbline_engine_memory_grade(e, c("John 3:18").as_ptr(), c("hard").as_ptr(), stamp.as_ptr()).is_null());
        let inner: Value =
            serde_json::from_str(&take(plumbline_engine_memory_card_json(e, c("John 3:18").as_ptr())).unwrap())
                .unwrap();
        assert!(inner["through"].is_null(), "a verse of a passage is a plain card");
        let next_day = c("2026-01-02T12:00:00Z");
        let r2 = run(e, "John 3:16", &next_day);
        assert_eq!(r2["due"], serde_json::json!(["John 3:16", "John 3:18"]));
        assert_eq!(r2["fresh"], serde_json::json!([]));
        let due: Value =
            serde_json::from_str(&take(plumbline_engine_memory_due_json(e, next_day.as_ptr())).unwrap()).unwrap();
        assert_eq!(due["refs"], serde_json::json!(["John 3:16"]));

        assert!(plumbline_engine_memory_remove(e, c("John 3:16").as_ptr()).is_null());
        assert!(plumbline_engine_memory_card_json(e, c("John 3:16").as_ptr()).is_null());
        assert!(plumbline_engine_memory_card_json(e, c("John 3:18").as_ptr()).is_null());
        for file in ["john-3-16.json", "john-3-18.json"] {
            assert!(
                plumbline_core::tombstone::load(&home).contains_key(&plumbline_core::tombstone::card(file)),
                "removing the passage left no record for {file}"
            );
        }

        assert!(plumbline_engine_memory_add_passage(
            e,
            c("John 3:18").as_ptr(),
            c("John 3:16").as_ptr(),
            stamp.as_ptr()
        )
        .is_null());
        let flat: Value =
            serde_json::from_str(&take(plumbline_engine_memory_card_json(e, c("John 3:18").as_ptr())).unwrap())
                .unwrap();
        assert_eq!(flat["label"], "John 3:18");
        assert!(flat["through"].is_null());
        assert!(plumbline_engine_memory_remove(e, c("John 3:18").as_ptr()).is_null());
        assert!(!plumbline_engine_memory_add_passage(
            e,
            c("John 3:16").as_ptr(),
            c("John 3:999").as_ptr(),
            stamp.as_ptr()
        )
        .is_null());
        assert!(plumbline_engine_memory_card_json(e, c("John 3:16").as_ptr()).is_null());

        assert!(plumbline_engine_warm_indexes(e).is_null());

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn akjv_overlay_loads_with_stage_two() {
    use std::ffi::CString;
    const OVERLAY: &str = concat!(
        r#"{"format":"overlay-akjv-v1","tokenization":"kjv1769-tok2","source":"AKJV"}"#,
        "\n",
        r#"{"b":"John","c":3,"v":16,"d":[[4,4,"this"]]}"#,
    );
    for (stamp, expect) in [("kjv1769-tok2", true), ("kjv1611-tok1", false)] {
        unsafe {
            let home = std::env::temp_dir().join(format!("plumbline-ffi-akjv-{}-{stamp}", std::process::id()));
            let _ = std::fs::remove_dir_all(&home);
            std::fs::create_dir_all(home.join("data")).unwrap();
            std::fs::write(home.join("data").join("kjv.jsonl"), KJV).unwrap();
            std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();
            std::fs::write(home.join("data").join("akjv.jsonl"), OVERLAY.replace("kjv1769-tok2", stamp)).unwrap();

            let home_c = CString::new(home.to_str().unwrap()).unwrap();
            let mut err: *mut c_char = ptr::null_mut();
            let e = plumbline_engine_open(home_c.as_ptr(), &mut err);
            assert!(!e.is_null(), "engine opened");
            let eng = &*e;
            assert!(eng.akjv().is_none(), "overlay is not on the boot path");
            eng.load_core_data();
            let got = eng.akjv();
            assert_eq!(got.is_some(), expect, "stamp {stamp}");
            if let Some(a) = got {
                let v = VRef::new("John", 3, 16);
                assert_eq!(a.span_at(&v, 4).map(|s| s.text.as_str()), Some("this"));
                assert_eq!(a.span_at(&v, 3), None);
            }
            plumbline_engine_free(e);
            let _ = std::fs::remove_dir_all(&home);
        }
    }
}

#[test]
fn akjv_overlay_relays_the_chapter_and_keeps_hit_testing() {
    use std::ffi::CString;
    const OVERLAY: &str = concat!(
        r#"{"format":"overlay-akjv-v1","tokenization":"kjv1769-tok2","source":"AKJV"}"#,
        "\n",
        r#"{"b":"John","c":3,"v":16,"d":[[5,5,"earth"]]}"#,
    );
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-akjvlay-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), KJV).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();
        std::fs::write(home.join("data").join("akjv.jsonl"), OVERLAY).unwrap();

        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open(home_c.as_ptr(), &mut err);
        assert!(!e.is_null());
        (*e).load_core_data();
        assert!(plumbline_engine_akjv_available(e), "the home carries one");

        let words = |e: *const PlumblineEngine| -> Vec<String> {
            let dl =
                plumbline_engine_layout_chapter(e, c"John".as_ptr(), 3, cfg(), Some(mono_measure), ptr::null_mut());
            assert!(!dl.is_null());
            let json = take(plumbline_layout_to_json(dl)).unwrap();
            plumbline_layout_free(dl);
            let v: serde_json::Value = serde_json::from_str(&json).unwrap();
            v["items"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|i| i["kind"] == "word")
                .map(|i| i["text"].as_str().unwrap().trim().to_string())
                .collect()
        };

        let plain = words(e);
        assert!(plain.contains(&"world.".to_string()), "KJV by default: {plain:?}");

        plumbline_engine_set_akjv_overlay(e, true);
        let over = words(e);
        assert!(over.contains(&"earth.".to_string()), "overlaid: {over:?}");
        assert!(!over.contains(&"world.".to_string()));
        assert_eq!(plain.len(), over.len());

        let j = take(plumbline_engine_akjv_token_json(e, c"John 3:16".as_ptr(), 5)).unwrap();
        let t: serde_json::Value = serde_json::from_str(&j).unwrap();
        assert_eq!(t["akjv"], "earth");
        assert_eq!(t["kjv"], "world.");
        assert!(plumbline_engine_akjv_token_json(e, c"John 3:16".as_ptr(), 1).is_null());

        plumbline_engine_set_akjv_overlay(e, false);
        assert!(words(e).contains(&"world.".to_string()), "toggles back off");

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

fn generated_kjv(chapters: u16, per: u16) -> String {
    const CODES: [&str; 4] = ["G2316", "G25", "G4100", "H7225"];
    let mut out =
        format!(r#"{{"format":"x","tokenization":"kjv1769-tok2","verses":{}}}"#, chapters as usize * per as usize);
    for c in 1..=chapters {
        for v in 1..=per {
            let code = CODES[(c as usize + v as usize) % CODES.len()];
            out.push('\n');
            out.push_str(&format!(
                r#"{{"b":"Ps","c":{c},"v":{v},"t":[["","the","",[],0],["","word","",["{code}"],0]]}}"#
            ));
        }
    }
    out
}

#[test]
fn a_tap_never_builds_indexes_under_a_sliced_warm() {
    use std::ffi::CString;
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-tapbuild-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), generated_kjv(150, 20)).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();

        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open(home_c.as_ptr(), &mut err);
        assert!(err.is_null() && !e.is_null());
        let eng = &*e;
        eng.load_core_data();

        assert_eq!(eng.warm_next(crate::WARM_SLICE), 1, "the warm is mid-flight");
        assert!(eng.occ_ix.get().is_none(), "precondition: nothing built yet");

        let blocks = take(plumbline_engine_word_study_blocks_json(e, c"Ps 1:2".as_ptr(), 1)).expect("the tap answered");

        for (built, what) in [
            (eng.occ_ix.get().is_some(), "the occurrence index"),
            (eng.renderings.get().is_some(), "the rendering lens"),
        ] {
            assert!(
                !built,
                "a tap BUILT {what} while a sliced warm was running — that is the 22-second \
                 freeze, and it strands every download in flight with it"
            );
        }

        let v: Value = serde_json::from_str(&blocks).unwrap();
        assert!(!v["blocks"].as_array().unwrap().is_empty(), "the tap built nothing AND answered nothing: {blocks}");

        let mut n = 0;
        while eng.warm_next(crate::WARM_SLICE) == 1 {
            n += 1;
            assert!(n < 10_000, "warm never terminated");
        }
        assert!(eng.occ_ix.get().is_some(), "the warm built the occurrence index");
        assert!(eng.renderings.get().is_some(), "the warm built the rendering lens");
        let after: Value =
            serde_json::from_str(&take(plumbline_engine_word_study_blocks_json(e, c"Ps 1:2".as_ptr(), 1)).unwrap())
                .unwrap();
        assert_ne!(after, v, "the warm changed nothing in the study — what was deferred never filled in");

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn a_tap_before_the_warm_has_even_started_builds_nothing() {
    use std::ffi::CString;
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-tapearly-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), generated_kjv(150, 20)).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();

        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open(home_c.as_ptr(), &mut err);
        assert!(err.is_null() && !e.is_null());
        let eng = &*e;
        eng.set_defer_builds(true);
        eng.load_core_data();

        let blocks = take(plumbline_engine_word_study_blocks_json(e, c"Ps 1:2".as_ptr(), 1)).expect("the tap answered");

        for (built, what) in [
            (eng.occ_ix.get().is_some(), "the occurrence index"),
            (eng.renderings.get().is_some(), "the rendering lens"),
        ] {
            assert!(
                !built,
                "a tap in the gap BEFORE the warm starts built {what} — this is the exact window \
                 that froze a phone for 26 seconds on the release that claimed to fix it"
            );
        }
        let v: Value = serde_json::from_str(&blocks).unwrap();
        assert!(!v["blocks"].as_array().unwrap().is_empty(), "and it still answered");

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn no_reader_facing_export_builds_an_index_under_a_sliced_warm() {
    use std::ffi::CString;
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-noexport-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), generated_kjv(150, 20)).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();

        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open(home_c.as_ptr(), &mut err);
        assert!(err.is_null() && !e.is_null());
        let eng = &*e;
        eng.set_defer_builds(true);
        eng.load_core_data();

        let vref = c"Ps 1:2";
        let code = c"G2316";
        let _ = take(plumbline_engine_word_study_blocks_json(e, vref.as_ptr(), 1));
        let _ = take(plumbline_engine_strongs_occurrences_json(e, code.as_ptr()));

        for (built, what) in [
            (eng.occ_ix.get().is_some(), "the occurrence index"),
            (eng.renderings.get().is_some(), "the rendering lens"),
        ] {
            assert!(
                !built,
                "a reader-facing export built {what} while a sliced warm was running — that is a \
                 multi-second freeze of the only thread that answers taps, and it strands every \
                 download in flight behind it"
            );
        }

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn a_tap_still_builds_on_demand_when_no_sliced_warm_is_running() {
    use std::ffi::CString;
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-tapeager-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), generated_kjv(150, 20)).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();

        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open(home_c.as_ptr(), &mut err);
        assert!(err.is_null() && !e.is_null());
        let eng = &*e;
        eng.load_core_data();
        assert!(eng.occ_ix.get().is_none());

        let _ = take(plumbline_engine_word_study_blocks_json(e, c"Ps 1:2".as_ptr(), 1));
        assert!(eng.occ_ix.get().is_some(), "a tap on a shell that does NOT slice must still build what it needs");

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn core_data_loads_after_open() {
    use std::ffi::CString;
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-stage1-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), KJV).unwrap();

        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open(home_c.as_ptr(), &mut err);
        assert!(err.is_null() && !e.is_null(), "corpus-only open must succeed");
        let c = |s: &str| CString::new(s).unwrap();

        assert!(!plumbline_engine_verse_json(e, c("John 3:16").as_ptr()).is_null());
        assert!(plumbline_engine_strongs_json(e, c("G2316").as_ptr()).is_null());

        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();
        assert!(plumbline_engine_load_core_data(e).is_null());
        let st: Value =
            serde_json::from_str(&take(plumbline_engine_strongs_json(e, c("G2316").as_ptr())).unwrap()).unwrap();
        assert_eq!(st["code"], "G2316");

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn reading_map_round_trip_via_abi() {
    use std::ffi::CString;
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-reading-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), KJV).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();

        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open(home_c.as_ptr(), &mut err);
        assert!(err.is_null() && !e.is_null());
        let c = |s: &str| CString::new(s).unwrap();
        let now = c("2026-07-28T12:00:00Z");

        let books: Value =
            serde_json::from_str(&take(plumbline_engine_reading_books_json(e, now.as_ptr())).unwrap()).unwrap();
        assert_eq!(books["books"].as_array().unwrap().len(), 66);
        assert_eq!(books["since"], "2026-07-28");
        assert_eq!(books["spec"]["staleDays"], 365);
        assert_eq!(books["spec"]["completeAt"], 0.85);
        let john = books["books"].as_array().unwrap().iter().find(|b| b["book"] == "John").unwrap();
        assert_eq!(john["standing"], "unread");
        assert_eq!(john["glow"], 1.0, "unread must invite immediately");

        let later: Value = serde_json::from_str(
            &take(plumbline_engine_reading_books_json(e, c("2027-01-01T00:00:00Z").as_ptr())).unwrap(),
        )
        .unwrap();
        assert_eq!(later["since"], "2026-07-28", "the start date is stamped once");
        let john = later["books"].as_array().unwrap().iter().find(|b| b["book"] == "John").unwrap();
        assert_eq!(john["glow"], 1.0, "unread does not ramp; it is lit throughout");

        let rec: Value = serde_json::from_str(
            &take(plumbline_engine_reading_record_json(e, c("John").as_ptr(), 3, 18, 0.0, now.as_ptr())).unwrap(),
        )
        .unwrap();
        assert_eq!(rec["pct"], 0.0);
        assert_eq!(rec["completed"], false);

        let rec: Value = serde_json::from_str(
            &take(plumbline_engine_reading_record_json(e, c("John").as_ptr(), 3, 18, 60.0, now.as_ptr())).unwrap(),
        )
        .unwrap();
        assert_eq!(rec["completed"], true);
        assert_eq!(rec["pct"], 1.0);
        assert_eq!(rec["lastRead"], "2026-07-28");

        let chs: Value = serde_json::from_str(
            &take(plumbline_engine_reading_chapters_json(e, c("John").as_ptr(), now.as_ptr())).unwrap(),
        )
        .unwrap();
        let ch3 = chs["chapters"].as_array().unwrap().iter().find(|ch| ch["chapter"] == 3).unwrap();
        assert_eq!(ch3["standing"], "read");
        assert_eq!(ch3["days"], 0);
        assert_eq!(ch3["glow"], 0.0, "just read, so quiet");

        assert!(plumbline_engine_reading_forget(e, c("John").as_ptr(), 3).is_null());
        assert!(plumbline_engine_reading_mark_read(e, c("John").as_ptr(), 3, c("2025-01-01").as_ptr()).is_null());
        let chs: Value = serde_json::from_str(
            &take(plumbline_engine_reading_chapters_json(e, c("John").as_ptr(), now.as_ptr())).unwrap(),
        )
        .unwrap();
        let ch3 = chs["chapters"].as_array().unwrap().iter().find(|ch| ch["chapter"] == 3).unwrap();
        assert_eq!(ch3["standing"], "read");
        assert_eq!(ch3["lastRead"], "2025-01-01");
        assert_eq!(ch3["glow"], 1.0, "over a year ago is a full glow");

        let books: Value =
            serde_json::from_str(&take(plumbline_engine_reading_books_json(e, now.as_ptr())).unwrap()).unwrap();
        let john = books["books"].as_array().unwrap().iter().find(|b| b["book"] == "John").unwrap();
        assert_eq!(john["standing"], "read");
        assert_eq!(john["read"], 1);
        assert_eq!(john["days"], 573);

        let pace = &books["pace"];
        let window = |id: &str| pace["windows"].as_array().unwrap().iter().find(|w| w["id"] == id).unwrap().clone();
        assert_eq!(window("week")["days"], 7);
        assert_eq!(window("week")["chapters"], 0);
        assert_eq!(window("month")["days"], 30);
        assert_eq!(window("all")["chapters"], 1);
        assert_eq!(window("all")["words"], 9);
        assert_eq!(window("all")["days"], 574);
        let fresh = std::env::temp_dir().join(format!("plumbline-ffi-reading-fresh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&fresh);
        std::fs::create_dir_all(fresh.join("data")).unwrap();
        std::fs::write(fresh.join("data").join("kjv.jsonl"), KJV).unwrap();
        std::fs::write(fresh.join("data").join("strongs.json"), STRONGS).unwrap();
        let fresh_c = CString::new(fresh.to_str().unwrap()).unwrap();
        let f = plumbline_engine_open(fresh_c.as_ptr(), ptr::null_mut());
        let none: Value =
            serde_json::from_str(&take(plumbline_engine_reading_books_json(f, now.as_ptr())).unwrap()).unwrap();
        assert_eq!(none.get("pace"), None);
        plumbline_engine_free(f);
        let _ = std::fs::remove_dir_all(&fresh);

        assert!(plumbline_engine_reading_chapters_json(e, c("Nope").as_ptr(), now.as_ptr()).is_null());
        assert!(!plumbline_engine_reading_mark_read(e, c("Nope").as_ptr(), 1, c("2026-01-01").as_ptr()).is_null());

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

fn json_keys(v: &Value) -> Vec<&str> {
    let mut ks: Vec<&str> =
        v.as_object().unwrap_or_else(|| panic!("expected a JSON object, got {v}")).keys().map(String::as_str).collect();
    ks.sort_unstable();
    ks
}

fn assert_camel_keys(keys: &[&str], what: &str) {
    for k in keys {
        assert!(
            !k.contains('_') && !k.starts_with(|c: char| c.is_uppercase()),
            "{what}: key `{k}` is not camelCase. The wire is camelCase; on an enum, \
             `rename_all` renames the variants — struct-variant fields need \
             `rename_all_fields = \"camelCase\"`."
        );
    }
}

fn block_kind(b: &crate::wire::WireBlock) -> &'static str {
    use crate::wire::WireBlock as B;
    match b {
        B::Section { .. } => "section",
        B::Para { .. } => "para",
        B::Rule => "rule",
    }
}

#[test]
fn wire_block_keys_are_golden() {
    use plumbline_core::panel::{Block, Color, Run};

    let blocks = vec![
        Block::Section { title: "Scholarship".into(), mark: Some(("◆".into(), Color::Gold)) },
        Block::Section { title: "Plain".into(), mark: None },
        Block::Para {
            runs: vec![Run::new("plain", 16.0, Color::Ink), Run::new("God", 16.0, Color::Gold).link("occ:G2316")],
            indent: true,
            top_gap: true,
            drag: None,
        },
        Block::Rule,
    ];
    let panel = crate::wire::blocks_to_wire(blocks);
    let kinds: Vec<&str> = panel.blocks.iter().map(block_kind).collect();
    assert_eq!(kinds, ["section", "section", "para", "rule"]);

    let v = serde_json::to_value(&panel).unwrap();
    assert_eq!(json_keys(&v), ["blocks"]);
    let b = v["blocks"].as_array().unwrap();

    let golden: &[(&str, &[&str])] = &[
        ("section (marked)", &["kind", "markColor", "markGlyph", "title"]),
        ("section (plain)", &["kind", "markColor", "markGlyph", "title"]),
        ("para", &["indent", "kind", "runs", "topGap"]),
        ("rule", &["kind"]),
    ];
    assert_eq!(b.len(), golden.len());
    for (block, (what, keys)) in b.iter().zip(golden) {
        assert_eq!(json_keys(block), *keys, "{what}");
        assert_camel_keys(&json_keys(block), what);
    }

    let runs: &[(&str, &[&str])] = &[
        ("run (plain)", &["bold", "color", "italic", "size", "text"]),
        ("run (link)", &["bold", "color", "italic", "size", "text", "uri"]),
    ];
    for (run, (what, keys)) in b[2]["runs"].as_array().unwrap().iter().zip(runs) {
        assert_eq!(json_keys(run), *keys, "{what}");
        assert_camel_keys(&json_keys(run), what);
    }

    assert_eq!(b[0]["markGlyph"], "◆");
    assert_eq!(b[0]["markColor"], "gold");
    assert!(b[1]["markGlyph"].is_null());
    assert_eq!(b[2]["topGap"], true);
}

fn link_verb(l: &crate::wire::WirePanelLink) -> &'static str {
    use crate::wire::WirePanelLink as L;
    match l {
        L::Go { .. } => "go",
        L::External { .. } => "external",
        L::Occurrences { .. } => "occurrences",
        L::CodeStudy { .. } => "codeStudy",
        L::WordUsage { .. } => "wordUsage",
        L::CodeUsage { .. } => "codeUsage",
        L::ThreadEditMode { .. } => "threadEditMode",
        L::Thread { .. } => "thread",
        L::Tag { .. } => "tag",
        L::Weave { .. } => "weave",
        L::AddTag { .. } => "addTag",
        L::AddThread { .. } => "addThread",
        L::Untag { .. } => "untag",
        L::MakeWeave { .. } => "makeWeave",
        L::Approve { .. } => "approve",
        L::Reject { .. } => "reject",
        L::DeleteThread { .. } => "deleteThread",
        L::DeleteTag { .. } => "deleteTag",
        L::DeleteWeave { .. } => "deleteWeave",
        L::RenameTag { .. } => "renameTag",
        L::EditThreadNotes { .. } => "editThreadNotes",
        L::EditThreadOpening { .. } => "editThreadOpening",
        L::EditThreadClosing { .. } => "editThreadClosing",
        L::EditWeaveNotes { .. } => "editWeaveNotes",
        L::EditEntryNote { .. } => "editEntryNote",
        L::MoveEntry { .. } => "moveEntry",
        L::RemoveEntry { .. } => "removeEntry",
        L::AddNote { .. } => "addNote",
        L::EditNote { .. } => "editNote",
        L::Guide => "guide",
        L::About => "about",
    }
}

#[test]
fn wire_panel_link_keys_are_golden() {
    let golden: &[(&str, &str, &[&str])] = &[
        ("go:1 John:3:16", "go", &["book", "chapter", "verb", "verse"]),
        ("occ:G25", "occurrences", &["code", "verb"]),
        ("code:G25:loved", "codeStudy", &["code", "verb", "word"]),
        ("wusage:0:loved:book:Gen", "wordUsage", &["allCodes", "books", "page", "scope", "verb", "word"]),
        (
            "lusage:0:G25:loved:book:Gen",
            "codeUsage",
            &["allCodes", "books", "code", "family", "page", "scope", "verb", "word"],
        ),
        ("threadedit:0:1", "threadEditMode", &["edit", "index", "verb"]),
        ("thread:0", "thread", &["index", "verb"]),
        ("tag:0", "tag", &["index", "verb"]),
        ("weave:0", "weave", &["index", "verb"]),
        ("addtag:John 3:16", "addTag", &["refKey", "verb"]),
        ("addthread:John 3:16", "addThread", &["refKey", "verb"]),
        ("untag:2:John 3:16", "untag", &["refKey", "tag", "verb"]),
        ("makeweave:1", "makeWeave", &["tag", "verb"]),
        ("approve:0", "approve", &["index", "verb"]),
        ("reject:0", "reject", &["index", "verb"]),
        ("deletethread:0", "deleteThread", &["index", "verb"]),
        ("deletetag:0", "deleteTag", &["index", "verb"]),
        ("deleteweave:0", "deleteWeave", &["index", "verb"]),
        ("renametag:0", "renameTag", &["index", "verb"]),
        ("editthreadnotes:0", "editThreadNotes", &["index", "verb"]),
        ("editweavenotes:0", "editWeaveNotes", &["index", "verb"]),
        ("editentrynote:1:4", "editEntryNote", &["entry", "thread", "verb"]),
        ("addnote:John 3:16", "addNote", &["refKey", "verb"]),
        ("editnote:0123abcd", "editNote", &["id", "verb"]),
        ("guide", "guide", &["verb"]),
        ("about", "about", &["verb"]),
    ];
    let mut verbs = std::collections::BTreeSet::new();
    for (uri, verb, keys) in golden {
        let parsed = plumbline_core::panel::parse_link(uri).unwrap_or_else(|| panic!("{uri} should route"));
        let wire = crate::wire::link_to_wire(parsed);
        assert_eq!(link_verb(&wire), *verb, "{uri}");
        let v = serde_json::to_value(&wire).unwrap();
        assert_eq!(v["verb"], *verb, "{uri}");
        assert_eq!(json_keys(&v), *keys, "{uri}");
        assert_camel_keys(&json_keys(&v), uri);
        verbs.insert(*verb);
    }
    assert_eq!(verbs.len(), golden.len(), "each verb wants exactly one golden row");
    let wide = crate::wire::link_to_wire(plumbline_core::panel::parse_link("lusage:0bc:G25+:loved:all").unwrap());
    let v = serde_json::to_value(&wide).unwrap();
    assert_eq!((v["code"].as_str(), v["family"].as_bool()), (Some("G25"), Some(true)));
    assert_eq!((v["page"].as_u64(), v["books"].as_bool(), v["allCodes"].as_bool()), (Some(0), Some(true), Some(true)));
}

fn search_kind(a: &crate::wire::WireSearch) -> &'static str {
    use crate::wire::WireSearch as S;
    match a {
        S::Goto { .. } => "goto",
        S::Hits { .. } => "hits",
    }
}

#[test]
fn wire_search_keys_are_golden() {
    use plumbline_core::search::{SearchAnswer, SearchHit};

    let goto =
        crate::wire::search_to_wire(&SearchAnswer::GoTo { book: "John".to_string(), chapter: 3, verse: Some(16) });
    assert_eq!(search_kind(&goto), "goto");
    let v = serde_json::to_value(&goto).unwrap();
    assert_eq!(json_keys(&v), ["book", "chapter", "display", "kind", "verse"]);
    assert_camel_keys(&json_keys(&v), "goto");

    let hits = crate::wire::search_to_wire(&SearchAnswer::Hits {
        how: "the word “God”".to_string(),
        total: 2,
        hits: vec![SearchHit {
            vref: plumbline_core::VRef::new("John".to_string(), 3, 16),
            note: false,
            why: String::new(),
        }],
        counts: plumbline_core::search::MatchCounts { exact: 2, forms: 3, similar: 5 },
    });
    assert_eq!(search_kind(&hits), "hits");
    let v = serde_json::to_value(&hits).unwrap();
    assert_eq!(json_keys(&v), ["capped", "counts", "hits", "how", "kind", "total"]);
    assert_camel_keys(&json_keys(&v), "hits");
    assert_eq!(json_keys(&v["counts"]), ["exact", "forms", "similar"]);
    assert_eq!(v["counts"]["similar"], 5);
    assert_eq!(json_keys(&v["hits"][0]), ["display", "note", "verse", "why"]);
    assert_camel_keys(&json_keys(&v["hits"][0]), "hit");
    assert_eq!(v["capped"], true);
}

fn repo_file(rel: &str) -> String {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("cannot read {}: {e}", p.display()))
}

fn repo_tree(rel: &str, exts: &[&str]) -> Vec<(String, String)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel);
    let mut out = Vec::new();
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        let entries = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("cannot read dir {}: {e}", dir.display()));
        for entry in entries {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|e| e.to_str()).is_some_and(|e| exts.contains(&e)) {
                let text =
                    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
                let shown = path
                    .strip_prefix(&root)
                    .map(|p| format!("{rel}/{}", p.display()))
                    .unwrap_or_else(|_| path.display().to_string());
                out.push((shown, text));
            }
        }
    }
    out.sort();
    out
}

fn assigned_flags(src: &str, prefix: &str) -> std::collections::BTreeMap<String, u32> {
    let mut out = std::collections::BTreeMap::new();
    for line in src.lines() {
        let Some(rest) = line.trim_start().strip_prefix(prefix) else { continue };
        let name: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        let value = line.rsplit_once('=').and_then(|(_, rhs)| {
            rhs.trim_start().chars().take_while(char::is_ascii_digit).collect::<String>().parse::<u32>().ok()
        });
        if let (false, Some(v)) = (name.is_empty(), value) {
            out.insert(name, v);
        }
    }
    out
}

fn header_flags(src: &str) -> std::collections::BTreeMap<String, u32> {
    let mut out = std::collections::BTreeMap::new();
    for line in src.lines() {
        let Some(rest) = line.strip_prefix("#define PLUMBLINE_FLAG_") else { continue };
        if let Some((name, value)) = rest.split_once(' ') {
            if let Ok(v) = value.trim().parse::<u32>() {
                out.insert(name.to_string(), v);
            }
        }
    }
    out
}

fn unchecked_flag_tests(src: &str, op: &str, mirrored: &dyn Fn(&str) -> bool) -> Vec<String> {
    let word_op = op.ends_with(|c: char| c.is_ascii_alphanumeric());
    let mut out = Vec::new();
    for (i, line) in src.lines().enumerate() {
        let code = line.trim();
        if code.starts_with("//") || code.starts_with('*') || code.starts_with("/*") {
            continue;
        }
        let mut rest = code;
        while let Some(at) = rest.find("flags") {
            rest = &rest[at + "flags".len()..];
            let Some(after) = rest.trim_start().strip_prefix(op) else { continue };
            if word_op && !after.starts_with(char::is_whitespace) {
                continue;
            }
            let operand: String = after
                .trim_start()
                .trim_start_matches('(')
                .trim_start()
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '.')
                .collect();
            if operand.is_empty() || mirrored(&operand) {
                continue;
            }
            out.push(format!("{}: `flags {op} {operand}`", i + 1));
        }
    }
    out
}

#[test]
fn flag_bits_are_exported_with_their_assertion() {
    let lib = repo_file("crates/ffi/src/lib.rs");
    let exported = assigned_flags(&lib, "pub const PLUMBLINE_FLAG_");

    let live = [
        ("ADDED", PLUMBLINE_FLAG_ADDED, corpus::FLAG_ADDED),
        ("DIVINE", PLUMBLINE_FLAG_DIVINE, corpus::FLAG_DIVINE),
        ("TITLE", PLUMBLINE_FLAG_TITLE, corpus::FLAG_TITLE),
        ("PARA", PLUMBLINE_FLAG_PARA, corpus::FLAG_PARA),
        ("RERENDERED", PLUMBLINE_FLAG_RERENDERED, akjv::FLAG_RERENDERED),
    ];
    assert_eq!(
        exported.len(),
        live.len(),
        "lib.rs exports {} PLUMBLINE_FLAG_* constants but this guard knows {} — extend the \
         list (and the header, and both shells' mirrors): {exported:?}",
        exported.len(),
        live.len()
    );
    for (name, abi, core) in live {
        assert_eq!(
            abi, core,
            "PLUMBLINE_FLAG_{name} and the core's own constant disagree — the exported bit is \
             what both shells paint by"
        );
        assert_eq!(
            exported.get(name),
            Some(&abi),
            "lib.rs no longer exports PLUMBLINE_FLAG_{name} = {abi} as a plain literal, so \
             cbindgen cannot fold it into a #define and the shells have nothing to mirror"
        );
        assert!(
            lib.contains(&format!("assert!(PLUMBLINE_FLAG_{name} ==")),
            "PLUMBLINE_FLAG_{name} is exported with no `const _: () = assert!(PLUMBLINE_FLAG_\
             {name} == …)` beside it: it can drift from the core silently, which is exactly how \
             FLAG_RERENDERED came to be a bare 16 in two shells"
        );
    }

    let header = header_flags(&repo_file("crates/ffi/include/plumbline.h"));
    assert_eq!(
        header, exported,
        "include/plumbline.h's PLUMBLINE_FLAG_* #defines are not lib.rs's exports — regenerate: \
         cargo run -p plumbline-ffi --features bindgen --bin plumbline-bindgen"
    );
}

#[test]
fn flag_bits_are_mirrored_by_the_shell() {
    let header = header_flags(&repo_file("crates/ffi/include/plumbline.h"));
    assert!(!header.is_empty(), "the generated header exports no flag bits at all");

    const PAINT: &str = "apps/web/src/reader/paint.ts";
    let web = assigned_flags(&repo_file(PAINT), "export const FLAG_");
    assert!(
        !web.is_empty(),
        "no flag-bit constants found in {PAINT} — the shell's mirror moved, so this guard is \
         checking nothing; point it at the new home"
    );
    for (name, value) in &web {
        assert_eq!(
            header.get(name),
            Some(value),
            "the shell declares flag bit {name} = {value}, and the C header exports {:?} under \
             that name. A shell's number must mirror an exported #define: add `pub const \
             PLUMBLINE_FLAG_{name}` to crates/ffi/src/lib.rs with its `const _: () = assert!(… \
             == core)` and regenerate the header, or the value in {PAINT} answers to nothing",
            header.get(name)
        );
    }

    const ROOT: &str = "apps/web/src";
    let files = repo_tree(ROOT, &["ts", "svelte"]);
    assert!(
        files.len() > 5,
        "only {} source files under {ROOT} — the shell's tree moved, so this guard is walking \
         almost nothing",
        files.len()
    );
    assert!(
        files.iter().any(|(p, _)| p.ends_with("reader/paint.ts")),
        "reader/paint.ts is not under {ROOT} any more — the flag-testing paint site moved out \
         of the walked tree; point this guard at its new root"
    );
    let mirrored = |operand: &str| operand.strip_prefix("FLAG_").is_some_and(|n| web.contains_key(n));
    let unchecked: Vec<String> = files
        .iter()
        .flat_map(|(path, src)| {
            unchecked_flag_tests(src, "&", &mirrored).into_iter().map(move |hit| format!("{path}:{hit}"))
        })
        .collect();
    assert!(
        unchecked.is_empty(),
        "the shell bit-tests `flags` against something that is not a mirror of an exported \
         #define — write `FLAG_<NAME>` for a bit that crates/ffi/src/lib.rs exports and the \
         header defines, or the value is hardcoded where nothing can check it: {unchecked:?}"
    );
}

#[test]
fn hymnal_round_trip_via_abi() {
    use std::ffi::CString;
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-hymnal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), KJV).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();
        std::fs::write(
            home.join("data").join("hymnal.json"),
            r##"{"format":"hymnal-v1","hymns":[
              {"id":"amazing-grace","number":14,"tune":"NEW BRITAIN","meter":"8.6.8.6","key":"G",
               "texts":{"en":{"title":"Amazing Grace","author":"John Newton","year":1779,
                 "stanzas":["A[G]mazing grace! how [C]sweet the [G]sound,\nThat [G]saved a [Em]wretch like [D]me!"],
                 "chorus":null}}},
              {"id":"ein-feste-burg","number":3,"tune":"EIN FESTE BURG","meter":"8.7.8.7.6.6.6.6.7","key":"C",
               "texts":{"de":{"title":"Ein feste Burg ist unser Gott","author":"Martin Luther",
                 "stanzas":["[C]Ein feste [G]Burg ist [C]unser Gott"],"chorus":"[F]Refrain [C]here"},
                "en":{"title":"A Mighty Fortress Is Our God","author":"Martin Luther",
                 "translator":"Frederick H. Hedge",
                 "stanzas":["[C]A mighty [G]fortress [C]is our God"],"chorus":null}}}
            ]}"##,
        )
        .unwrap();

        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open(home_c.as_ptr(), &mut err);
        assert!(err.is_null());
        assert!(!e.is_null());

        let ix: Value = serde_json::from_str(&take(plumbline_engine_hymnal_json(e)).unwrap()).unwrap();
        let hymns = ix["hymns"].as_array().unwrap();
        assert_eq!(hymns.len(), 2);
        assert_eq!(hymns[0]["id"], "ein-feste-burg");
        assert_eq!(hymns[1]["number"], 14);
        assert_eq!(
            hymns[0].as_object().unwrap().keys().collect::<Vec<_>>(),
            ["id", "meter", "number", "texts", "tune"]
        );
        assert_eq!(hymns[0]["texts"][0]["lang"], "de");
        assert_eq!(hymns[0]["texts"][0]["title"], "Ein feste Burg ist unser Gott");
        assert_eq!(hymns[0]["texts"][1]["lang"], "en");
        assert_eq!(hymns[0]["texts"][1]["title"], "A Mighty Fortress Is Our God");
        assert_eq!(hymns[1]["texts"][0]["firstLine"], "Amazing grace! how sweet the sound,");

        let g: Value =
            serde_json::from_str(&take(plumbline_engine_hymn_json(e, c"amazing-grace".as_ptr(), 0)).unwrap()).unwrap();
        assert_eq!(
            g.as_object().unwrap().keys().collect::<Vec<_>>(),
            ["id", "key", "meter", "number", "texts", "transpose", "transposedKey", "tune"]
        );
        assert_eq!((g["key"].as_str(), g["transposedKey"].as_str()), (Some("G"), Some("G")));
        let line0 = &g["texts"][0]["stanzas"][0]["lines"][0]["parts"];
        assert_eq!(line0[0]["chord"], Value::Null);
        assert_eq!(line0[0]["text"], "A");
        assert_eq!(line0[1]["chord"], "G");
        assert_eq!(line0[1]["text"], "mazing grace! how ");

        let up: Value =
            serde_json::from_str(&take(plumbline_engine_hymn_json(e, c"amazing-grace".as_ptr(), 3)).unwrap()).unwrap();
        assert_eq!((up["transpose"].as_i64(), up["transposedKey"].as_str()), (Some(3), Some("Bb")));
        let uline = &up["texts"][0]["stanzas"][0]["lines"][0]["parts"];
        assert_eq!(uline[1]["chord"], "Bb");
        assert_eq!(uline[2]["chord"], "Eb");
        let uline2 = &up["texts"][0]["stanzas"][0]["lines"][1]["parts"];
        assert_eq!(uline2[2]["chord"], "Gm");

        let burg: Value =
            serde_json::from_str(&take(plumbline_engine_hymn_json(e, c"ein-feste-burg".as_ptr(), 0)).unwrap()).unwrap();
        assert_eq!(burg["texts"][1]["lang"], "en");
        assert_eq!(burg["texts"][1]["translator"], "Frederick H. Hedge");
        assert_eq!(burg["texts"][0]["lang"], "de");
        assert_eq!(burg["texts"][0]["translator"], Value::Null);
        assert_eq!(burg["texts"][0]["chorus"]["lines"][0]["parts"][0]["chord"], "F");

        assert!(plumbline_engine_hymn_json(e, c"no-such-hymn".as_ptr(), 0).is_null());
        let far: Value =
            serde_json::from_str(&take(plumbline_engine_hymn_json(e, c"amazing-grace".as_ptr(), 15)).unwrap()).unwrap();
        assert_eq!(far["transposedKey"], "Bb", "15 semitones is 3");

        let favs = |e| -> Vec<String> {
            let v: Value = serde_json::from_str(&take(plumbline_engine_hymn_favourites_json(e)).unwrap()).unwrap();
            v["ids"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect()
        };
        assert!(favs(e).is_empty());
        let t1 = c"2026-11-01T10:00:00Z";
        let t2 = c"2026-11-01T11:00:00Z";
        assert!(plumbline_engine_hymn_favourite_set(e, c"ein-feste-burg".as_ptr(), true, t1.as_ptr()).is_null());
        assert!(plumbline_engine_hymn_favourite_set(e, c"amazing-grace".as_ptr(), true, t2.as_ptr()).is_null());
        assert_eq!(favs(e), ["ein-feste-burg", "amazing-grace"], "earliest star first, not book order");
        assert!(
            plumbline_engine_hymn_favourite_set(e, c"ein-feste-burg".as_ptr(), true, t2.as_ptr()).is_null(),
            "a double tap is a no-op"
        );
        assert!(plumbline_engine_hymn_favourite_set(e, c"ein-feste-burg".as_ptr(), false, t2.as_ptr()).is_null());
        assert_eq!(favs(e), ["amazing-grace"]);
        let records = plumbline_core::tombstone::load(&home);
        assert!(
            records.contains_key(&plumbline_core::tombstone::hymn_favourite("ein-feste-burg")),
            "unstarring records a deletion, or a restore stars it again: {records:?}"
        );
        assert!(
            !plumbline_engine_hymn_favourite_set(e, c"".as_ptr(), true, t2.as_ptr()).is_null(),
            "an empty id is refused"
        );
        let raw = std::fs::read_to_string(home.join(plumbline_core::hymnal::FAVOURITES_REL_PATH)).unwrap();
        assert!(raw.contains(plumbline_core::hymnal::FAVOURITES_FORMAT));

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

mod later;
