use super::*;

#[test]
fn the_prayer_list_round_trips_via_abi() {
    use crate::prayers::*;
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-prayers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), KJV).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();
        let home_c = std::ffi::CString::new(home.to_str().unwrap()).unwrap();
        let e = plumbline_engine_open(home_c.as_ptr(), ptr::null_mut());
        let list = |today: &std::ffi::CStr| -> Value {
            serde_json::from_str(&take(plumbline_engine_prayers_json(e, today.as_ptr())).unwrap()).unwrap()
        };
        let titles = |v: &Value| -> Vec<String> {
            v.as_array().unwrap().iter().map(|p| p["title"].as_str().unwrap().to_string()).collect()
        };
        let today = c"2026-11-21";
        let empty = list(today);
        assert!(empty["praying"].as_array().unwrap().is_empty() && empty["answered"].as_array().unwrap().is_empty());

        let t1 = c"2026-11-21T10:00:00Z";
        let t2 = c"2026-11-21T11:00:00Z";
        let (req, thanks) = (c"request", c"thanks");
        assert!(plumbline_engine_prayer_add(e, c"Exams".as_ptr(), req.as_ptr(), t1.as_ptr()).is_null());
        assert!(plumbline_engine_prayer_add(e, c"Anna's surgery".as_ptr(), req.as_ptr(), t2.as_ptr()).is_null());
        assert!(!plumbline_engine_prayer_add(e, c" ".as_ptr(), req.as_ptr(), t2.as_ptr()).is_null(), "no title");
        assert!(
            !plumbline_engine_prayer_add(e, c"x".as_ptr(), c"confession".as_ptr(), t2.as_ptr()).is_null(),
            "no type"
        );
        let v = list(today);
        assert_eq!(titles(&v["praying"]), ["Anna's surgery", "Exams"]);
        assert_eq!(
            v["praying"][1].as_object().unwrap().keys().collect::<Vec<_>>(),
            ["created", "id", "kind", "ongoing", "pinned", "prayedDays", "prayedToday", "title"]
        );
        assert_eq!(v["praying"][1]["kind"], "request");
        let kinds = v["kinds"].as_array().unwrap();
        assert_eq!(
            kinds.iter().map(|k| (k["id"].as_str().unwrap(), k["answerable"].as_bool().unwrap())).collect::<Vec<_>>(),
            [
                ("request", true),
                ("intercession", true),
                ("question", true),
                ("praise", false),
                ("thanks", false),
                ("lament", false),
                ("imprecation", true)
            ]
        );
        assert_eq!(v["confession"][0]["label"], "Ps 51:1\u{2013}4");
        assert_eq!(v["confession"][0]["verses"], serde_json::json!(["Ps 51:1", "Ps 51:2", "Ps 51:3", "Ps 51:4"]));
        assert_eq!(v["confession"][2]["verses"], serde_json::json!(["Heb 8:12"]));
        assert_eq!(
            (&kinds[3]["example"], &kinds[3]["exampleLabel"]),
            (&serde_json::json!("Ps 145:1"), &serde_json::json!("Ps 145:1\u{2013}3"))
        );
        assert_eq!(kinds[0]["exampleLabel"], "1Sam 1:11");
        let id_of = |v: &Value, k: usize| std::ffi::CString::new(v["praying"][k]["id"].as_str().unwrap()).unwrap();
        let (anna, exams) = (id_of(&v, 0), id_of(&v, 1));
        let pace = |today: &std::ffi::CStr| -> Vec<u64> {
            let v: Value =
                serde_json::from_str(&take(plumbline_engine_prayer_pace_json(e, today.as_ptr())).unwrap()).unwrap();
            v["windows"].as_array().unwrap().iter().map(|w| w["prayedDays"].as_u64().unwrap()).collect()
        };
        assert_eq!(pace(today), [0, 0, 0, 0, 0]);

        assert!(plumbline_engine_prayer_prayed(e, anna.as_ptr(), today.as_ptr()).is_null());
        assert!(plumbline_engine_prayer_prayed(e, anna.as_ptr(), today.as_ptr()).is_null());
        let v = list(today);
        assert_eq!(
            (&v["praying"][0]["prayedDays"], &v["praying"][0]["prayedToday"]),
            (&serde_json::json!(1), &serde_json::json!(true))
        );
        assert_eq!(list(c"2026-11-22")["praying"][0]["prayedToday"], false, "yesterday's prayer is not today's");
        assert_eq!(pace(today), [1, 1, 1, 1, 1]);
        assert_eq!(pace(c"2026-11-22"), [0, 1, 1, 1, 1], "yesterday's prayer is not today's");
        let all_days = || -> i64 {
            let v: Value =
                serde_json::from_str(&take(plumbline_engine_prayer_pace_json(e, today.as_ptr())).unwrap()).unwrap();
            v["windows"][4]["days"].as_i64().unwrap()
        };
        assert_eq!(all_days(), 1, "no start on file: the first prayer opens the window");
        let capped: Value =
            serde_json::from_str(&take(plumbline_engine_prayers_today_json(e, today.as_ptr(), 1)).unwrap()).unwrap();
        assert_eq!(capped["ids"], serde_json::json!([exams.to_str().unwrap()]));
        assert_eq!((&capped["total"], &capped["cap"]), (&serde_json::json!(2), &serde_json::json!(1)));
        let started = c"2026-08-14T12:00:00Z";
        assert!(take(crate::reading_map::plumbline_engine_reading_books_json(e, started.as_ptr())).is_some());
        assert_eq!(all_days(), 100);

        assert!(plumbline_engine_prayer_edit(e, exams.as_ptr(), c"Final exams".as_ptr(), thanks.as_ptr(), t2.as_ptr())
            .is_null());
        let v = list(today);
        assert_eq!(titles(&v["praying"]), ["Anna's surgery", "Final exams"]);
        assert_eq!(v["praying"][1]["kind"], "thanks");
        assert!(
            !plumbline_engine_prayer_answer(e, exams.as_ptr(), c"".as_ptr(), today.as_ptr(), t2.as_ptr()).is_null(),
            "thanks was answered"
        );

        assert!(plumbline_engine_prayer_answer(e, anna.as_ptr(), c"Went well".as_ptr(), today.as_ptr(), t2.as_ptr())
            .is_null());
        let v = list(today);
        assert_eq!(titles(&v["praying"]), ["Final exams"]);
        assert_eq!(v["answered"][0]["answer"], "Went well");
        assert_eq!(v["answered"][0]["answered"], "2026-11-21");
        assert_eq!(v["answered"][0]["prayedDays"], 1, "answering lost the days prayed");
        assert!(plumbline_engine_prayer_reopen(e, anna.as_ptr(), t2.as_ptr()).is_null());
        assert_eq!(list(today)["praying"].as_array().unwrap().len(), 2);

        assert_eq!(list(today)["praying"][0]["ongoing"], false);
        assert!(plumbline_engine_prayer_ongoing(e, anna.as_ptr(), t2.as_ptr()).is_null());
        let v = list(today);
        assert_eq!((titles(&v["praying"]).len(), &v["praying"][0]["ongoing"]), (2, &serde_json::json!(true)));
        assert!(
            !plumbline_engine_prayer_ongoing(e, exams.as_ptr(), t2.as_ptr()).is_null(),
            "thanks was marked ongoing"
        );

        let ids = |cap: u32| -> Vec<String> {
            let v: Value =
                serde_json::from_str(&take(plumbline_engine_prayers_today_json(e, today.as_ptr(), cap)).unwrap())
                    .unwrap();
            v["ids"].as_array().unwrap().iter().map(|i| i.as_str().unwrap().to_string()).collect()
        };
        let (anna_id, exams_id) = (anna.to_str().unwrap(), exams.to_str().unwrap());
        assert_eq!(ids(1), [exams_id]);
        assert!(plumbline_engine_prayer_pin(e, anna.as_ptr(), 1, t2.as_ptr()).is_null());
        assert_eq!(ids(1), [anna_id, exams_id], "a pinned prayer counted against the daily limit");
        assert!(plumbline_engine_prayer_pin(e, exams.as_ptr(), 1, t2.as_ptr()).is_null());
        let v = list(today);
        assert_eq!(titles(&v["praying"]), ["Anna's surgery", "Final exams"]);
        assert_eq!((&v["praying"][0]["pinned"], &v["praying"][1]["pinned"]), (&true.into(), &true.into()));
        assert!(plumbline_engine_prayer_pin(e, anna.as_ptr(), 0, t2.as_ptr()).is_null());
        let v = list(today);
        assert_eq!(titles(&v["praying"]), ["Final exams", "Anna's surgery"], "a pinned prayer did not lead the list");
        assert_eq!(ids(1), [exams_id, anna_id]);
        assert!(plumbline_engine_prayer_pin(e, exams.as_ptr(), 0, t2.as_ptr()).is_null());
        assert_eq!(ids(1), [exams_id]);

        assert!(plumbline_engine_prayer_delete(e, anna.as_ptr()).is_null());
        assert!(plumbline_engine_prayer_delete(e, anna.as_ptr()).is_null(), "a missing prayer is a success");
        assert_eq!(titles(&list(today)["praying"]), ["Final exams"]);
        let records = plumbline_core::tombstone::load(&home);
        assert!(
            records.contains_key(&plumbline_core::tombstone::prayer(anna.to_str().unwrap())),
            "a delete records a deletion, or a restore brings the prayer back: {records:?}"
        );

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn a_custom_plan_starts_from_spans_and_is_named_over_the_abi() {
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-custom-plan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), KJV).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();
        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let e = plumbline_engine_open(home_c.as_ptr(), ptr::null_mut());
        assert!(!e.is_null());
        let now = c"2026-11-01T12:00:00Z";

        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, now.as_ptr())).unwrap()).unwrap();
        let parts = v["parts"].as_array().unwrap();
        assert!(parts
            .iter()
            .any(|p| p["id"] == "prophets" && p["books"].as_array().unwrap().iter().any(|b| b == "Isa")));
        assert!(!parts.iter().any(|p| p["id"] == "bible"));
        assert!(parts.iter().all(|p| p["name"].as_str().is_some_and(|n| !n.is_empty())));

        let bad = take(plumbline_engine_plan_start_custom(e, c"not json".as_ptr(), 3, now.as_ptr())).unwrap();
        assert!(bad.starts_with('!'), "{bad}");
        let empty = take(plumbline_engine_plan_start_custom(e, c"[[\"Rev\",1,22]]".as_ptr(), 3, now.as_ptr())).unwrap();
        assert!(empty.starts_with('!'), "no chapter the corpus has: {empty}");
        let zero = take(plumbline_engine_plan_start_custom(e, c"[[\"John\",3,3]]".as_ptr(), 0, now.as_ptr())).unwrap();
        assert!(zero.starts_with('!'), "{zero}");
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, now.as_ptr())).unwrap()).unwrap();
        assert_eq!(v["running"].as_array().unwrap().len(), 0);

        let id = take(plumbline_engine_plan_start_custom(e, c"[[\"John\",1,99]]".as_ptr(), 1, now.as_ptr())).unwrap();
        assert!(id.starts_with("custom-"), "{id}");
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, now.as_ptr())).unwrap()).unwrap();
        let run = &v["running"][0];
        assert_eq!(run["id"], id);
        assert_eq!(run["kind"], "schedule");
        assert_eq!(run["class"], Value::Null, "no class: custom plans run beside anything");
        assert_eq!(run["name"], "John · 1 day", "the whole book is its name");
        assert_eq!(run["today"]["chapters"].as_array().unwrap().len(), 3);
        assert_eq!(run["scheduleProgress"], serde_json::json!([0, 1]));
        let id2 = take(plumbline_engine_plan_start_custom(e, c"[[\"John\",3,3]]".as_ptr(), 5, now.as_ptr())).unwrap();
        assert!(id2.starts_with("custom-") && id2 != id);
        assert!(plumbline_engine_plan_start(e, c"nt-90".as_ptr(), now.as_ptr()).is_null());
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, now.as_ptr())).unwrap()).unwrap();
        assert_eq!(v["running"].as_array().unwrap().len(), 3);
        let two = v["running"].as_array().unwrap().iter().find(|p| p["id"] == id2).unwrap();
        assert_eq!(two["name"], "John 3 · 5 days");
        assert_eq!(two["scheduleProgress"], serde_json::json!([0, 1]));
        let nt = v["running"].as_array().unwrap().iter().find(|p| p["id"] == "nt-90").unwrap();
        assert_eq!(nt.get("name"), None);
        let dir = home.join("plans");
        let file = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .find(|f| f.file_name().to_str().unwrap().contains(&id))
            .unwrap();
        let text = std::fs::read_to_string(file.path()).unwrap();
        assert!(text.contains(r#""scope":"spans""#) && text.contains(r#"["John",1,99]"#), "{text}");
        assert!(plumbline_engine_plan_stop(e, CString::new(id.clone()).unwrap().as_ptr()).is_null());
        let v: Value = serde_json::from_str(&take(plumbline_engine_plans_json(e, now.as_ptr())).unwrap()).unwrap();
        assert_eq!(v["running"].as_array().unwrap().len(), 2);

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn hymnal_absent_is_empty_book() {
    unsafe {
        let e = open();
        let ix: Value = serde_json::from_str(&take(plumbline_engine_hymnal_json(e)).unwrap()).unwrap();
        assert_eq!(ix["hymns"].as_array().unwrap().len(), 0);
        plumbline_engine_free(e);
    }
}

#[test]
fn hymnal_arriving_after_open_is_not_cached_empty() {
    use std::ffi::CString;
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-hymnal-late-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), KJV).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();

        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open(home_c.as_ptr(), &mut err);
        assert!(err.is_null());
        assert!(!e.is_null());

        let before: Value = serde_json::from_str(&take(plumbline_engine_hymnal_json(e)).unwrap()).unwrap();
        assert_eq!(before["hymns"].as_array().unwrap().len(), 0);

        std::fs::write(
            home.join("data").join("hymnal.json"),
            r#"{"format":"hymnal-v1","hymns":[{"id":"amazing-grace","number":14,"tune":"NEW BRITAIN","meter":"8.6.8.6","key":"G","texts":{"en":{"title":"Amazing Grace","author":"John Newton","stanzas":["A[G]mazing grace"],"chorus":null}}}]}"#,
        )
        .unwrap();

        let after: Value = serde_json::from_str(&take(plumbline_engine_hymnal_json(e)).unwrap()).unwrap();
        assert_eq!(after["hymns"].as_array().unwrap().len(), 1, "a late hymnal must fill on re-fetch");
        assert!(!plumbline_engine_hymn_json(e, c"amazing-grace".as_ptr(), 0).is_null());

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn the_catalogue_crosses_the_abi_whole_and_falls_back_to_english() {
    unsafe {
        let en: Value =
            serde_json::from_str(&take(plumbline_i18n_catalog_json(c"en".as_ptr(), ptr::null())).unwrap()).unwrap();
        assert_eq!(en["lang"], "en");
        let strings = en["strings"].as_object().unwrap();
        assert!(strings.len() > 20, "the English catalogue looks empty: {} keys", strings.len());
        assert_eq!(strings["nav.read"], "Read");

        let langs = en["languages"].as_array().unwrap();
        assert!(langs.iter().any(|l| l["code"] == "en" && l["endonym"] == "English" && l["name"] == "English"));
        assert!(langs.iter().any(|l| l["code"] == "de" && l["endonym"] == "Deutsch" && l["name"] == "German"));

        let de: Value =
            serde_json::from_str(&take(plumbline_i18n_catalog_json(c"de".as_ptr(), ptr::null())).unwrap()).unwrap();
        assert_eq!(de["lang"], "de");
        let de_strings = de["strings"].as_object().unwrap();
        for k in strings.keys() {
            assert!(de_strings.contains_key(k), "the German catalogue is missing {k}");
        }

        for (asked, want) in [
            ("de-CH", "de"),
            ("de_AT", "de"),
            ("en-GB", "en"),
            ("fr-CA", "fr"),
            ("zh-TW", "zht"),
            ("zh-CN", "zhs"),
            ("it", "en"),
            ("", "en"),
        ] {
            let cs = CString::new(asked).unwrap();
            let got: Value =
                serde_json::from_str(&take(plumbline_i18n_catalog_json(cs.as_ptr(), ptr::null())).unwrap()).unwrap();
            assert_eq!(got["lang"], want, "{asked:?} should resolve to {want}");
        }

        let device_wins: Value =
            serde_json::from_str(&take(plumbline_i18n_catalog_json(ptr::null(), c"de-DE".as_ptr())).unwrap()).unwrap();
        assert_eq!(device_wins["lang"], "de");
        let choice_wins: Value =
            serde_json::from_str(&take(plumbline_i18n_catalog_json(c"en".as_ptr(), c"de-DE".as_ptr())).unwrap())
                .unwrap();
        assert_eq!(choice_wins["lang"], "en");

        let none: Value =
            serde_json::from_str(&take(plumbline_i18n_catalog_json(ptr::null(), ptr::null())).unwrap()).unwrap();
        assert_eq!(none["lang"], "en");
    }
}

#[test]
#[ignore]
fn german_corpus_opens_at_the_kjv_addresses_and_reads_german() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !repo.join("data/luther1912.jsonl").exists() {
        eprintln!("no data/luther1912.jsonl in this checkout — skipping");
        return;
    }
    let home = CString::new(repo.to_str().unwrap()).unwrap();

    unsafe {
        let _ = take(plumbline_i18n_set_language(c"de".as_ptr(), ptr::null()));
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open(home.as_ptr(), &mut err);
        assert!(!e.is_null(), "German open failed: {:?}", opt_str(err));

        let v: Value =
            serde_json::from_str(&take(plumbline_engine_verse_json(e, c"John 3:16".as_ptr())).unwrap()).unwrap();
        let body = v["body"].as_str().unwrap();
        assert!(body.contains("Gott"), "John 3:16 is not German: {body}");
        assert!(!body.contains("God so loved"), "John 3:16 came back in English: {body}");

        let toc: Value = serde_json::from_str(&take(plumbline_engine_toc_json(e)).unwrap()).unwrap();
        let books = toc["books"].as_array().unwrap();
        assert_eq!(books.len(), 66);
        assert_eq!(books.iter().find(|b| b["id"] == "Gen").unwrap()["name"], "1. Mose");
        assert_eq!(books.iter().find(|b| b["id"] == "Ps").unwrap()["chapters"], 150);
        assert_eq!(books.iter().find(|b| b["id"] == "Mal").unwrap()["chapters"], 4, "Malachi keeps the KJV's 4");
        assert_eq!(books.iter().find(|b| b["id"] == "Joel").unwrap()["chapters"], 3, "Joel keeps the KJV's 3");

        let _ = take(plumbline_engine_load_core_data(e));
        assert!(!plumbline_engine_akjv_available(e), "the KJV overlay was offered over German text");
        let verse: Value =
            serde_json::from_str(&take(plumbline_engine_verse_json(e, c"John 3:16".as_ptr())).unwrap()).unwrap();
        assert!(verse["body"].as_str().unwrap().contains("Gott"));
        let tagged = (0..8).find(|i| {
            let w: Value =
                serde_json::from_str(&take(plumbline_engine_token_json(e, c"John 3:16".as_ptr(), *i)).unwrap())
                    .unwrap();
            w["strongs"].as_array().is_some_and(|a| !a.is_empty())
        });
        let tagged = tagged.expect("no tagged token in the first 8 of German John 3:16 — did the merge run?");

        let blocks = take(plumbline_engine_word_study_blocks_json(e, c"John 3:16".as_ptr(), tagged)).unwrap();
        for english in ["Renderings", "same root"] {
            assert!(!blocks.contains(english), "KJV-token evidence {english:?} reached a German reader: {blocks}");
        }
        assert!(blocks.contains("occ:"), "the German study card has no concordance link: {blocks}");
        for label in ["＋ tag verse", "＋ add to thread", "your note", "cross-references ("] {
            assert!(!blocks.contains(label), "the study panel's English label {label:?} reached a German reader");
        }
        assert!(
            blocks.contains(&plumbline_core::i18n::t(plumbline_core::i18n::Lang::De, "panel.tagVerse", &[])),
            "the German study card has no German tag action: {blocks}"
        );

        let mal = take(plumbline_engine_word_study_blocks_json(e, c"Mal 4:1".as_ptr(), 0)).unwrap();
        assert!(mal.contains("3,19"), "Maleachi 4,1 does not say what a printed German Bible calls it: {mal}");
        assert!(mal.contains("Luther"), "the annotation does not say whose numbering it is: {mal}");
        assert!(!blocks.contains("Luther "), "John 3:16 was annotated with a numbering that does not differ: {blocks}");

        plumbline_engine_free(e);
        let _ = take(plumbline_i18n_set_language(c"en".as_ptr(), ptr::null()));
    }
}

