use super::*;
use crate::corpus::FLAG_TITLE;
use crate::reference::VRef;
use std::collections::BTreeMap;

fn tables() -> (Canons, Maps) {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let read = |n: &str| std::fs::read_to_string(data.join(n)).expect("the numbering tables are in data/");
    (Canons::parse(&read("sword-canons.json")).unwrap(), Maps::parse(&read("versification-maps.json")).unwrap())
}

fn slots(books: &[(String, Vec<u16>)], texts: &BTreeMap<(String, u16, u16), String>) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = vec![Vec::new(), Vec::new()];
    for (book, chapters) in books {
        out.push(Vec::new());
        for (ci, &count) in chapters.iter().enumerate() {
            out.push(Vec::new());
            for v in 1..=count {
                let text = texts.get(&(book.clone(), ci as u16 + 1, v)).cloned().unwrap_or_default();
                out.push(text.into_bytes());
            }
        }
    }
    out
}

fn module(canons: &Canons, system: &str, conf_extra: &str, texts: &[(&str, u16, u16, &str)]) -> Vec<u8> {
    let (_, sys) = canons.system(system).expect("the system is in the table");
    let by_ref: BTreeMap<(String, u16, u16), String> =
        texts.iter().map(|(b, c, v, t)| ((b.to_string(), *c, *v), t.to_string())).collect();
    let conf = format!(
        "[Sample]\nDataPath=./modules/texts/ztext/sample/\nModDrv=zText\nCompressType=ZIP\nEncoding=UTF-8\nVersification={system}\nDescription=Sample Bible\nAbbreviation=SMP\nLang=xx\n{conf_extra}"
    );
    let (ot_v, ot_s, ot_z) = store::fixture::blocks(&slots(&sys.ot, &by_ref), false, 400);
    let (nt_v, nt_s, nt_z) = store::fixture::blocks(&slots(&sys.nt, &by_ref), false, 400);
    let mut files: Vec<(&str, &[u8])> = vec![("mods.d/sample.conf", conf.as_bytes())];
    files.extend([
        ("modules/texts/ztext/sample/ot.bzv", ot_v.as_slice()),
        ("modules/texts/ztext/sample/ot.bzs", ot_s.as_slice()),
        ("modules/texts/ztext/sample/ot.bzz", ot_z.as_slice()),
    ]);
    if !sys.nt.is_empty() {
        files.extend([
            ("modules/texts/ztext/sample/nt.bzv", nt_v.as_slice()),
            ("modules/texts/ztext/sample/nt.bzs", nt_s.as_slice()),
            ("modules/texts/ztext/sample/nt.bzz", nt_z.as_slice()),
        ]);
    }
    zip::build(&files, true)
}

fn body(c: &crate::Corpus, book: &str, chapter: u16, verse: u16) -> String {
    c.verse(&VRef::new(book, chapter, verse)).map(|v| v.body()).unwrap_or_else(|| "<no such verse>".to_string())
}

#[test]
fn a_new_testament_in_the_kjv_system_lands_at_its_own_addresses() {
    let (canons, maps) = tables();
    let zip =
        module(&canons, "KJV", "", &[("John", 3, 16, "For God so loved the world"), ("John", 11, 35, "Jesus wept.")]);
    let got = import(&zip, &canons, &maps).expect("the module imports");
    assert_eq!(got.meta.books, ["John"]);
    assert_eq!(got.meta.name, "Sample Bible");
    assert_eq!(got.meta.short, "SMP");
    assert_eq!(got.meta.versification, "KJV");
    assert_eq!(got.meta.verses, 2);
    assert!(got.meta.printed.is_empty() && got.meta.joined.is_empty());
    assert!(!got.meta.has_old_testament());
    let c = corpus::from_cache_bytes(got.cache).expect("the cache opens");
    assert_eq!(c.tokenization_version(), OWN_TOKENIZATION);
    assert_eq!(body(&c, "John", 3, 16), "For God so loved the world");
    assert_eq!(body(&c, "John", 11, 35), "Jesus wept.");
    assert_eq!(body(&c, "John", 1, 1), "");
    assert_eq!(c.chapter_count("John"), 21);
    assert!(c.has_book("John") && !c.has_book("Gen") && !c.holds_every_book());
    assert_eq!(c.chapter_verses("John", 3).len(), 36);
}

