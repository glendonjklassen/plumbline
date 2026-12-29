use std::collections::HashMap;
use std::path::Path;

use serde::Deserialize;

use crate::reference::VRef;
use crate::rows::Pairing;

pub const FORMAT: &str = "plumbline-alignment-v1";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Group {
    #[serde(default)]
    pub g: Vec<u16>,
    #[serde(default)]
    pub e: Vec<u16>,
    #[serde(default)]
    pub h: Vec<u16>,
}

#[derive(Deserialize)]
struct HeaderWire {
    format: String,
    original: String,
    bible: String,
}

#[derive(Deserialize)]
struct VerseWire {
    b: String,
    c: u16,
    v: u16,
    groups: Vec<Group>,
}

#[derive(Debug, Clone, Default)]
pub struct Alignment {
    original: String,
    bible: String,
    verses: HashMap<VRef, Vec<Group>>,
}

impl Alignment {
    pub fn parse(text: &str) -> Option<Alignment> {
        let mut lines = text.lines().filter(|l| !l.trim().is_empty());
        let header: HeaderWire = serde_json::from_str(lines.next()?).ok()?;
        if header.format != FORMAT {
            return None;
        }
        let mut verses = HashMap::new();
        for line in lines {
            let Ok(w) = serde_json::from_str::<VerseWire>(line) else { continue };
            verses.insert(VRef::new(w.b, w.c, w.v), w.groups);
        }
        Some(Alignment { original: header.original, bible: header.bible, verses })
    }

    pub fn load(path: impl AsRef<Path>) -> Option<Alignment> {
        Alignment::parse(&std::fs::read_to_string(path).ok()?)
    }

    pub fn joins(&self, original_tokenization: &str, bible_tokenization: &str) -> bool {
        self.original == original_tokenization && self.bible == bible_tokenization
    }

    pub fn len(&self) -> usize {
        self.verses.len()
    }

    pub fn is_empty(&self) -> bool {
        self.verses.is_empty()
    }

    pub fn groups(&self, vref: &VRef) -> Option<&[Group]> {
        self.verses.get(vref).map(Vec::as_slice)
    }

