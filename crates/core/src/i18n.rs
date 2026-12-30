use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lang {
    En,
    De,
    Es,
    Ar,
    Pa,
    Hi,
    Fr,
    Zht,
    Zhs,
    Af,
    Tr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Script {
    Latin,
    Arabic,
    Gurmukhi,
    Devanagari,
    Han,
    Hebrew,
}

impl Script {
    pub fn is_rtl(self) -> bool {
        matches!(self, Script::Arabic | Script::Hebrew)
    }

    pub fn token(self) -> &'static str {
        match self {
            Script::Latin => "latin",
            Script::Arabic => "arabic",
            Script::Gurmukhi => "gurmukhi",
            Script::Devanagari => "devanagari",
            Script::Han => "han",
            Script::Hebrew => "hebrew",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CorpusSpec {
    pub file: &'static str,
    pub tokenization: &'static str,
    pub label: &'static str,
}

impl CorpusSpec {
    pub fn cache_file(&self) -> String {
        format!("{}.idxcache", self.file)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumberingSpec {
    pub table: &'static str,
    pub label: &'static str,
}

pub struct LangSpec {
    pub code: &'static str,
    pub endonym: &'static str,
    pub exonym: &'static str,
    pub script: Script,
    catalog: &'static str,
    pub corpus: Option<CorpusSpec>,
    pub modernization: Option<&'static str>,
    pub gospel: bool,
    pub tagged: bool,
    pub numbering: Option<NumberingSpec>,
}

static SPECS: [LangSpec; Lang::COUNT] = [
    LangSpec {
        code: "en",
        endonym: "English",
        exonym: "English",
        script: Script::Latin,
        catalog: include_str!("i18n/en.json"),
        corpus: Some(CorpusSpec { file: "kjv.jsonl", tokenization: crate::canon::TOKENIZATION_VERSION, label: "KJV" }),
        modernization: Some("akjv.jsonl"),
        gospel: true,
        tagged: true,
        numbering: None,
    },
    LangSpec {
        code: "de",
        endonym: "Deutsch",
        exonym: "German",
        script: Script::Latin,
        catalog: include_str!("i18n/de.json"),
        corpus: Some(CorpusSpec { file: "luther1912.jsonl", tokenization: "luther1912-tok1", label: "Luther" }),
        modernization: None,
        gospel: true,
        tagged: true,
        numbering: Some(NumberingSpec { table: include_str!("versification/luther-numbering.tsv"), label: "Luther" }),
    },
    LangSpec {
        code: "es",
        endonym: "Español",
        exonym: "Spanish",
        script: Script::Latin,
        catalog: include_str!("i18n/es.json"),
        corpus: Some(CorpusSpec { file: "rv1909.jsonl", tokenization: "rv1909-tok1", label: "Reina-Valera" }),
        modernization: None,
        gospel: false,
        tagged: true,
        numbering: None,
    },
    LangSpec {
        code: "ar",
        endonym: "العربية",
        exonym: "Arabic",
        script: Script::Arabic,
        catalog: include_str!("i18n/ar.json"),
        corpus: Some(CorpusSpec { file: "svd1865.jsonl", tokenization: "svd1865-tok1", label: "Van Dyck" }),
        modernization: None,
        gospel: false,
        tagged: false,
        numbering: None,
    },
    LangSpec {
        code: "pa",
        endonym: "ਪੰਜਾਬੀ",
        exonym: "Punjabi",
        script: Script::Gurmukhi,
        catalog: include_str!("i18n/pa.json"),
        corpus: Some(CorpusSpec {
            file: "pan-fbi.jsonl", tokenization: "pan-fbi-tok1", label: "ਪਵਿੱਤਰ ਬਾਈਬਲ"
        }),
        modernization: None,
        gospel: true,
        tagged: false,
        numbering: None,
    },
    LangSpec {
        code: "hi",
        endonym: "हिन्दी",
        exonym: "Hindi",
        script: Script::Devanagari,
        catalog: include_str!("i18n/hi.json"),
        corpus: Some(CorpusSpec {
            file: "hin-fbi.jsonl", tokenization: "hin-fbi-tok1", label: "पवित्र बाइबल"
        }),
        modernization: None,
        gospel: false,
        tagged: false,
        numbering: None,
    },
    LangSpec {
        code: "fr",
        endonym: "Français",
        exonym: "French",
        script: Script::Latin,
        catalog: include_str!("i18n/fr.json"),
        corpus: Some(CorpusSpec { file: "ost1996.jsonl", tokenization: "ost1996-tok1", label: "Ostervald" }),
        modernization: None,
        gospel: false,
        tagged: false,
        numbering: Some(NumberingSpec {
            table: include_str!("versification/ostervald-numbering.tsv"),
            label: "Ostervald",
        }),
    },
    LangSpec {
        code: "zht",
        endonym: "中文（繁體）",
        exonym: "Traditional Chinese",
        script: Script::Han,
        catalog: include_str!("i18n/zht.json"),
        corpus: Some(CorpusSpec { file: "cuv1919t.jsonl", tokenization: "cuv1919t-tok1", label: "和合本" }),
        modernization: None,
        gospel: false,
        tagged: false,
        numbering: Some(NumberingSpec { table: include_str!("versification/cuv-numbering.tsv"), label: "和合本" }),
    },
    LangSpec {
        code: "zhs",
        endonym: "中文（简体）",
        exonym: "Simplified Chinese",
        script: Script::Han,
        catalog: include_str!("i18n/zhs.json"),
        corpus: Some(CorpusSpec { file: "cuv1919s.jsonl", tokenization: "cuv1919s-tok1", label: "和合本" }),
        modernization: None,
        gospel: false,
        tagged: false,
        numbering: Some(NumberingSpec { table: include_str!("versification/cuv-numbering.tsv"), label: "和合本" }),
    },
    LangSpec {
        code: "af",
        endonym: "Afrikaans",
        exonym: "Afrikaans",
        script: Script::Latin,
        catalog: include_str!("i18n/af.json"),
        corpus: None,
        modernization: None,
        gospel: false,
        tagged: false,
        numbering: None,
    },
    LangSpec {
        code: "tr",
        endonym: "Türkçe",
        exonym: "Turkish",
        script: Script::Latin,
        catalog: include_str!("i18n/tr.json"),
        corpus: None,
        modernization: None,
        gospel: false,
        tagged: false,
        numbering: None,
    },
];

impl Lang {
    pub const COUNT: usize = 11;
    pub const ALL: [Lang; Lang::COUNT] = [
        Lang::En,
        Lang::De,
        Lang::Es,
        Lang::Ar,
        Lang::Pa,
        Lang::Hi,
        Lang::Fr,
        Lang::Zht,
        Lang::Zhs,
        Lang::Af,
        Lang::Tr,
    ];

    pub fn spec(self) -> &'static LangSpec {
        &SPECS[self as usize]
    }

    pub fn code(self) -> &'static str {
        self.spec().code
    }

    pub fn endonym(self) -> &'static str {
        self.spec().endonym
    }

    pub fn exonym(self) -> &'static str {
        self.spec().exonym
    }

    pub fn script(self) -> Script {
        self.spec().script
    }

    pub fn is_preview(self) -> bool {
        !self.spec().gospel || !self.spec().tagged
    }

    pub fn is_rtl(self) -> bool {
        self.spec().script.is_rtl()
    }

    pub fn corpus(self) -> &'static CorpusSpec {
        self.spec().corpus.as_ref().or(Lang::En.spec().corpus.as_ref()).expect("English has a corpus")
    }

    pub fn has_own_corpus(self) -> bool {
        self.spec().corpus.is_some() && self != Lang::En
    }

    pub fn is_menus_only(self) -> bool {
        self.spec().corpus.is_none()
    }

    pub fn corpus_role(self) -> String {
        if !self.has_own_corpus() {
            "corpusCache".to_string()
        } else {
            format!("corpus:{}", self.code())
        }
    }

    pub fn for_tokenization(tok: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.spec().corpus.is_some_and(|c| c.tokenization == tok))
    }

    pub fn shipped(code: &str) -> Option<Lang> {
        let lower = code.to_ascii_lowercase();
        let mut tags = lower.split(['-', '_']);
        let base = tags.next().unwrap_or("");
        if base == "zh" {
            let rest: Vec<&str> = tags.collect();
            let traditional = if rest.contains(&"hant") {
                true
            } else if rest.contains(&"hans") {
                false
            } else {
                rest.iter().any(|t| matches!(*t, "tw" | "hk" | "mo"))
            };
            return Some(if traditional { Lang::Zht } else { Lang::Zhs });
        }
        Lang::ALL.into_iter().find(|l| l.code() == base)
    }

    pub fn parse(code: &str) -> Lang {
        Lang::shipped(code).unwrap_or(Lang::En)
    }
}