#[test]
fn a_german_numbered_bible_is_moved_to_kjv_addresses_and_remembers_its_printed_numbers() {
    let (canons, maps) = tables();
    let zip = module(
        &canons,
        "German",
        "",
        &[
            ("Joel", 3, 1, "Und nach diesem will ich meinen Geist ausgießen"),
            ("Mal", 3, 19, "Denn siehe, es kommt ein Tag"),
            ("Ps", 3, 1, "Ein Psalm Davids, da er floh vor seinem Sohn Absalom."),
            ("Ps", 3, 2, "Ach HERR, wie sind meiner Feinde so viel"),
            ("Acts", 19, 40, "Denn wir stehen in der Gefahr"),
        ],
    );
    let got = import(&zip, &canons, &maps).expect("the module imports");
    assert_eq!(got.meta.printed_at("Joel", 2, 28), Some((3, 1)));
    assert_eq!(got.meta.printed_at("Mal", 4, 1), Some((3, 19)));
    assert_eq!(got.meta.printed_at("Ps", 3, 1), Some((3, 2)));
    assert_eq!(got.meta.printed_at("Acts", 19, 40), None);
    assert!(got.meta.is_joined("Acts", 19, 41), "the KJV's Acts 19:41 has no verse of its own in this numbering");
    assert!(!got.meta.is_joined("Acts", 19, 39), "a verse the module left empty is not a joined verse");
    let c = corpus::from_cache_bytes(got.cache).unwrap();
    assert_eq!(body(&c, "Joel", 2, 28), "Und nach diesem will ich meinen Geist ausgießen");
    assert_eq!(body(&c, "Mal", 4, 1), "Denn siehe, es kommt ein Tag");
    let ps = c.verse(&VRef::new("Ps", 3, 1)).unwrap();
    assert_eq!(ps.title(), "Ein Psalm Davids, da er floh vor seinem Sohn Absalom.");
    assert_eq!(ps.body(), "Ach HERR, wie sind meiner Feinde so viel");
    assert!(ps.tokens.iter().take(3).all(|t| t.flags & FLAG_TITLE != 0));
    assert_eq!(c.chapter_count("Mal"), 4);
    assert_eq!(c.chapter_count("Joel"), 3);
}

#[test]
fn a_russian_psalm_is_renumbered_whole() {
    let (canons, maps) = tables();
    let zip = module(
        &canons,
        "SynodalProt",
        "",
        &[("Ps", 22, 1, "Господь - Пастырь мой"), ("Matt", 1, 1, "Родословие Иисуса Христа")],
    );
    let got = import(&zip, &canons, &maps).unwrap();
    assert_eq!(got.meta.printed_at("Ps", 23, 1), Some((22, 1)));
    let c = corpus::from_cache_bytes(got.cache).unwrap();
    assert_eq!(body(&c, "Ps", 23, 1), "Господь - Пастырь мой");
    assert_eq!(body(&c, "Matt", 1, 1), "Родословие Иисуса Христа");
    assert_eq!(got.meta.books, ["Ps", "Matt"]);
}

#[test]
fn the_french_job_and_ecclesiastes_rows_hold() {
    let (canons, maps) = tables();
    assert_eq!(maps.place("Segond", "Job", 39, 1), Some((38, 39)));
    assert_eq!(maps.place("Segond", "Job", 39, 4), Some((39, 1)));
    assert_eq!(maps.place("Segond", "Job", 39, 34), Some((40, 1)));
    assert_eq!(maps.place("Segond", "Job", 40, 1), Some((40, 6)));
    assert_eq!(maps.place("Segond", "Job", 41, 1), Some((41, 10)));
    assert_eq!(maps.place("Segond", "Eccl", 12, 1), Some((11, 9)));
    assert_eq!(maps.place("Segond", "Eccl", 12, 3), Some((12, 1)));
    assert_eq!(maps.place("Segond", "John", 3, 16), Some((3, 16)));
    assert!(canons.system("segond").is_some(), "a system is found whatever its case");
}

