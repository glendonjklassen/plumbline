use std::collections::HashMap;
use std::sync::OnceLock;

use crate::i18n::Lang;
use crate::reference::VRef;

fn printed_map(lang: Lang) -> &'static HashMap<String, (u16, u16)> {
    static MAPS: [OnceLock<HashMap<String, (u16, u16)>>; Lang::COUNT] = [const { OnceLock::new() }; Lang::COUNT];
    MAPS[lang as usize].get_or_init(|| {
        let mut m = HashMap::new();
        let Some(spec) = lang.spec().numbering else { return m };
        for line in spec.table.lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let mut f = line.split('\t');
            let (Some(osis), Some(ch), Some(vs), Some(ger)) = (f.next(), f.next(), f.next(), f.next()) else {
                continue;
            };
            let Some((gc, gv)) = ger.trim().split_once(':') else { continue };
            let (Ok(ch), Ok(vs), Ok(gc), Ok(gv)) =
                (ch.parse::<u16>(), vs.parse::<u16>(), gc.parse::<u16>(), gv.parse::<u16>())
            else {
                continue;
            };
            m.insert(format!("{osis} {ch}:{vs}"), (gc, gv));
        }
        m
    })
}

pub fn printed_as(lang: Lang, vref: &VRef) -> Option<String> {
    let (c, v) = printed_map(lang).get(&vref.ref_key()).copied()?;
    Some(crate::i18n::t(lang, "ref.chapterVerse", &[("chapter", &c.to_string()), ("verse", &v.to_string())]))
}

pub fn printed_note(lang: Lang, vref: &VRef) -> Option<String> {
    let printed = printed_as(lang, vref)?;
    let tradition = lang.spec().numbering.map(|n| n.label).unwrap_or_default();
    Some(crate::i18n::t(lang, "ref.printedAs", &[("tradition", tradition), ("ref", &printed)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_loads_and_is_the_size_the_corpus_produced() {
        let m = printed_map(Lang::De);
        assert!(m.len() > 300, "the Luther numbering table has only {} entries", m.len());
    }

    #[test]
    fn the_french_and_chinese_tables_load_at_their_produced_sizes() {
        assert!(
            printed_map(Lang::Fr).len() > 1200,
            "the Ostervald table has only {} entries",
            printed_map(Lang::Fr).len()
        );
        assert_eq!(printed_map(Lang::Zht).len(), 22, "the CUV table changed size");
        assert_eq!(printed_map(Lang::Zht), printed_map(Lang::Zhs));
    }

    #[test]
    fn the_new_classic_disagreements_are_named() {
        assert_eq!(printed_map(Lang::Fr).get("Jonah 1:17").copied(), Some((2, 1)));
        assert_eq!(printed_map(Lang::Fr).get("Ps 3:1").copied(), Some((3, 2)));
        assert_eq!(printed_map(Lang::Zht).get("John 7:53").copied(), Some((8, 1)));
        assert_eq!(printed_map(Lang::Zhs).get("1Chr 22:1").copied(), Some((21, 31)));
        assert_eq!(printed_as(Lang::Fr, &VRef::new("John", 3, 16)), None);
        assert_eq!(printed_as(Lang::Zht, &VRef::new("John", 3, 16)), None);
    }

    #[test]
    fn a_language_whose_tradition_agrees_has_no_table_and_that_is_not_a_gap() {
        assert!(printed_map(Lang::Es).is_empty(), "Spanish grew a numbering table without one being written");
        assert_eq!(printed_as(Lang::Es, &VRef::new("Mal", 4, 1)), None);
        assert_eq!(printed_note(Lang::Es, &VRef::new("Joel", 3, 1)), None);
    }

    #[test]
    fn the_classic_disagreements_are_named() {
        assert_eq!(printed_as(Lang::De, &VRef::new("Mal", 4, 1)), Some("3,19".to_string()));
        assert_eq!(printed_as(Lang::De, &VRef::new("Joel", 2, 28)), Some("3,1".to_string()));
        assert_eq!(printed_as(Lang::De, &VRef::new("Joel", 3, 1)), Some("4,1".to_string()));
        assert_eq!(printed_as(Lang::De, &VRef::new("Gen", 31, 55)), Some("32,1".to_string()));
    }

    #[test]
    fn where_the_traditions_agree_nothing_is_said() {
        assert_eq!(printed_as(Lang::De, &VRef::new("John", 3, 16)), None);
        assert_eq!(printed_as(Lang::De, &VRef::new("Rom", 5, 8)), None);
        assert_eq!(printed_as(Lang::En, &VRef::new("Mal", 4, 1)), None);
        assert_eq!(printed_note(Lang::En, &VRef::new("Mal", 4, 1)), None);
    }

    #[test]
    fn the_note_reads_as_a_reference_a_reader_can_look_up() {
        let note = printed_note(Lang::De, &VRef::new("Mal", 4, 1)).expect("Malachi 4:1 disagrees");
        assert!(note.contains("3,19"), "the note does not carry the German number: {note}");
        assert!(note.contains("Luther"), "the note does not say whose numbering it is: {note}");
    }
}