pub fn resolve(chosen: &str, device: &str) -> Lang {
    Lang::shipped(chosen).or_else(|| Lang::shipped(device)).unwrap_or(Lang::En)
}

pub const OWN_PREFIX: &str = "own:";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub lang: Lang,
    pub own: bool,
}

pub fn choose(chosen: &str, device: &str) -> Choice {
    match chosen.strip_prefix(OWN_PREFIX) {
        Some(interface) => Choice { lang: resolve(interface, device), own: true },
        None => Choice { lang: resolve(chosen, device), own: false },
    }
}

pub fn is_choice(code: &str) -> bool {
    let interface = code.strip_prefix(OWN_PREFIX).unwrap_or(code);
    Lang::ALL.iter().any(|l| l.code() == interface)
}

pub fn own_choice(interface: Lang) -> String {
    format!("{OWN_PREFIX}{}", interface.code())
}

static OWN: AtomicBool = AtomicBool::new(false);

pub fn own_active() -> bool {
    OWN.load(Ordering::Relaxed)
}

pub fn set_own(on: bool) {
    OWN.store(on, Ordering::Relaxed);
}

fn raw(lang: Lang) -> &'static str {
    lang.spec().catalog
}

static ACTIVE: AtomicU8 = AtomicU8::new(0);