#[test]
fn each_refusal_is_its_own_error() {
    let (canons, maps) = tables();
    let fail = |zip: &[u8]| import(zip, &canons, &maps).err().map(|e| (e.code(), e.detail().to_string()));
    let john: [(&str, u16, u16, &str); 1] = [("John", 1, 1, "In the beginning was the Word")];
    assert_eq!(fail(b"not a zip"), Some(("notZip", String::new())));
    assert_eq!(fail(&zip::build(&[("readme.txt", b"hello")], false)), Some(("noModule", String::new())));
    assert_eq!(fail(&module(&canons, "KJV", "CipherKey=\n", &john)), Some(("locked", String::new())));
    assert_eq!(
        fail(&module(&canons, "KJV", "", &[("Gen", 1, 1, "In the beginning")])),
        Some(("oldTestamentOnly", String::new()))
    );
    assert_eq!(fail(&module(&canons, "KJV", "", &[])), Some(("empty", String::new())));
    assert_eq!(
        fail(&module(
            &canons,
            "KJVA",
            "",
            &[("John", 1, 1, "In the beginning"), ("Tob", 1, 1, "The book of the words of Tobit")]
        )),
        Some(("outsideCanon", "Tob".to_string()))
    );
    let relabel = |from: &str, to: &str| {
        let conf = format!("[S]\nModDrv=zText\nCompressType=ZIP\n{to}\n");
        let _ = from;
        zip::build(&[("mods.d/s.conf", conf.as_bytes())], false)
    };
    assert_eq!(fail(&relabel("", "Versification=Catholic2")), Some(("versification", "Catholic2".to_string())));
    assert_eq!(fail(&relabel("", "Versification=Klingon")), Some(("versification", "Klingon".to_string())));
    assert_eq!(
        fail(&zip::build(&[("mods.d/s.conf", b"[S]\nModDrv=RawCom\n")], false)),
        Some(("notBible", String::new()))
    );
    assert_eq!(
        fail(&zip::build(&[("mods.d/s.conf", b"[S]\nModDrv=zText\nCompressType=XZ\n")], false)),
        Some(("compression", "XZ".to_string()))
    );
    assert_eq!(fail(&relabel("", "Versification=KJV")), Some(("noModule", String::new())));
}

#[test]
fn a_bible_that_prints_a_chapter_without_one_of_its_verses_is_not_taken() {
    let (canons, maps) = tables();
    let take =
        |texts: &[(&str, u16, u16, &str)]| import(&module(&canons, "KJV", "", texts), &canons, &maps).map(|_| ());
    let before = ("Acts", 8, 36, "See, here is water; what doth hinder me to be baptized?");
    let after = ("Acts", 8, 38, "And he commanded the chariot to stand still");
    let whole = [before, ("Acts", 8, 37, "If thou believest with all thine heart, thou mayest."), after];
    assert!(take(&whole).is_ok());
    assert_eq!(take(&[before, after]).unwrap_err().code(), "missingVerses");
    assert_eq!(
        take(&[("Rom", 16, 23, "Gaius mine host saluteth you."), whole[1]]).unwrap_err().code(),
        "missingVerses"
    );
    assert!(
        take(&[("John", 3, 16, "For God so loved the world")]).is_ok(),
        "a chapter the module does not hold asks nothing"
    );
}

#[test]
fn a_kjva_module_holding_only_the_sixty_six_books_is_taken() {
    let (canons, maps) = tables();
    let zip = module(&canons, "KJVA", "", &[("Gen", 1, 1, "In the beginning"), ("Rev", 22, 21, "Amen.")]);
    let got = import(&zip, &canons, &maps).expect("a container with no apocryphal text imports");
    assert_eq!(got.meta.books, ["Gen", "Rev"]);
    assert!(got.meta.has_old_testament());
}

#[test]
fn the_same_module_imports_to_the_same_bytes() {
    let (canons, maps) = tables();
    let zip =
        module(&canons, "Segond", "", &[("Ps", 23, 1, "L'Éternel est mon berger"), ("Jude", 1, 1, "Jude, serviteur")]);
    let a = import(&zip, &canons, &maps).unwrap();
    let b = import(&zip, &canons, &maps).unwrap();
    assert_eq!(a.cache, b.cache);
    assert_eq!(a.meta, b.meta);
    let back = OwnBible::parse(&serde_json::to_string(&a.meta).unwrap()).expect("the record reads back");
    assert_eq!(back, a.meta);
}

#[test]
fn strongs_numbers_in_the_module_reach_the_tokens() {
    let (canons, maps) = tables();
    let raw = r#"<w lemma="strong:G2424">Jesus</w> <w lemma="strong:G1145">wept</w>."#;
    let zip = module(&canons, "KJV", "SourceType=OSIS\n", &[("John", 11, 35, raw)]);
    let got = import(&zip, &canons, &maps).unwrap();
    assert!(got.meta.strongs);
    let c = corpus::from_cache_bytes(got.cache).unwrap();
    let v = c.verse(&VRef::new("John", 11, 35)).unwrap();
    assert_eq!(v.tokens[0].strongs, ["G2424"]);
    assert_eq!(v.tokens[1].strongs, ["G1145"]);
}

