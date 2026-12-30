use crate::i18n::Script;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Font {
    #[default]
    EbGaramond,
    Literata,
    Inter,
    FiraCode,
    AtkinsonHyperlegible,
    Amiri,
    NotoSerifGurmukhi,
    NotoSerifDevanagari,
    NotoSerifTC,
    FrankRuhlLibre,
}

impl Font {
    pub fn token(self) -> &'static str {
        match self {
            Font::EbGaramond => "eb-garamond",
            Font::Literata => "literata",
            Font::Inter => "inter",
            Font::FiraCode => "fira-code",
            Font::AtkinsonHyperlegible => "atkinson-hyperlegible",
            Font::Amiri => "amiri",
            Font::NotoSerifGurmukhi => "noto-serif-gurmukhi",
            Font::NotoSerifDevanagari => "noto-serif-devanagari",
            Font::NotoSerifTC => "noto-serif-tc",
            Font::FrankRuhlLibre => "frank-ruhl-libre",
        }
    }

    pub fn parse(t: &str) -> Option<Font> {
        match t {
            "eb-garamond" => Some(Font::EbGaramond),
            "literata" => Some(Font::Literata),
            "inter" => Some(Font::Inter),
            "fira-code" => Some(Font::FiraCode),
            "atkinson-hyperlegible" => Some(Font::AtkinsonHyperlegible),
            "amiri" => Some(Font::Amiri),
            "noto-serif-gurmukhi" => Some(Font::NotoSerifGurmukhi),
            "noto-serif-devanagari" => Some(Font::NotoSerifDevanagari),
            "noto-serif-tc" => Some(Font::NotoSerifTC),
            "frank-ruhl-libre" => Some(Font::FrankRuhlLibre),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Font::EbGaramond => "EB Garamond",
            Font::Literata => "Literata",
            Font::Inter => "Inter",
            Font::FiraCode => "Fira Code",
            Font::AtkinsonHyperlegible => "Atkinson Hyperlegible",
            Font::Amiri => "Amiri",
            Font::NotoSerifGurmukhi => "Noto Serif Gurmukhi",
            Font::NotoSerifDevanagari => "Noto Serif Devanagari",
            Font::NotoSerifTC => "Noto Serif TC",
            Font::FrankRuhlLibre => "Frank Ruhl Libre",
        }
    }

    pub fn has_italic(self) -> bool {
        !matches!(
            self,
            Font::FiraCode
                | Font::Amiri
                | Font::NotoSerifGurmukhi
                | Font::NotoSerifDevanagari
                | Font::NotoSerifTC
                | Font::FrankRuhlLibre
        )
    }

    pub fn static_bold(self) -> bool {
        matches!(self, Font::AtkinsonHyperlegible)
    }

    pub fn script(self) -> Script {
        match self {
            Font::EbGaramond | Font::Literata | Font::Inter | Font::FiraCode | Font::AtkinsonHyperlegible => {
                Script::Latin
            }
            Font::Amiri => Script::Arabic,
            Font::NotoSerifGurmukhi => Script::Gurmukhi,
            Font::NotoSerifDevanagari => Script::Devanagari,
            Font::NotoSerifTC => Script::Han,
            Font::FrankRuhlLibre => Script::Hebrew,
        }
    }

    pub fn offered_for(self, lang: crate::i18n::Lang) -> bool {
        self.script() == lang.script()
    }

    pub fn all_for(lang: crate::i18n::Lang) -> Vec<Font> {
        Font::ALL.into_iter().filter(|f| f.offered_for(lang)).collect()
    }

    pub fn scale(self) -> f32 {
        match self {
            Font::EbGaramond => 1.0,
            Font::Literata => 0.89,
            Font::Inter => 0.87,
            Font::FiraCode => 0.88,
            Font::AtkinsonHyperlegible => 0.90,
            Font::Amiri => 1.06,
            Font::NotoSerifGurmukhi | Font::NotoSerifDevanagari => 0.82,
            Font::NotoSerifTC => 0.95,
            Font::FrankRuhlLibre => 1.0,
        }
    }

    pub const ALL: [Font; 10] = [
        Font::EbGaramond,
        Font::Literata,
        Font::Inter,
        Font::FiraCode,
        Font::AtkinsonHyperlegible,
        Font::Amiri,
        Font::NotoSerifGurmukhi,
        Font::NotoSerifDevanagari,
        Font::NotoSerifTC,
        Font::FrankRuhlLibre,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_round_trip() {
        for f in Font::ALL {
            assert_eq!(Font::parse(f.token()), Some(f), "{} does not round-trip", f.name());
        }
    }

    #[test]
    fn an_unknown_token_is_none_rather_than_a_default() {
        assert_eq!(Font::parse("helvetica"), None);
        assert_eq!(Font::parse(""), None);
        assert_eq!(Font::parse("EB Garamond"), None, "the NAME is not the token");
    }

    #[test]
    fn every_variant_is_in_all() {
        for f in [
            Font::EbGaramond,
            Font::Literata,
            Font::Inter,
            Font::FiraCode,
            Font::AtkinsonHyperlegible,
            Font::Amiri,
            Font::NotoSerifGurmukhi,
            Font::NotoSerifDevanagari,
            Font::NotoSerifTC,
            Font::FrankRuhlLibre,
        ] {
            assert!(Font::ALL.contains(&f), "{} is missing from Font::ALL", f.name());
        }
        assert_eq!(Font::ALL.len(), 10);
    }

    #[test]
    fn every_shipped_language_has_at_least_one_face() {
        for lang in crate::i18n::Lang::ALL {
            let offered = Font::all_for(lang);
            assert!(!offered.is_empty(), "{} is offered no face at all", lang.code());
            for f in &offered {
                assert_eq!(f.script(), lang.script(), "{} is offered {}", lang.code(), f.name());
            }
        }
    }

    #[test]
    fn a_face_is_offered_exactly_where_it_can_set_the_text() {
        for f in Font::ALL {
            for lang in crate::i18n::Lang::ALL {
                assert_eq!(f.offered_for(lang), f.script() == lang.script(), "{} for {}", f.name(), lang.code());
            }
        }
        assert!(Font::NotoSerifGurmukhi.offered_for(crate::i18n::Lang::Pa));
        assert!(!Font::NotoSerifGurmukhi.offered_for(crate::i18n::Lang::Hi));
        assert!(!Font::EbGaramond.offered_for(crate::i18n::Lang::Pa));
        assert!(!Font::Amiri.offered_for(crate::i18n::Lang::Hi));
    }

    #[test]
    fn each_non_latin_script_has_exactly_one_face() {
        for script in [Script::Arabic, Script::Gurmukhi, Script::Devanagari, Script::Han] {
            let n = Font::ALL.iter().filter(|f| f.script() == script).count();
            assert_eq!(n, 1, "{script:?} has {n} faces");
        }
    }

    #[test]
    fn tokens_and_names_are_distinct() {
        let mut tokens: Vec<&str> = Font::ALL.iter().map(|f| f.token()).collect();
        let mut names: Vec<&str> = Font::ALL.iter().map(|f| f.name()).collect();
        tokens.sort_unstable();
        tokens.dedup();
        names.sort_unstable();
        names.dedup();
        assert_eq!(tokens.len(), Font::ALL.len(), "two faces share a token");
        assert_eq!(names.len(), Font::ALL.len(), "two faces share a name");
    }

    #[test]
    fn the_default_is_the_shipped_face() {
        assert_eq!(Font::default(), Font::EbGaramond);
    }

    #[test]
    fn the_default_face_scales_by_exactly_one() {
        assert_eq!(Font::default().scale(), 1.0);
    }

    #[test]
    fn scales_are_a_partial_correction_not_an_equalisation() {
        for f in Font::ALL {
            let s = f.scale();
            assert!(s > 0.64 && s < 1.13, "{} scales by {}", f.name(), s);
        }
    }

    #[test]
    fn only_the_latin_reading_faces_carry_an_italic() {
        for f in [Font::FiraCode, Font::Amiri, Font::NotoSerifGurmukhi, Font::NotoSerifDevanagari, Font::NotoSerifTC] {
            assert!(!f.has_italic(), "{} ships no italic", f.name());
        }
        for f in [Font::EbGaramond, Font::Literata, Font::Inter, Font::AtkinsonHyperlegible] {
            assert!(f.has_italic(), "{} should have an italic", f.name());
        }
    }

    #[test]
    fn only_atkinson_carries_a_static_bold() {
        assert!(Font::AtkinsonHyperlegible.static_bold());
        for f in [
            Font::EbGaramond,
            Font::Literata,
            Font::Inter,
            Font::FiraCode,
            Font::NotoSerifGurmukhi,
            Font::NotoSerifDevanagari,
        ] {
            assert!(!f.static_bold(), "{} is a variable family", f.name());
        }
    }
}
