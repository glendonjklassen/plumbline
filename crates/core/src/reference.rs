use crate::canon;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VRef {
    pub book: String,
    pub chapter: u16,
    pub verse: u16,
}

impl VRef {
    pub fn new(book: impl Into<String>, chapter: u16, verse: u16) -> Self {
        VRef { book: book.into(), chapter, verse }
    }

    pub fn reading_key(&self) -> (usize, u16, u16) {
        (canon::book_order(&self.book).unwrap_or(usize::MAX), self.chapter, self.verse)
    }

    pub fn ref_key(&self) -> String {
        format!("{} {}:{}", self.book, self.chapter, self.verse)
    }

    pub fn display(&self) -> String {
        self.display_in(crate::i18n::active())
    }

    pub fn display_in(&self, lang: crate::i18n::Lang) -> String {
        crate::i18n::t(
            lang,
            "ref.verse",
            &[
                ("book", &crate::i18n::book_name(lang, &self.book)),
                ("chapter", &self.chapter.to_string()),
                ("verse", &self.verse.to_string()),
            ],
        )
    }

    pub fn chapter_display_in(&self, lang: crate::i18n::Lang) -> String {
        crate::i18n::t(
            lang,
            "ref.chapter",
            &[("book", &crate::i18n::book_name(lang, &self.book)), ("chapter", &self.chapter.to_string())],
        )
    }

    pub fn parse_ref_key(s: &str) -> Option<VRef> {
        let s = s.trim();
        let (book, cv) = s.rsplit_once(' ')?;
        let (c, v) = cv.split_once(':')?;
        Some(VRef { book: book.trim().to_string(), chapter: c.parse().ok()?, verse: v.parse().ok()? })
    }
}

impl fmt::Display for VRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.ref_key())
    }
}

pub const CANON_SEGMENTS: [(&str, usize, usize); 8] = [
    ("Law", 0, 4),
    ("History", 5, 16),
    ("Wisdom", 17, 21),
    ("Prophets", 22, 38),
    ("Gospels", 39, 42),
    ("Acts", 43, 43),
    ("Letters", 44, 64),
    ("Revelation", 65, 65),
];

pub fn segment_label(id: &str, lang: crate::i18n::Lang) -> String {
    let key = format!("canon.{}", id.to_lowercase());
    let out = crate::i18n::t(lang, &key, &[]);
    if out == key {
        id.to_string()
    } else {
        out
    }
}

pub const OT_NT_DIVIDE: usize = 39;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_canon_section_is_named_in_every_language() {
        use crate::i18n::Lang;
        for (id, _, _) in CANON_SEGMENTS {
            for lang in Lang::ALL {
                let out = segment_label(id, lang);
                assert!(!out.is_empty(), "{id} is unnamed in {}", lang.code());
                assert!(!out.starts_with("canon."), "{id} in {} fell through to the raw key `{out}`", lang.code());
                if lang != Lang::En {
                    assert_ne!(
                        out,
                        id,
                        "{id} is untranslated in {} — the fallback is English, so a \
                         missing key looks like a deliberate choice unless this fails",
                        lang.code()
                    );
                }
            }
        }
        assert_eq!(segment_label("Gospels", Lang::En), "Gospels");
        assert_eq!(segment_label("Apocrypha", Lang::En), "Apocrypha");
    }

    #[test]
    fn ref_key_roundtrip() {
        let r = VRef::new("Gen", 1, 7);
        assert_eq!(r.ref_key(), "Gen 1:7");
        assert_eq!(VRef::parse_ref_key("Gen 1:7"), Some(r));
        assert_eq!(VRef::parse_ref_key("  1Cor 13:4  "), Some(VRef::new("1Cor", 13, 4)));
        assert_eq!(VRef::parse_ref_key("garbage"), None);
        assert_eq!(VRef::parse_ref_key("Gen 1"), None);
    }

    #[test]
    fn display_uses_names() {
        assert_eq!(VRef::new("1Cor", 13, 4).display(), "1 Corinthians 13:4");
    }

    #[test]
    fn reading_order_is_canonical_not_alphabetical() {
        let gen = VRef::new("Gen", 1, 1);
        let john = VRef::new("John", 3, 16);
        assert!(gen.reading_key() < john.reading_key());
        assert!(VRef::new("1Cor", 1, 1) < VRef::new("Gen", 1, 1));
    }

    #[test]
    fn a_reference_localizes_its_book_and_its_separator() {
        use crate::i18n::Lang;
        let v = VRef::new("John", 3, 16);

        assert_eq!(v.display(), "John 3:16");
        assert_eq!(v.display_in(Lang::En), "John 3:16");
        assert_eq!(v.display_in(Lang::De), "Johannes 3,16");
        assert_eq!(VRef::new("Ezek", 1, 1).display_in(Lang::De), "Hesekiel 1,1");
        assert_eq!(VRef::new("Gen", 1, 7).display_in(Lang::De), "1. Mose 1,7");

        assert_eq!(v.chapter_display_in(Lang::En), "John 3");
        assert_eq!(v.chapter_display_in(Lang::De), "Johannes 3");

        assert_eq!(v.ref_key(), "John 3:16");
        for lang in Lang::ALL {
            let _ = v.display_in(lang);
            assert_eq!(v.ref_key(), "John 3:16", "ref_key moved under {}", lang.code());
        }
        assert_eq!(VRef::parse_ref_key(&v.ref_key()), Some(v));
    }
}