#[test]
fn every_system_places_every_verse_on_a_verse_the_kjv_has() {
    let (canons, maps) = tables();
    let unfilled_expected: [(&str, usize); 14] = [
        ("KJV", 0),
        ("KJVA", 0),
        ("NRSV", 0),
        ("NRSVA", 0),
        ("MT", 3),
        ("Leningrad", 3),
        ("German", 4),
        ("Luther", 4),
        ("SynodalProt", 10),
        ("Synodal", 16),
        ("Vulg", 52),
        ("Calvin", 6),
        ("Segond", 4),
        ("DarbyFr", 3),
    ];
    assert_eq!(maps.systems.len(), unfilled_expected.len(), "a system was added or removed without its figure");
    let kjv: BTreeMap<&str, &Vec<u16>> = maps.kjv.iter().map(|(b, c)| (b.as_str(), c)).collect();
    assert_eq!(kjv.values().map(|c| c.iter().map(|&n| n as usize).sum::<usize>()).sum::<usize>(), 31_102);
    for (name, expected) in unfilled_expected {
        let (_, sys) = canons.system(name).unwrap_or_else(|| panic!("{name} has no count table"));
        let mut hit: BTreeSet<(String, u16, u16)> = BTreeSet::new();
        let mut books: BTreeSet<&str> = BTreeSet::new();
        for (book, chapters) in sys.ot.iter().chain(sys.nt.iter()) {
            let Some(counts) = kjv.get(book.as_str()) else { continue };
            books.insert(book.as_str());
            for (ci, &n) in chapters.iter().enumerate() {
                for v in 1..=n {
                    let Some((kc, kv)) = maps.place(name, book, ci as u16 + 1, v) else { continue };
                    let last = counts.get(kc as usize - 1).copied().unwrap_or(0);
                    assert!(
                        kv <= last,
                        "{name} places {book} {}:{v} at {kc}:{kv}, which the KJV does not have",
                        ci + 1
                    );
                    assert!(
                        kv > 0 || book == "Ps",
                        "{name} places {book} {}:{v} in a title outside the Psalms",
                        ci + 1
                    );
                    hit.insert((book.clone(), kc, kv));
                }
            }
        }
        let unfilled = books
            .iter()
            .flat_map(|b| {
                kjv[b]
                    .iter()
                    .enumerate()
                    .flat_map(move |(ci, &n)| (1..=n).map(move |v| (b.to_string(), ci as u16 + 1, v)))
            })
            .filter(|k| !hit.contains(k))
            .count();
        assert_eq!(unfilled, expected, "{name} leaves a different number of KJV verses without a verse of their own");
    }
}

#[test]
#[ignore]
fn a_module_named_by_the_environment_imports() {
    let Ok(path) = std::env::var("PLUMBLINE_SWORD_MODULE") else { return };
    let (canons, maps) = tables();
    let bytes = std::fs::read(&path).expect("the module file reads");
    let got = match import(&bytes, &canons, &maps) {
        Ok(g) => g,
        Err(e) => {
            println!("{path}: refused, {} ({})", e.code(), e);
            return;
        }
    };
    let m = &got.meta;
    println!(
        "{path}: {} [{}] {} books, {} verses, {} outside, {} renumbered, {} joined, strongs {}, rtl {}, cache {} bytes",
        m.name,
        m.versification,
        m.books.len(),
        m.verses,
        m.outside,
        m.printed.len(),
        m.joined.len(),
        m.strongs,
        m.rtl,
        got.cache.len()
    );
    let c = corpus::from_cache_bytes(got.cache).expect("the cache opens");
    for r in std::env::var("PLUMBLINE_SWORD_REFS").unwrap_or_default().split(';').filter(|r| !r.is_empty()) {
        let Some(v) = VRef::parse_ref_key(r).and_then(|v| c.verse(&v).cloned()) else {
            println!("  {r}: <none>");
            continue;
        };
        println!("  {r}: [{}] {}", v.title(), v.body());
    }
    if let Ok(reference) = std::env::var("PLUMBLINE_SWORD_COMPARE") {
        let want = corpus::load_corpus(&reference).expect("the reference corpus loads");
        let words = |v: &Verse| v.tokens.iter().map(|t| t.word.clone()).collect::<Vec<_>>();
        let (mut same, mut differ, mut shown) = (0, 0, 0);
        for w in want.verses_iter() {
            match c.verse(&w.vref()) {
                Some(g)
                    if words(g) == words(w)
                        && g.tokens.iter().map(|t| &t.strongs).eq(w.tokens.iter().map(|t| &t.strongs)) =>
                {
                    same += 1
                }
                other => {
                    differ += 1;
                    if shown < 12 {
                        shown += 1;
                        println!(
                            "  differs at {}:\n    want {:?}\n    got  {:?}",
                            w.vref(),
                            w.tokens.iter().map(|t| (t.render(), &t.strongs, t.flags)).collect::<Vec<_>>(),
                            other.map(|g| g
                                .tokens
                                .iter()
                                .map(|t| (t.render(), &t.strongs, t.flags))
                                .collect::<Vec<_>>())
                        );
                    }
                }
            }
        }
        println!("  against {reference}: {same} verses the same, {differ} different");
    }
}