#[test]
#[ignore]
fn spanish_corpus_opens_at_the_kjv_addresses_and_reads_spanish() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !repo.join("data/rv1909.jsonl").exists() {
        eprintln!("no data/rv1909.jsonl in this checkout — skipping");
        return;
    }
    let home = CString::new(repo.to_str().unwrap()).unwrap();

    unsafe {
        let _ = take(plumbline_i18n_set_language(c"es".as_ptr(), ptr::null()));
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open(home.as_ptr(), &mut err);
        assert!(!e.is_null(), "Spanish open failed: {:?}", opt_str(err));

        let v: Value =
            serde_json::from_str(&take(plumbline_engine_verse_json(e, c"John 3:16".as_ptr())).unwrap()).unwrap();
        let body = v["body"].as_str().unwrap();
        assert!(body.contains("Dios"), "John 3:16 is not Spanish: {body}");
        assert!(!body.contains("God so loved"), "John 3:16 came back in English: {body}");

        let toc: Value = serde_json::from_str(&take(plumbline_engine_toc_json(e)).unwrap()).unwrap();
        let books = toc["books"].as_array().unwrap();
        assert_eq!(books.len(), 66);
        assert_eq!(books.iter().find(|b| b["id"] == "Gen").unwrap()["name"], "Génesis");
        assert_eq!(books.iter().find(|b| b["id"] == "Ps").unwrap()["chapters"], 150);
        assert_eq!(books.iter().find(|b| b["id"] == "Joel").unwrap()["chapters"], 3);

        let _ = take(plumbline_engine_load_core_data(e));
        assert!(!plumbline_engine_akjv_available(e), "the KJV modernization was offered over Spanish text");

        let tagged = (0..8)
            .find(|i| {
                let w: Value =
                    serde_json::from_str(&take(plumbline_engine_token_json(e, c"John 3:16".as_ptr(), *i)).unwrap())
                        .unwrap();
                w["strongs"].as_array().is_some_and(|a| !a.is_empty())
            })
            .expect("no tagged token in the first 8 of Spanish John 3:16 — did the build carry the <w> markup?");

        let blocks = take(plumbline_engine_word_study_blocks_json(e, c"John 3:16".as_ptr(), tagged)).unwrap();
        for english in ["Renderings", "same root"] {
            assert!(!blocks.contains(english), "KJV-token evidence {english:?} reached a Spanish reader: {blocks}");
        }
        assert!(blocks.contains("occ:"), "the Spanish study card has no concordance link: {blocks}");
        assert!(
            blocks.contains(&plumbline_core::i18n::t(plumbline_core::i18n::Lang::Es, "panel.tagVerse", &[])),
            "the Spanish study card has no Spanish tag action: {blocks}"
        );

        for prose in ["asignando una razón", "assigning a reason"] {
            assert!(!blocks.contains(prose), "a dictionary definition reached the study card: {blocks}");
        }

        let mal = take(plumbline_engine_word_study_blocks_json(e, c"Mal 4:1".as_ptr(), 0)).unwrap();
        assert!(!mal.contains("Luther"), "a Spanish reader was told what a German Bible prints: {mal}");
        assert!(!mal.contains("3,19"), "Malaquías 4:1 was annotated with a numbering Spanish does not use: {mal}");

        plumbline_engine_free(e);
        let _ = take(plumbline_i18n_set_language(c"en".as_ptr(), ptr::null()));
    }
}