pub fn active() -> Lang {
    Lang::ALL.get(ACTIVE.load(Ordering::Relaxed) as usize).copied().unwrap_or(Lang::En)
}

pub fn stamp() -> String {
    active().code().to_string()
}

pub fn stamped_extra() -> serde_json::Map<String, serde_json::Value> {
    let mut m = serde_json::Map::new();
    m.insert("lang".to_string(), serde_json::Value::String(stamp()));
    m
}

pub fn set_active(lang: Lang) {
    ACTIVE.store(lang as u8, Ordering::Relaxed);
}

pub fn registry_json() -> String {
    let langs: Vec<serde_json::Value> = Lang::ALL
        .iter()
        .map(|l| {
            let s = l.spec();
            serde_json::json!({
                "code": s.code,
                "endonym": s.endonym,
                "name": s.exonym,
                "rtl": s.script.is_rtl(),
                "script": s.script.token(),
                "corpus": s.corpus.as_ref().map(|c| c.file),
                "corpusCache": s.corpus.as_ref().map(|c| c.cache_file()),
                "tokenization": s.corpus.as_ref().map(|c| c.tokenization),
                "label": l.corpus().label,
                "menusOnly": l.is_menus_only(),
                "modernization": s.modernization,
                "corpusRole": l.corpus_role(),
                "tagged": s.tagged,
            })
        })
        .collect();
    let originals: Vec<serde_json::Value> = crate::original::ORIGINALS
        .iter()
        .map(|o| {
            serde_json::json!({
                "code": o.code,
                "corpus": o.corpus.file,
                "corpusCache": o.corpus.cache_file(),
                "tokenization": o.corpus.tokenization,
                "label": o.corpus.label,
                "corpusRole": o.corpus_role(),
                "alignments": o.alignments.iter().map(|a| a.file).collect::<Vec<_>>(),
                "alignmentRole": o.alignment_role(),
            })
        })
        .collect();
    serde_json::json!({ "languages": langs, "originals": originals }).to_string()
}