    pub fn pairing(&self, vref: &VRef, original_words: usize, bible_words: usize) -> Option<Pairing> {
        let groups = self.groups(vref)?;
        let mut seen = vec![false; original_words];
        let mut of_bible: Vec<Vec<u16>> = vec![Vec::new(); bible_words];
        let mut of_original: Vec<Vec<u16>> = vec![Vec::new(); original_words];
        for group in groups {
            let mut numbers: Vec<u16> = group.g.iter().map(|g| g + 1).collect();
            numbers.sort_unstable();
            for g in &group.g {
                let slot = seen.get_mut(*g as usize)?;
                if std::mem::replace(slot, true) {
                    return None;
                }
            }
            for g in &group.g {
                of_original[*g as usize].clone_from(&numbers);
            }
            for e in &group.e {
                let partners = of_bible.get_mut(*e as usize)?;
                if !partners.is_empty() {
                    return None;
                }
                partners.clone_from(&numbers);
            }
        }
        seen.iter().all(|s| *s).then_some(Pairing { of_bible, of_original })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::load_corpus;
    use crate::original::ORIGINALS;
    use std::path::PathBuf;

    const SMALL: &str = concat!(
        r#"{"format":"plumbline-alignment-v1","original":"tr1894-tok1","bible":"kjv1769-tok2","verses":1}"#,
        "\n",
        r#"{"b":"John","c":1,"v":1,"groups":[{"g":[0],"e":[0]},{"g":[1,2],"e":[1,2],"h":[2]},{"g":[3]}]}"#,
        "\n",
    );

    fn john() -> VRef {
        VRef::new("John", 1, 1)
    }

    #[test]
    fn a_group_gives_each_of_its_bible_words_every_one_of_its_greek_words() {
        let a = Alignment::parse(SMALL).unwrap();
        assert!(a.joins("tr1894-tok1", "kjv1769-tok2"));
        assert!(!a.joins("tr1894-tok1", "own-tok1"));
        let p = a.pairing(&john(), 4, 4).unwrap();
        assert_eq!(p.of_bible, vec![vec![1], vec![2, 3], vec![2, 3], vec![]]);
        assert_eq!(p.of_original, vec![vec![1], vec![2, 3], vec![2, 3], vec![4]]);
        assert_eq!(p.group(1), [2, 3]);
    }

    #[test]
    fn a_verse_the_file_does_not_hold_has_no_pairing() {
        let a = Alignment::parse(SMALL).unwrap();
        assert!(a.pairing(&VRef::new("John", 1, 2), 4, 4).is_none());
    }

    #[test]
    fn a_verse_whose_words_do_not_fit_the_text_has_no_pairing() {
        let a = Alignment::parse(SMALL).unwrap();
        assert!(a.pairing(&john(), 3, 4).is_none());
        assert!(a.pairing(&john(), 5, 4).is_none());
        assert!(a.pairing(&john(), 4, 2).is_none());
    }

    #[test]
    fn a_word_named_twice_has_no_pairing() {
        let twice = SMALL.replace(r#"{"g":[3]}"#, r#"{"g":[3],"e":[0]}"#);
        assert!(Alignment::parse(&twice).unwrap().pairing(&john(), 4, 4).is_none());
        let greek_twice = SMALL.replace(r#"{"g":[3]}"#, r#"{"g":[3,0]}"#);
        assert!(Alignment::parse(&greek_twice).unwrap().pairing(&john(), 4, 4).is_none());
    }

    #[test]
    fn another_format_is_not_read() {
        assert!(Alignment::parse(&SMALL.replace("alignment-v1", "alignment-v9")).is_none());
        assert!(Alignment::parse("").is_none());
    }

    #[test]
    fn every_shipped_alignment_fits_the_shipped_texts() {
        let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data");
        for original in &ORIGINALS {
            let Ok(greek) = load_corpus(data.join(original.corpus.file)) else { continue };
            for spec in original.alignments {
                let Some(a) = Alignment::load(data.join(spec.file)) else { continue };
                assert!(a.joins(original.corpus.tokenization, spec.bible_tokenization), "{}", spec.file);
                let bible = load_corpus(data.join(spec.bible_file)).unwrap();
                assert_eq!(bible.tokenization_version(), spec.bible_tokenization);
                assert!(!a.is_empty());
                for vref in a.verses.keys() {
                    let g = greek.verse(vref).unwrap_or_else(|| panic!("{vref} is not in the Greek"));
                    let b = bible.verse(vref).unwrap_or_else(|| panic!("{vref} is not in the Bible"));
                    assert!(a.pairing(vref, g.tokens.len(), b.tokens.len()).is_some(), "{vref} does not fit");
                }
            }
        }
    }

    #[test]
    fn the_shipped_john_1_1_joins_each_article_to_its_noun() {
        let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let Some(a) = Alignment::load(data.join(ORIGINALS[0].alignments[0].file)) else { return };
        let greek = load_corpus(data.join(ORIGINALS[0].corpus.file)).unwrap();
        let bible = load_corpus(data.join(ORIGINALS[0].alignments[0].bible_file)).unwrap();
        let (g, b) = (greek.verse(&john()).unwrap(), bible.verse(&john()).unwrap());
        let p = a.pairing(&john(), g.tokens.len(), b.tokens.len()).unwrap();
        let greek_of =
            |i: usize| -> Vec<&str> { p.partners(i).iter().map(|n| g.tokens[*n as usize - 1].word.as_str()).collect() };
        let at = |word: &str, nth: usize| {
            b.tokens.iter().enumerate().filter(|(_, t)| t.word == word).nth(nth).map(|(i, _)| i).unwrap()
        };
        assert_eq!(greek_of(at("the", 1)), ["ὁ", "λόγος"]);
        assert_eq!(greek_of(at("Word", 0)), ["ὁ", "λόγος"]);
        assert_eq!(greek_of(at("God", 0)), ["τὸν", "Θεόν"]);
        assert_eq!(greek_of(at("God", 1)), ["Θεὸς"]);
        assert_eq!(greek_of(at("beginning", 0)), ["ἀρχῇ"]);
        assert_eq!(greek_of(at("the", 0)), ["ἀρχῇ"]);
    }
}