#[test]
#[ignore]
fn a_german_word_study_shows_no_dictionary_prose() {
    let home = std::env::temp_dir().join(format!("plumbline-ffi-de-lex-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join("data")).unwrap();
    std::fs::write(
        home.join("data").join("luther1912.jsonl"),
        concat!(
            r#"{"format":"overlay-kjv-canonical","source":"toy","tokenization":"luther1912-tok1","verses":1}"#,
            "\n",
            r#"{"b":"John","c":3,"v":16,"t":[["","Also","",[],0],["","Gott","",["G2316"],0]]}"#,
            "\n",
        ),
    )
    .unwrap();
    std::fs::write(home.join("data").join("kjv.jsonl"), KJV).unwrap();
    std::fs::write(
        home.join("data").join("strongs-de.json"),
        r#"{"G2316":{"lemma":"θεός","strongs_def":"Gott, Gottheit","kjv_def":"Gott, Gottes"}}"#,
    )
    .unwrap();
    std::fs::write(
        home.join("data").join("strongs.json"),
        r#"{"G2316":{"lemma":"θεός","strongs_def":"a deity","kjv_def":"God"}}"#,
    )
    .unwrap();

    let home_c = CString::new(home.to_str().unwrap()).unwrap();
    unsafe {
        let _ = take(plumbline_i18n_set_language(c"de".as_ptr(), ptr::null()));
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open(home_c.as_ptr(), &mut err);
        assert!(!e.is_null(), "German open failed: {:?}", opt_str(err));

        let blocks = take(plumbline_engine_word_study_blocks_json(e, c"John 3:16".as_ptr(), 1)).unwrap();
        for prose in ["Gott, Gottheit", "Gott, Gottes", "a deity", "Luther:"] {
            assert!(!blocks.contains(prose), "dictionary prose {prose:?} reached the study card: {blocks}");
        }
        assert!(blocks.contains("θεός"), "the original word is missing: {blocks}");
        assert!(blocks.contains("occ:G2316"), "the way to the word's verses is missing: {blocks}");

        let link: Value = serde_json::from_str(
            &take(plumbline_route_link_json(c"ext:https://github.com/glendonjklassen/plumbline/issues".as_ptr()))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(link["verb"], "external");
        assert_eq!(link["url"], "https://github.com/glendonjklassen/plumbline/issues");
        assert!(
            take(plumbline_route_link_json(c"ext:javascript:alert(1)".as_ptr())).is_none(),
            "a non-https ext: link parsed"
        );

        plumbline_engine_free(e);
        let _ = take(plumbline_i18n_set_language(c"en".as_ptr(), ptr::null()));
    }
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_second_engine_opens_a_named_language_and_never_substitutes_english() {
    use std::ffi::CString;
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-lang-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), KJV).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();
        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let mut err: *mut c_char = ptr::null_mut();

        let de = CString::new("de").unwrap();
        let alt = plumbline_engine_open_lang(home_c.as_ptr(), de.as_ptr(), &mut err);
        assert!(alt.is_null(), "a missing text must not open");
        assert!(!err.is_null(), "and the shell must be told why, so it can offer the download");
        plumbline_string_free(err);
        err = ptr::null_mut();

        let zz = CString::new("zz").unwrap();
        assert!(plumbline_engine_open_lang(home_c.as_ptr(), zz.as_ptr(), &mut err).is_null());
        assert!(take(err).unwrap().contains("zz"));
        err = ptr::null_mut();

        let luther = KJV.replacen(plumbline_core::canon::TOKENIZATION_VERSION, "luther1912-tok1", 1);
        std::fs::write(home.join("data").join("luther1912.jsonl"), &luther).unwrap();
        let alt = plumbline_engine_open_lang(home_c.as_ptr(), de.as_ptr(), &mut err);
        assert!(err.is_null(), "{:?}", take(err));
        assert!(!alt.is_null(), "the German text is present and must open");

        let v = take(plumbline_engine_verse_json(alt, c"John 3:16".as_ptr())).unwrap();
        assert!(!v.is_empty(), "the alt engine must serve verses");

        let en = plumbline_engine_open(home_c.as_ptr(), &mut err);
        assert!(!en.is_null());
        assert!(!take(plumbline_engine_toc_json(en)).unwrap().is_empty());
        assert!(!take(plumbline_engine_toc_json(alt)).unwrap().is_empty());

        plumbline_engine_free(alt);
        plumbline_engine_free(en);
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn the_registry_and_the_wire_describe_the_same_languages() {
    let registry: serde_json::Value = serde_json::from_str(&plumbline_core::i18n::registry_json()).unwrap();
    let rows = registry["languages"].as_array().unwrap();
    assert_eq!(rows.len(), plumbline_core::i18n::Lang::COUNT);

    for lang in plumbline_core::i18n::Lang::ALL {
        let row = rows.iter().find(|r| r["code"] == lang.code()).expect("language missing from the registry");
        let wire = serde_json::to_value(super::wire::language_to_wire(lang)).unwrap();
        for key in ["code", "endonym", "rtl"] {
            assert_eq!(
                row[key],
                wire[key],
                "{} disagrees about {key}: registry {} vs wire {}",
                lang.code(),
                row[key],
                wire[key]
            );
        }
        assert_eq!(row["name"], wire["name"], "{} disagrees about its English name", lang.code());
        assert_eq!(row["label"], wire["bible"], "{} disagrees about which Bible it reads", lang.code());
    }
}

#[test]
fn memory_today_via_abi() {
    use crate::memory_today::plumbline_engine_memory_today_json;
    unsafe {
        let c = |s: &str| CString::new(s).unwrap();
        let home = std::env::temp_dir().join(format!("plumbline-ffi-memtoday-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), KJV).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();
        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open(home_c.as_ptr(), &mut err);
        assert!(err.is_null() && !e.is_null());
        let stamp = c("2026-01-01T12:00:00Z");

        let q: Value =
            serde_json::from_str(&take(plumbline_engine_memory_today_json(e, stamp.as_ptr(), 2)).unwrap()).unwrap();
        assert_eq!(q["refs"].as_array().unwrap().len(), 0);
        assert_eq!(
            (q["dueTotal"].as_u64(), q["reviewedToday"].as_u64(), q["cap"].as_u64()),
            (Some(0), Some(0), Some(2))
        );

        assert!(plumbline_engine_memory_add(e, c("John 3:18").as_ptr(), stamp.as_ptr()).is_null());
        assert!(plumbline_engine_memory_add(e, c("John 3:16").as_ptr(), stamp.as_ptr()).is_null());
        let q: Value =
            serde_json::from_str(&take(plumbline_engine_memory_today_json(e, stamp.as_ptr(), 1)).unwrap()).unwrap();
        assert_eq!(q["refs"], serde_json::json!(["John 3:16"]));
        assert_eq!(q["dueTotal"], 2);
        let q: Value =
            serde_json::from_str(&take(plumbline_engine_memory_today_json(e, stamp.as_ptr(), 0)).unwrap()).unwrap();
        assert_eq!(q["refs"].as_array().unwrap().len(), 2);

        assert!(plumbline_engine_memory_grade(e, c("John 3:16").as_ptr(), c("good").as_ptr(), stamp.as_ptr()).is_null());
        let q: Value =
            serde_json::from_str(&take(plumbline_engine_memory_today_json(e, stamp.as_ptr(), 1)).unwrap()).unwrap();
        assert_eq!(q["refs"].as_array().unwrap().len(), 0);
        assert_eq!((q["dueTotal"].as_u64(), q["reviewedToday"].as_u64()), (Some(1), Some(1)));

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn word_usage_reads_the_real_index() {
    unsafe {
        let e = open();
        let eng = &*e;
        let u = panel::PanelSource::word_usage(eng, "God", "all", 0).expect("the index builds on demand natively");
        assert_eq!(u.total, 1);
        assert_eq!(u.in_scope, 1);
        assert_eq!((u.ot, u.nt), (0, 1));
        assert_eq!(u.books.len(), 1);
        assert_eq!(u.books[0].0, "John");
        assert_eq!(u.books[0].2, 1);
        assert_eq!(u.pages, 1);

        let line = &u.lines[0];
        assert_eq!(line.refkey, "John 3:16");
        let joined: String = line.segs.iter().map(|(t, _)| t.as_str()).collect();
        assert_eq!(joined, "For God so loved the world.");
        let hits: Vec<&str> = line.segs.iter().filter(|(_, h)| *h).map(|(t, _)| t.as_str()).collect();
        assert_eq!(hits, ["God"]);

        let folded = panel::PanelSource::word_usage(eng, "god", "all", 0).unwrap();
        assert_eq!(folded.total, 1);

        let ot = panel::PanelSource::word_usage(eng, "God", "ot", 0).unwrap();
        assert_eq!(ot.in_scope, 0);
        assert!(ot.lines.is_empty());

        let lens = panel::PanelSource::code_usage(eng, "G25", "all", 0, false).unwrap();
        assert_eq!(lens.total, 1);
        let line = &lens.lines[0];
        assert_eq!(line.refkey, "John 3:16");
        let joined: String = line.segs.iter().map(|(t, _)| t.as_str()).collect();
        assert_eq!(joined, "For God so loved the world.");
        let hits: Vec<&str> = line.segs.iter().filter(|(_, h)| *h).map(|(t, _)| t.as_str()).collect();
        assert_eq!(hits, ["loved"]);

        plumbline_engine_free(e);
    }
}

#[test]
fn code_usage_folds_in_the_derivation_family_only_when_asked() {
    const KJV2: &str = concat!(
        r#"{"format":"x","tokenization":"kjv1769-tok2","verses":2}"#,
        "\n",
        r#"{"b":"John","c":3,"t":[["","God","",["G2316"],0],["","so","",[],0],["","loved","",["G25"],0]],"v":16}"#,
        "\n",
        r#"{"b":"1John","c":4,"t":[["","God","",["G2316"],0],["","is","",[],0],["","love",".",["G26"],0]],"v":8}"#,
    );
    const STRONGS2: &str = r#"{
      "G2316":{"lemma":"θεός","xlit":"theos"},
      "G25":{"lemma":"ἀγαπάω","xlit":"agapaō","derivation":"perhaps from (much) (or compare G5689);"},
      "G26":{"lemma":"ἀγάπη","xlit":"agapē","derivation":"from G25 (ἀγαπάω);"}
    }"#;
    const DERIVATIONS2: &str = r#"{"format":"plumbline-strongs-derivations-v1","entries":{"G26":["G25"]}}"#;
    unsafe {
        let mut err: *mut c_char = ptr::null_mut();
        let bare =
            plumbline_engine_open_from_bytes(KJV2.as_ptr(), KJV2.len(), STRONGS2.as_ptr(), STRONGS2.len(), &mut err);
        assert!(err.is_null() && !bare.is_null(), "{:?}", take(err));
        assert_eq!(panel::PanelSource::code_family(&*bare, "G26"), ["G26"], "no file, no family");
        plumbline_engine_free(bare);

        let home = std::env::temp_dir().join(format!("plumbline-ffi-families-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), KJV2).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS2).unwrap();
        std::fs::write(home.join("data").join("derivation-families.json"), DERIVATIONS2).unwrap();
        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let e = plumbline_engine_open(home_c.as_ptr(), &mut err);
        assert!(err.is_null() && !e.is_null(), "{:?}", take(err));
        let eng = &*e;
        assert_eq!(panel::PanelSource::code_family(eng, "G25"), ["G25", "G26"]);
        assert_eq!(panel::PanelSource::code_family(eng, "G26"), ["G25", "G26"]);
        assert_eq!(panel::PanelSource::code_family(eng, "G2316"), ["G2316"]);

        for (code, verse, hit) in [("G25", "John 3:16", "loved"), ("G26", "1John 4:8", "love")] {
            let lens = panel::PanelSource::code_usage(eng, code, "all", 0, false).unwrap();
            assert_eq!(lens.total, 1, "{code}");
            assert_eq!(lens.lines[0].refkey, verse);
            let hits: Vec<String> =
                lens.lines.iter().flat_map(|l| l.segs.iter().filter(|(_, h)| *h).map(|(t, _)| t.clone())).collect();
            assert_eq!(hits, [hit], "{code}");
        }
        for code in ["G25", "G26"] {
            let lens = panel::PanelSource::code_usage(eng, code, "all", 0, true).unwrap();
            assert_eq!(lens.total, 2, "{code}");
            let hits: Vec<String> =
                lens.lines.iter().flat_map(|l| l.segs.iter().filter(|(_, h)| *h).map(|(t, _)| t.clone())).collect();
            assert_eq!(hits, ["loved", "love"], "{code}");
        }
        for family in [false, true] {
            let solo = panel::PanelSource::code_usage(eng, "G2316", "all", 0, family).unwrap();
            assert_eq!(solo.total, 2);
        }

        let chip = panel::PanelSource::chip(eng, "G26");
        assert_eq!((chip.lemma.as_deref(), chip.xlit.as_deref()), (Some("ἀγάπη"), Some("agapē")));
        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

const DEVOTIONALS: &str = r#"{
  "format":"devotional-v1",
  "devotionals":[
    {"id":"english-only","days":1,"newBeliever":true,"sections":[],
     "texts":{"en":{"name":"First Steps","closing":["."]}},
     "entries":[{"day":1,"scripture":[],"texts":{"en":{"title":"t","reflection":["r"],"activity":"a"}}}]},
    {"id":"also-german","days":1,"newBeliever":false,"sections":[],
     "texts":{"en":{"name":"Both","closing":["."]},"de":{"name":"Beide","closing":["."]}},
     "entries":[{"day":1,"scripture":[],
       "texts":{"en":{"title":"t","reflection":["r"],"activity":"a"},
                "de":{"title":"t","reflection":["r"],"activity":"a"}}}]}
  ]}"#;

#[test]
fn share_palette_options_and_link_via_abi() {
    use std::ffi::CString;
    let _lang = LANG.read().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let c = |s: &str| CString::new(s).unwrap();
        let home = std::env::temp_dir().join(format!("plumbline-ffi-share-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), KJV).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();
        std::fs::write(home.join("data").join("devotional.json"), DEVOTIONALS).unwrap();
        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open(home_c.as_ptr(), &mut err);
        assert!(err.is_null());
        assert!(!e.is_null());

        let options = |lang: &str| -> Value {
            let raw = take(plumbline_engine_share_options_json(e, c(lang).as_ptr(), c("en").as_ptr())).unwrap();
            serde_json::from_str(&raw).unwrap()
        };
        let find = |v: &Value, key: &str, id: &str| -> Value {
            v[key].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap_or_else(|| panic!("{key}/{id}")).clone()
        };

        let en = options("en");
        assert_eq!(en["lang"], "en");
        assert_eq!(en["languages"].as_array().unwrap().len(), 9);
        let codes: Vec<&str> =
            en["languages"].as_array().unwrap().iter().map(|l| l["code"].as_str().unwrap()).collect();
        assert!(codes.contains(&"pa") && codes.contains(&"ar") && codes.contains(&"zht"), "{codes:?}");
        let de_row = en["languages"].as_array().unwrap().iter().find(|l| l["code"] == "de").unwrap();
        assert_eq!(de_row["endonym"], "Deutsch");
        assert_eq!(de_row["exonym"], "German");

        assert_eq!(options("pa-IN")["lang"], "pa");
        assert_eq!(options("xx")["lang"], "en");

        for lang in ["en", "ar", "zht"] {
            let o = options(lang);
            assert_eq!(o["threads"].as_array().unwrap().len(), 4, "{lang}");
            assert_eq!(find(&o, "threads", "Romans Road")["available"], true, "Romans Road in {lang}");
            assert_eq!(find(&o, "threads", "How to Be Saved")["available"], true, "How to Be Saved in {lang}");
            assert_eq!(find(&o, "threads", "Wie man gerettet wird")["available"], true, "German walk in {lang}");
        }
        let pa = options("pa");
        assert_eq!(pa["gospelDefault"], thread::GOSPEL_DEFAULT);
        assert_eq!(find(&pa, "threads", "Romans Road")["gospel"], false);
        assert_eq!(find(&pa, "threads", "Romans Road")["targetLabel"], "Romans Road");
        let cap = pa["captions"]["scanTarget"].as_str().unwrap();
        assert!(cap.contains("{name}") && cap.contains("ਸਕੈਨ"), "Punjabi template with the slot kept: {cap}");
        assert!(pa["captions"]["scanApp"].as_str().unwrap().contains("Plumbline"));
        assert_eq!(options("en")["captions"]["scanTarget"], "Scan to open {name}");
        let ar = options("ar");
        let ar_row = ar["languages"].as_array().unwrap().iter().find(|l| l["code"] == "ar").unwrap();
        assert_eq!(ar_row["rtl"], true);
        assert_eq!(de_row["rtl"], false);
        assert_eq!(find(&options("de"), "devotionals", "also-german")["targetLabel"], "Beide");

        assert_eq!(en["devotionals"].as_array().unwrap().len(), 2);
        assert_eq!(find(&en, "devotionals", "english-only")["available"], true);
        assert_eq!(find(&en, "devotionals", "also-german")["available"], true);
        let de = options("de");
        assert_eq!(de["devotionals"].as_array().unwrap().len(), 2, "still listed, not filtered out");
        assert_eq!(find(&de, "devotionals", "english-only")["available"], false, "not translated into German");
        assert_eq!(find(&de, "devotionals", "also-german")["available"], true);
        assert_eq!(find(&de, "devotionals", "also-german")["label"], "Both");
        assert_eq!(find(&de, "devotionals", "english-only")["label"], "First Steps");

        let req = serde_json::json!({
            "lang": "pa",
            "thread": "Romans Road",
            "church": {"name": "Grace Bible Church"},
        })
        .to_string();
        let built: Value = serde_json::from_str(&take(plumbline_share_url_json(c(&req).as_ptr())).unwrap()).unwrap();
        let url = built["url"].as_str().unwrap();
        assert!(url.contains("lang=pa"), "{url}");
        assert!(url.contains("thread=Romans+Road"), "{url}");
        assert!(url.contains("church=Grace+Bible+Church"), "{url}");
        assert_eq!(built["hasChurch"], true);

        let plain: Value = serde_json::from_str(&take(plumbline_share_url_json(c("{}").as_ptr())).unwrap()).unwrap();
        assert_eq!(plain["url"], "https://plumblinebible.org/");
        assert_eq!(plain["hasChurch"], false);

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}

const FORMS_KJV: &str = concat!(
    r#"{"format":"x","tokenization":"kjv1769-tok2","verses":3}"#,
    "\n",
    r#"{"b":"John","c":3,"t":[["","The","",[],0],["","ruler","",["G758"],0]],"v":1}"#,
    "\n",
    r#"{"b":"John","c":3,"t":[["","The","",[],0],["","rulers","",["G758"],0]],"v":2}"#,
    "\n",
    r#"{"b":"John","c":3,"t":[["","A","",[],0],["","shepherd","",["H7462"],0]],"v":3}"#,
);

#[test]
fn the_word_card_answers_with_every_form_of_the_word() {
    use std::ffi::CString;
    unsafe {
        let home = std::env::temp_dir().join(format!("plumbline-ffi-stem-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(home.join("data").join("kjv.jsonl"), FORMS_KJV).unwrap();
        std::fs::write(home.join("data").join("strongs.json"), STRONGS).unwrap();
        let home_c = CString::new(home.to_str().unwrap()).unwrap();
        let mut err: *mut c_char = ptr::null_mut();
        let e = plumbline_engine_open(home_c.as_ptr(), &mut err);
        assert!(err.is_null());
        let eng = &*e;

        for form in ["ruler", "rulers"] {
            let u = panel::PanelSource::word_usage(eng, form, "all", 0).expect("index builds natively");
            assert_eq!(u.total, 2, "{form}: both forms counted");
            let refs: Vec<&str> = u.lines.iter().map(|l| l.refkey.as_str()).collect();
            assert_eq!(refs, ["John 3:1", "John 3:2"], "{form}");
            let hits: Vec<Vec<&str>> =
                u.lines.iter().map(|l| l.segs.iter().filter(|(_, h)| *h).map(|(t, _)| t.as_str()).collect()).collect();
            assert_eq!(hits, vec![vec!["ruler"], vec!["rulers"]], "{form}: both forms highlight");
        }

        let one = panel::PanelSource::word_usage(eng, "shepherd", "all", 0).unwrap();
        assert_eq!(one.total, 1);

        plumbline_engine_free(e);
        let _ = std::fs::remove_dir_all(&home);
    }
}