pub type Strings = BTreeMap<String, String>;

fn table(lang: Lang) -> &'static Strings {
    static TABLES: [OnceLock<Strings>; Lang::COUNT] = [const { OnceLock::new() }; Lang::COUNT];
    TABLES[lang as usize].get_or_init(|| {
        serde_json::from_str(raw(lang)).unwrap_or_else(|e| panic!("i18n/{}.json is not valid: {e}", lang.code()))
    })
}

fn merged(lang: Lang) -> &'static Strings {
    static MERGED: [OnceLock<Strings>; Lang::COUNT] = [const { OnceLock::new() }; Lang::COUNT];
    MERGED[lang as usize].get_or_init(|| {
        let mut out = table(Lang::En).clone();
        if lang != Lang::En {
            out.extend(table(lang).iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        out
    })
}

pub fn catalog(lang: Lang) -> Strings {
    table(lang).clone()
}

pub fn resolved(lang: Lang) -> Strings {
    merged(lang).clone()
}

pub const ENGLISH_ONLY: [&str; 2] = ["guide.greek.", "guide.hebrew."];

pub fn missing(lang: Lang) -> Vec<String> {
    let en = catalog(Lang::En);
    let mine = catalog(lang);
    en.keys()
        .filter(|k| !mine.contains_key(*k) && !ENGLISH_ONLY.iter().any(|prefix| k.starts_with(prefix)))
        .cloned()
        .collect()
}

pub fn format(template: &str, args: &[(&str, &str)]) -> String {
    if !template.contains('{') {
        return template.to_string();
    }
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        match after.find('}') {
            Some(end) => {
                let name = &after[..end];
                match args.iter().find(|(k, _)| *k == name) {
                    Some((_, v)) => out.push_str(v),
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push('{');
                out.push_str(after);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn t(lang: Lang, id: &str, args: &[(&str, &str)]) -> String {
    match merged(lang).get(id) {
        Some(s) => format(s, args),
        None => id.to_string(),
    }
}

pub fn book_name(lang: Lang, osis: &str) -> String {
    if lang != Lang::En {
        if let Some(name) = table(lang).get(&format!("book.{osis}")) {
            return name.clone();
        }
    }
    crate::canon::display_name(osis).to_string()
}

pub fn plural(lang: Lang, id_one: &str, id_other: &str, n: u64, args: &[(&str, &str)]) -> String {
    let count = n.to_string();
    let mut all: Vec<(&str, &str)> = vec![("n", &count)];
    all.extend_from_slice(args);
    t(lang, if n == 1 { id_one } else { id_other }, &all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reader_s_own_bible_is_a_choice_that_names_its_interface_language() {
        assert_eq!(choose("de", "en"), Choice { lang: Lang::De, own: false });
        assert_eq!(choose("own:de", "en"), Choice { lang: Lang::De, own: true });
        assert_eq!(choose("own:", "fr-CA"), Choice { lang: Lang::Fr, own: true });
        assert_eq!(choose("", "fr-CA"), Choice { lang: Lang::Fr, own: false });
        assert_eq!(own_choice(Lang::Zht), "own:zht");
        assert!(is_choice("own:zht"));
        assert!(is_choice("es"));
        assert!(!is_choice("own:it"));
        assert!(!is_choice("own"));
    }

    #[test]
    fn each_variant_reaches_its_own_row() {
        assert_eq!(Lang::En.code(), "en");
        assert_eq!(Lang::De.code(), "de");
        assert_eq!(Lang::Es.code(), "es");
        assert_eq!(Lang::Fr.code(), "fr");
        assert_eq!(Lang::Zht.code(), "zht");
        assert_eq!(Lang::Zhs.code(), "zhs");
        assert_eq!(Lang::De.corpus().file, "luther1912.jsonl");
        assert_eq!(Lang::Es.corpus().file, "rv1909.jsonl");
        assert_eq!(Lang::Fr.corpus().file, "ost1996.jsonl");
        assert_eq!(Lang::Zht.corpus().file, "cuv1919t.jsonl");
        assert_eq!(Lang::Zhs.corpus().file, "cuv1919s.jsonl");
        assert_eq!(Lang::ALL.len(), SPECS.len());
        for (i, lang) in Lang::ALL.into_iter().enumerate() {
            assert_eq!(lang as usize, i, "{} is out of place in Lang::ALL", lang.code());
        }
    }

    #[test]
    fn a_language_is_tagged_when_its_shipped_new_testament_carries_strongs_numbers() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        for lang in Lang::ALL {
            let Some(corpus) = lang.spec().corpus.as_ref() else {
                assert!(!lang.spec().tagged, "{} has no Bible to be tagged", lang.code());
                continue;
            };
            let raw = std::fs::read_to_string(data.join(corpus.file)).unwrap();
            let tagged = raw.lines().any(|l| l.contains(r#""b":"John""#) && l.contains(r#"["G"#));
            assert_eq!(lang.spec().tagged, tagged, "{}: `tagged` in the language table", lang.code());
            assert_eq!(lang.is_preview(), !(lang.spec().gospel && tagged), "{}", lang.code());
        }
    }

    #[test]
    fn a_language_with_no_bible_of_its_own_is_menus_only_and_reads_the_shipped_text() {
        for lang in [Lang::Af, Lang::Tr] {
            assert!(lang.is_menus_only(), "{}", lang.code());
            assert!(lang.is_preview(), "{}", lang.code());
            assert!(!lang.has_own_corpus(), "{}", lang.code());
            assert_eq!(lang.corpus_role(), Lang::En.corpus_role(), "{} asks for no pack of its own", lang.code());
            assert_eq!(lang.corpus(), Lang::En.corpus());
        }
        for lang in Lang::ALL {
            assert_eq!(lang.is_menus_only(), lang.spec().corpus.is_none(), "{}", lang.code());
        }
        assert!(!Lang::En.is_menus_only());
        assert_eq!(Lang::for_tokenization(Lang::En.corpus().tokenization), Some(Lang::En));
        assert_eq!(Lang::shipped("tr-TR"), Some(Lang::Tr));
        assert_eq!(Lang::shipped("af-ZA"), Some(Lang::Af));
        assert_eq!(choose("own:tr", "en"), Choice { lang: Lang::Tr, own: true });
    }

    #[test]
    fn chinese_locales_land_on_the_right_row() {
        for tag in ["zh-TW", "zh-HK", "zh-MO", "zh-Hant", "zh-Hant-TW", "zht"] {
            assert_eq!(Lang::shipped(tag), Some(Lang::Zht), "{tag}");
        }
        for tag in ["zh", "zh-CN", "zh-SG", "zh-Hans", "zh-Hans-CN", "zhs"] {
            assert_eq!(Lang::shipped(tag), Some(Lang::Zhs), "{tag}");
        }
        assert_eq!(Lang::shipped("zh-Hans-HK"), Some(Lang::Zhs));
        assert_eq!(Lang::shipped("fr-CA"), Some(Lang::Fr));
    }

    #[test]
    fn a_row_is_complete() {
        for lang in Lang::ALL {
            let s = lang.spec();
            assert!(!s.code.is_empty(), "a language with no code");
            assert!(!s.endonym.is_empty(), "{} has no endonym", s.code);
            assert!(!s.exonym.is_empty(), "{} has no exonym", s.code);
            assert!(!s.catalog.trim().is_empty(), "{} has an empty catalogue", s.code);

            if let Some(c) = &s.corpus {
                assert!(!c.file.is_empty() && !c.tokenization.is_empty(), "{}'s corpus row is half-filled", s.code);
                assert!(!c.label.is_empty(), "{}'s corpus has no name a reader would know it by", s.code);
                assert_eq!(c.cache_file(), format!("{}.idxcache", c.file));
            }

            if let Some(n) = &s.numbering {
                assert!(!n.label.is_empty(), "{}'s numbering is credited to nobody", s.code);
                assert!(!n.table.trim().is_empty(), "{}'s numbering table is empty", s.code);
            }
        }
    }

    #[test]
    fn no_two_languages_share_a_data_file() {
        let mut files: Vec<&str> = Vec::new();
        let mut toks: Vec<&str> = Vec::new();
        for lang in Lang::ALL {
            if let Some(c) = &lang.spec().corpus {
                assert!(!files.contains(&c.file), "{} reuses the corpus file {}", lang.code(), c.file);
                assert!(!toks.contains(&c.tokenization), "{} reuses the stamp {}", lang.code(), c.tokenization);
                files.push(c.file);
                toks.push(c.tokenization);
            }
        }
    }

    #[test]
    fn every_catalogue_parses() {
        for lang in Lang::ALL {
            let c = catalog(lang);
            assert!(!c.is_empty() || lang != Lang::En, "{} is empty", lang.code());
        }
    }

    #[test]
    fn codes_round_trip_and_tolerate_regions() {
        assert_eq!(Lang::parse("de"), Lang::De);
        assert_eq!(Lang::parse("de-CH"), Lang::De);
        assert_eq!(Lang::parse("de_AT"), Lang::De);
        assert_eq!(Lang::parse("DE"), Lang::De);
        assert_eq!(Lang::parse("en-GB"), Lang::En);
        assert_eq!(Lang::parse("fr-CA"), Lang::Fr);
        assert_eq!(Lang::parse("it"), Lang::En);
        assert_eq!(Lang::parse(""), Lang::En);
        for lang in Lang::ALL {
            assert_eq!(Lang::parse(lang.code()), lang);
        }
    }

    #[test]
    fn a_setting_beats_the_device_and_an_empty_setting_follows_it() {
        assert_eq!(resolve("", "de-DE"), Lang::De);
        assert_eq!(resolve("", "en-US"), Lang::En);
        assert_eq!(resolve("en", "de-DE"), Lang::En);
        assert_eq!(resolve("de", "en-US"), Lang::De);
        assert_eq!(resolve("", "fr-FR"), Lang::Fr);
        assert_eq!(resolve("", "zh-TW"), Lang::Zht);
        assert_eq!(resolve("", "zh-CN"), Lang::Zhs);
        assert_eq!(resolve("it", "de-DE"), Lang::De);
        assert_eq!(resolve("", "it-IT"), Lang::En);
        assert_eq!(resolve("", ""), Lang::En);
    }

    #[test]
    fn resolved_falls_back_to_english_key_by_key() {
        let en = catalog(Lang::En);
        let de = resolved(Lang::De);
        for k in en.keys() {
            assert!(de.contains_key(k), "resolved de lost the key {k}");
        }
    }

    #[test]
    fn a_catalogue_is_parsed_once_and_shared() {
        for lang in Lang::ALL {
            assert!(std::ptr::eq(table(lang), table(lang)), "{} is re-parsed per lookup", lang.code());
            assert!(std::ptr::eq(merged(lang), merged(lang)), "{} is re-merged per lookup", lang.code());
        }
        assert_eq!(catalog(Lang::De), *table(Lang::De));
        assert_eq!(resolved(Lang::De), *merged(Lang::De));
    }

    #[test]
    fn placeholders_fill_and_survive_a_missing_argument() {
        assert_eq!(format("Read {book} {chapter}", &[("book", "John"), ("chapter", "3")]), "Read John 3");
        assert_eq!(format("Read {book}", &[]), "Read {book}");
        assert_eq!(format("Read {book", &[("book", "John")]), "Read {book");
        assert_eq!(format("Hymnal", &[]), "Hymnal");
    }

    #[test]
    fn an_unknown_id_shows_itself() {
        assert_eq!(t(Lang::En, "no.such.key", &[]), "no.such.key");
    }

    #[test]
    fn every_book_is_named_in_every_language() {
        for lang in Lang::ALL {
            if lang == Lang::En {
                continue;
            }
            let c = catalog(lang);
            for b in crate::canon::BOOKS {
                let key = format!("book.{}", b.id);
                assert!(c.contains_key(&key), "{} has no name for {} ({key})", lang.code(), b.name);
            }
        }
    }

    #[test]
    fn every_shipped_string_is_translated() {
        for lang in Lang::ALL {
            if lang == Lang::En {
                continue;
            }
            let gaps: Vec<String> = missing(lang);
            assert!(
                gaps.is_empty(),
                "{} is missing {} key(s), and every shipped string must be translated: {:?}",
                lang.code(),
                gaps.len(),
                gaps
            );
        }
    }

    #[test]
    fn a_translation_never_invents_a_key_english_does_not_have() {
        let en = catalog(Lang::En);
        for lang in Lang::ALL {
            if lang == Lang::En {
                continue;
            }
            let orphans: Vec<String> =
                catalog(lang).into_keys().filter(|k| !en.contains_key(k) && !k.starts_with("book.")).collect();
            assert!(orphans.is_empty(), "{} has keys English does not: {:?}", lang.code(), orphans);
        }
    }

    #[test]
    fn a_translated_string_keeps_every_placeholder_it_was_given() {
        let en = catalog(Lang::En);
        let names = |s: &str| -> Vec<String> {
            let mut out: Vec<String> =
                s.split('{').skip(1).filter_map(|part| part.split_once('}').map(|(n, _)| n.to_string())).collect();
            out.sort();
            out
        };
        for lang in Lang::ALL {
            if lang == Lang::En {
                continue;
            }
            for (key, translated) in catalog(lang) {
                let Some(source) = en.get(&key) else { continue };
                assert_eq!(
                    names(source),
                    names(&translated),
                    "{} {key}: placeholders differ\n  en: {source}\n  {}: {translated}",
                    lang.code(),
                    lang.code()
                );
            }
        }
    }

    #[test]
    fn a_new_file_is_stamped_with_the_language_the_reader_is_reading() {
        let before = active();
        set_active(Lang::De);
        assert_eq!(stamp(), "de");
        assert_eq!(stamped_extra()["lang"], "de");
        set_active(Lang::En);
        assert_eq!(stamped_extra()["lang"], "en");
        set_active(before);
    }

    #[test]
    fn only_book_name_reads_the_frozen_english_book_table() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut offenders: Vec<String> = Vec::new();
        let mut scanned = 0usize;
        let mut stack = vec![root.join("crates")];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else { continue };
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                    continue;
                }
                if p.extension().is_none_or(|x| x != "rs") {
                    continue;
                }
                let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                if name == "canon.rs" || name == "i18n.rs" {
                    continue;
                }
                let Ok(src) = std::fs::read_to_string(&p) else { continue };
                scanned += 1;
                for (n, line) in src.lines().enumerate() {
                    let code = line.split("//").next().unwrap_or("");
                    if code.contains("display_name(") {
                        offenders.push(format!("{}:{}", p.strip_prefix(&root).unwrap_or(&p).display(), n + 1));
                    }
                }
            }
        }
        assert!(scanned > 20, "the scan only reached {scanned} files; it is not looking at the crates");
        assert!(
            offenders.is_empty(),
            "these name a book from the frozen English table instead of `i18n::book_name`: {offenders:?}"
        );
    }

    #[test]
    fn book_names_localize_and_fall_back_to_the_canon_table() {
        assert_eq!(book_name(Lang::En, "Ezek"), "Ezekiel");
        assert_eq!(book_name(Lang::De, "Ezek"), "Hesekiel");
        assert_eq!(book_name(Lang::De, "Gen"), "1. Mose");
        assert_eq!(book_name(Lang::De, "1Cor"), "1. Korinther");
        let _ = book_name(Lang::De, "Nope");
    }

    #[test]
    fn plural_picks_a_form_and_lends_it_n() {
        assert_eq!(plural(Lang::En, "present.passages.one", "present.passages.other", 1, &[]), "1 passage");
        assert_eq!(plural(Lang::En, "present.passages.one", "present.passages.other", 6, &[]), "6 passages");
        assert_eq!(plural(Lang::En, "present.passages.one", "present.passages.other", 0, &[]), "0 passages");
    }
}
