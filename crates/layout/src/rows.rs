use plumbline_core::corpus::{Token, Verse};
use plumbline_core::rows::{pair, Pairing, Part, Row, RowSet};
use plumbline_core::VRef;

use crate::{DisplayList, ItemKind, LayoutConfig, Measure, PlacedItem};

pub const MARK_SCALE: f32 = 0.58;
pub const MARK_GAP: f32 = 0.08;
pub const PAIR_DROP: f32 = 0.84;
pub const PAIR_GAP: f32 = 0.22;

pub struct RowVerse<'a> {
    pub bible: &'a Verse,
    pub original: Option<&'a Verse>,
    pub aligned: Option<Pairing>,
}

#[derive(Debug, Clone, Copy)]
pub struct RowsConfig {
    pub rows: RowSet,
    pub marked: Option<u16>,
    pub word_space: f32,
    pub original_scale: f32,
    pub roman_scale: f32,
    pub original_rtl: bool,
    pub romanise: fn(&Token) -> String,
}

struct Unit {
    top: String,
    top_w: f32,
    under: Option<(String, f32)>,
    mark: Option<(String, f32)>,
    token_index: u32,
    flags: u32,
    strongs: Vec<String>,
    links: Vec<u16>,
    part: Part,
}

impl Unit {
    fn width(&self, mark_gap: f32) -> f32 {
        let over = self.top_w + self.mark.as_ref().map_or(0.0, |(_, w)| mark_gap + *w);
        over.max(self.under.as_ref().map_or(0.0, |(_, w)| *w))
    }
}

fn mark_of<M: Measure>(m: &M, links: &[u16]) -> Option<(String, f32)> {
    if links.is_empty() {
        return None;
    }
    let text = links.iter().map(u16::to_string).collect::<Vec<_>>().join(",");
    let w = m.text_width(&text) * MARK_SCALE;
    Some((text, w))
}

fn original_units<M: Measure>(
    m: &M,
    verse: &Verse,
    pairing: Option<&Pairing>,
    rc: &RowsConfig,
    marked: bool,
) -> Vec<Unit> {
    let rows = rc.rows;
    verse
        .tokens
        .iter()
        .enumerate()
        .filter(|(_, t)| !t.word.is_empty())
        .map(|(i, t)| {
            let said = (rc.romanise)(t);
            let (top, top_w, under) = if rows.original {
                let greek = t.render();
                let w = m.text_width(&greek) * rc.original_scale;
                (greek, w, rows.roman.then(|| (said.clone(), m.text_width(&said) * rc.roman_scale)))
            } else {
                let w = m.text_width(&said) * rc.roman_scale;
                (said, w, None)
            };
            let own = [i as u16 + 1];
            let links = pairing.map_or_else(|| own.to_vec(), |p| p.group(i));
            Unit {
                top_w,
                top,
                under,
                mark: if marked { mark_of(m, &own) } else { None },
                token_index: i as u32,
                flags: 0,
                strongs: t.strongs.clone(),
                links,
                part: pairing.map_or(Part::Whole, |p| p.part_of_original(i, &verse.tokens)),
            }
        })
        .collect()
}

fn bible_units<M: Measure>(m: &M, verse: &Verse, pairing: Option<&Pairing>, marked: bool) -> Vec<Unit> {
    verse
        .tokens
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            let top = t.render();
            if top.is_empty() {
                return None;
            }
            let links = pairing.map(|p| p.partners(i).to_vec()).unwrap_or_default();
            Some(Unit {
                top_w: m.text_width(&top),
                top,
                under: None,
                mark: if marked { mark_of(m, &links) } else { None },
                token_index: i as u32,
                flags: t.flags,
                strongs: t.strongs.clone(),
                links,
                part: pairing.map_or(Part::Whole, |p| p.part_of_bible(i)),
            })
        })
        .collect()
}

struct Flow<'a> {
    cfg: &'a LayoutConfig,
    indent: f32,
    y: f32,
}

#[derive(Clone, Copy)]
struct Band {
    row: Row,
    scale: f32,
    under_scale: f32,
    space: f32,
    mirror: bool,
}

impl Flow<'_> {
    fn place(&mut self, items: &mut Vec<PlacedItem>, units: Vec<Unit>, vref: &VRef, band: Band) {
        let Band { row: top_row, scale, under_scale, space, mirror } = band;
        if units.is_empty() {
            return;
        }
        let lh = self.cfg.line_height;
        let column = (self.cfg.width - self.indent).max(1.0);
        let mark_gap = lh * MARK_GAP;
        let paired = units.iter().any(|u| u.under.is_some());
        let top_h = lh * scale;
        let under_h = lh * under_scale;
        let drop = top_h * PAIR_DROP;
        let advance = if paired { drop + under_h * PAIR_DROP + lh * PAIR_GAP } else { top_h };
        let mut x = 0.0f32;
        let mut started = false;
        for u in units {
            let w = u.width(mark_gap);
            if started && x + w > column {
                x = 0.0;
                self.y += advance;
            }
            let at = |offset: f32, width: f32| {
                if mirror {
                    self.indent + column - (x + offset) - width
                } else {
                    self.indent + x + offset
                }
            };
            let word = ItemKind::Word { verse: vref.clone(), token_index: u.token_index };
            if let Some((text, mw)) = u.mark {
                items.push(PlacedItem {
                    x: at(u.top_w + mark_gap, mw),
                    y: self.y,
                    w: mw,
                    h: lh,
                    text,
                    kind: ItemKind::Mark { verse: vref.clone() },
                    flags: 0,
                    strongs: Vec::new(),
                    row: top_row,
                    links: u.links.clone(),
                    part: Part::Whole,
                });
            }
            if let Some((text, uw)) = u.under {
                items.push(PlacedItem {
                    x: at(0.0, uw),
                    y: self.y + drop,
                    w: uw,
                    h: under_h,
                    text,
                    kind: word.clone(),
                    flags: 0,
                    strongs: u.strongs.clone(),
                    row: Row::Roman,
                    links: u.links.clone(),
                    part: u.part,
                });
            }
            items.push(PlacedItem {
                x: at(0.0, u.top_w),
                y: self.y,
                w: u.top_w,
                h: top_h,
                text: u.top,
                kind: word,
                flags: u.flags,
                strongs: u.strongs,
                row: top_row,
                links: u.links,
                part: u.part,
            });
            x += w + space;
            started = true;
        }
        self.y += if paired { drop + under_h } else { top_h };
    }
}

pub fn layout_rows<M: Measure>(verses: &[RowVerse], m: &M, cfg: &LayoutConfig, rc: &RowsConfig) -> DisplayList {
    let label = |vi: usize, v: &Verse| {
        if cfg.chapter_label && vi == 0 {
            format!("{}:{}", v.chapter, v.verse)
        } else {
            v.verse.to_string()
        }
    };
    let numbers: Vec<(String, f32)> = verses
        .iter()
        .enumerate()
        .map(|(vi, v)| {
            let text = label(vi, v.bible);
            let w = if cfg.verse_numbers { m.text_width(&text) } else { 0.0 };
            (text, w)
        })
        .collect();
    let widest = numbers.iter().map(|(_, w)| *w).fold(0.0f32, f32::max);
    let indent = if cfg.verse_numbers { widest + cfg.verse_num_gap } else { 0.0 };
    let above = if rc.rows.original {
        Band {
            row: Row::Original,
            scale: rc.original_scale,
            under_scale: rc.roman_scale,
            space: rc.word_space,
            mirror: rc.original_rtl,
        }
    } else {
        Band { row: Row::Roman, scale: rc.roman_scale, under_scale: 1.0, space: rc.word_space, mirror: rc.original_rtl }
    };
    let below = Band { row: Row::Bible, scale: 1.0, under_scale: 1.0, space: cfg.space_width, mirror: cfg.rtl };

    let mut items: Vec<PlacedItem> = Vec::new();
    let mut flow = Flow { cfg, indent, y: 0.0 };
    for (vi, (v, (number, num_w))) in verses.iter().zip(numbers).enumerate() {
        if vi > 0 {
            flow.y += cfg.para_spacing;
        }
        let vref = v.bible.vref();
        let marked = rc.marked == Some(v.bible.verse);
        if cfg.verse_numbers {
            items.push(PlacedItem {
                x: indent - cfg.verse_num_gap - num_w,
                y: flow.y,
                w: num_w,
                h: cfg.line_height,
                text: number,
                kind: ItemKind::VerseNumber(v.bible.verse),
                flags: 0,
                strongs: Vec::new(),
                row: Row::Bible,
                links: Vec::new(),
                part: Part::Whole,
            });
        }
        let before = flow.y;
        let pairing = v.original.map(|o| v.aligned.clone().unwrap_or_else(|| pair(&o.tokens, &v.bible.tokens)));
        if let Some(o) = v.original {
            flow.place(&mut items, original_units(m, o, pairing.as_ref(), rc, marked), &vref, above);
        }
        if rc.rows.bible || v.original.is_none() {
            let units = bible_units(m, v.bible, pairing.as_ref(), marked);
            flow.place(&mut items, units, &vref, below);
        }
        if flow.y == before {
            flow.y += cfg.line_height;
        }
    }

    let height = if items.is_empty() { 0.0 } else { flow.y };
    DisplayList {
        items,
        height,
        width: cfg.width,
        rtl: cfg.rtl,
        mark_scale: MARK_SCALE,
        original_scale: rc.original_scale,
        roman_scale: rc.roman_scale,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plumbline_core::corpus;

    struct Mono;
    impl Measure for Mono {
        fn text_width(&self, text: &str) -> f32 {
            text.chars().count() as f32 * 10.0
        }
    }

    const GREEK: &str = concat!(
        r#"{"format":"x","tokenization":"tr1894-tok1","verses":1}"#,
        "\n",
        r#"{"b":"John","c":3,"t":[["","Οὕτω","",["G3779"],0],["","γὰρ","",["G1063"],0],["","ἠγάπησεν","",["G25"],0],["","ὁ","",["G3588"],0],["","Θεὸς","",["G2316"],0],["","τὸν","",["G3588"],0],["","κόσμον",",",["G2889"],0]],"v":16}"#,
    );
    const ENGLISH: &str = concat!(
        r#"{"format":"x","tokenization":"kjv1769-tok2","verses":2}"#,
        "\n",
        r#"{"b":"John","c":3,"t":[["","For","",["G1063"],0],["","God","",["G2316"],0],["","so","",["G3779"],0],["","loved","",["G25"],0],["","the","",["G2889"],0],["","world",",",["G2889"],0]],"v":16}"#,
        "\n",
        r#"{"b":"John","c":3,"t":[["","For","",["G1063"],0],["","God","",["G2316"],0]],"v":17}"#,
    );

    fn lay(rows: &str, marked: Option<u16>, width: f32) -> DisplayList {
        lay_sized(rows, marked, width, 1.0, 1.0)
    }

    #[test]
    fn a_smaller_row_is_narrower_and_shorter_and_the_bible_is_untouched() {
        let full = lay("greek,roman,bible", None, 10_000.0);
        let small = lay_sized("greek,roman,bible", None, 10_000.0, 0.8, 0.5);
        let word = |dl: &DisplayList, row: Row, text: &str| {
            dl.items.iter().find(|it| it.row == row && it.text == text).cloned().unwrap()
        };
        assert_eq!(word(&small, Row::Original, "ἠγάπησεν").w, word(&full, Row::Original, "ἠγάπησεν").w * 0.8);
        assert_eq!(word(&small, Row::Roman, "eegápeesen").w, word(&full, Row::Roman, "eegápeesen").w * 0.5);
        assert_eq!(word(&small, Row::Roman, "eegápeesen").h, 10.0);
        assert_eq!(word(&small, Row::Bible, "loved").w, word(&full, Row::Bible, "loved").w);
        assert_eq!(word(&small, Row::Bible, "loved").h, 20.0);
        assert!(word(&small, Row::Bible, "loved").y < word(&full, Row::Bible, "loved").y);
        assert!(small.height < full.height);
        assert_eq!((small.original_scale, small.roman_scale), (0.8, 0.5));
    }

    fn lay_sized(rows: &str, marked: Option<u16>, width: f32, original_scale: f32, roman_scale: f32) -> DisplayList {
        lay_aligned(rows, marked, width, (original_scale, roman_scale), None)
    }

    fn lay_aligned(
        rows: &str,
        marked: Option<u16>,
        width: f32,
        (original_scale, roman_scale): (f32, f32),
        aligned: Option<&Pairing>,
    ) -> DisplayList {
        let g = corpus::from_str(GREEK).unwrap();
        let e = corpus::from_str(ENGLISH).unwrap();
        let greek = g.chapter_verses("John", 3);
        let verses: Vec<RowVerse> = e
            .chapter_verses("John", 3)
            .iter()
            .map(|b| RowVerse {
                bible: b,
                original: greek.iter().find(|o| o.verse == b.verse),
                aligned: aligned.filter(|_| b.verse == 16).cloned(),
            })
            .collect();
        let cfg = LayoutConfig { width, line_height: 20.0, space_width: 5.0, ..Default::default() };
        let rc = RowsConfig {
            rows: RowSet::parse(rows),
            marked,
            word_space: 5.0,
            original_scale,
            roman_scale,
            original_rtl: false,
            romanise: plumbline_core::greek::romanise_token,
        };
        layout_rows(&verses, &Mono, &cfg, &rc)
    }

    const HEBREW: &str = concat!(
        r#"{"format":"x","tokenization":"wlc-tok1","verses":1}"#,
        "\n",
        r#"{"b":"Gen","c":1,"t":[["","בְּרֵאשִׁית","",["H7225"],0],["","בָּרָא","",["H1254"],0],["","אֱלֹהִים","",["H430"],0]],"v":1}"#,
    );
    const GENESIS: &str = concat!(
        r#"{"format":"x","tokenization":"kjv1769-tok2","verses":1}"#,
        "\n",
        r#"{"b":"Gen","c":1,"t":[["","In","",[],0],["","the","",[],0],["","beginning","",["H7225"],0],["","God","",["H430"],0],["","created","",["H1254"],0]],"v":1}"#,
    );

    #[test]
    fn a_right_to_left_original_starts_at_the_right_edge_and_the_bible_stays_at_the_left() {
        let h = corpus::from_str(HEBREW).unwrap();
        let e = corpus::from_str(GENESIS).unwrap();
        let hebrew = h.chapter_verses("Gen", 1);
        let verses: Vec<RowVerse> = e
            .chapter_verses("Gen", 1)
            .iter()
            .map(|b| RowVerse { bible: b, original: hebrew.iter().find(|o| o.verse == b.verse), aligned: None })
            .collect();
        let cfg = LayoutConfig { width: 1_000.0, line_height: 20.0, space_width: 5.0, ..Default::default() };
        let rc = RowsConfig {
            rows: RowSet::parse("greek,roman,bible"),
            marked: None,
            word_space: 5.0,
            original_scale: 1.0,
            roman_scale: 1.0,
            original_rtl: true,
            romanise: plumbline_core::hebrew::romanise_token,
        };
        let dl = layout_rows(&verses, &Mono, &cfg, &rc);
        let word = |row: Row, text: &str| dl.items.iter().find(|it| it.row == row && it.text == text).cloned().unwrap();
        let first = word(Row::Original, "בְּרֵאשִׁית");
        let second = word(Row::Original, "בָּרָא");
        assert_eq!(first.x + first.w, 1_000.0);
        assert!(second.x + second.w < first.x);
        let said = word(Row::Roman, "beresheet");
        assert_eq!(said.x + said.w, 1_000.0);
        assert!(said.y > first.y);
        assert!(word(Row::Bible, "In").x < word(Row::Bible, "the").x);
        assert_eq!(first.links, word(Row::Bible, "beginning").links);
    }

    fn texts(dl: &DisplayList, row: Row, verse: u16) -> Vec<String> {
        dl.items
            .iter()
            .filter(|it| it.row == row && matches!(&it.kind, ItemKind::Word { verse: v, .. } if v.verse == verse))
            .map(|it| it.text.clone())
            .collect()
    }

    #[test]
    fn each_text_keeps_its_own_order() {
        let dl = lay("greek,roman,bible", None, 10_000.0);
        assert_eq!(texts(&dl, Row::Original, 16), ["Οὕτω", "γὰρ", "ἠγάπησεν", "ὁ", "Θεὸς", "τὸν", "κόσμον,"]);
        assert_eq!(texts(&dl, Row::Roman, 16), ["Óoto", "gar", "eegápeesen", "o", "Theós", "ton", "kózmon,"]);
        assert_eq!(texts(&dl, Row::Bible, 16), ["For", "God", "so", "loved", "the", "world,"]);
    }

    #[test]
    fn a_said_word_sits_under_its_greek_word_and_the_bible_under_both() {
        let dl = lay("greek,roman,bible", None, 10_000.0);
        let word = |row: Row, text: &str| dl.items.iter().find(|it| it.row == row && it.text == text).unwrap();
        let greek = word(Row::Original, "ἠγάπησεν");
        let said = word(Row::Roman, "eegápeesen");
        let loved = word(Row::Bible, "loved");
        assert_eq!(greek.x, said.x, "the said word does not start under its Greek word");
        assert!(said.y > greek.y && loved.y > said.y);
        let o = word(Row::Original, "ὁ");
        let theos = word(Row::Original, "Θεὸς");
        assert!(theos.x >= o.x + o.w + 5.0);
        let wide = word(Row::Original, "Οὕτω");
        let next = word(Row::Original, "γὰρ");
        assert_eq!(next.x, wide.x + 40.0 + 5.0, "a pair is as wide as the wider of its two words");
    }

    #[test]
    fn partners_share_a_number_and_a_word_without_one_carries_none() {
        let dl = lay("greek,bible", None, 10_000.0);
        let links = |row: Row, text: &str| {
            dl.items.iter().find(|it| it.row == row && it.text == text).map(|it| it.links.clone()).unwrap()
        };
        assert_eq!(links(Row::Original, "ἠγάπησεν"), [3]);
        assert_eq!(links(Row::Bible, "loved"), [3]);
        assert_eq!(links(Row::Bible, "the"), [7]);
        assert_eq!(links(Row::Bible, "world,"), [7]);
        assert_eq!(links(Row::Original, "ὁ"), [4]);
        assert!(!dl.items.iter().any(|it| it.row == Row::Bible && it.links == [4]));
        assert!(!dl.items.iter().any(|it| matches!(it.kind, ItemKind::Mark { .. })));
    }

    #[test]
    fn an_aligned_verse_links_each_group_whole_and_numbers_each_greek_word_alone() {
        let aligned = Pairing {
            of_bible: vec![vec![2], vec![4, 5], vec![1], vec![3], vec![6, 7], vec![6, 7]],
            of_original: vec![vec![1], vec![2], vec![3], vec![4, 5], vec![4, 5], vec![6, 7], vec![6, 7]],
            bible_parts: vec![Part::Whole, Part::Whole, Part::Whole, Part::Whole, Part::Helper, Part::Whole],
            original_parts: vec![Part::Whole; 7],
        };
        let dl = lay_aligned("greek,bible", Some(16), 10_000.0, (1.0, 1.0), Some(&aligned));
        let links = |row: Row, text: &str| {
            dl.items.iter().find(|it| it.row == row && it.text == text).map(|it| it.links.clone()).unwrap()
        };
        assert_eq!(links(Row::Original, "ὁ"), [4, 5]);
        assert_eq!(links(Row::Original, "Θεὸς"), [4, 5]);
        assert_eq!(links(Row::Bible, "God"), [4, 5]);
        assert_eq!(links(Row::Bible, "the"), [6, 7]);
        assert_eq!(links(Row::Original, "ἠγάπησεν"), [3]);
        let part = |row: Row, text: &str| dl.items.iter().find(|it| it.row == row && it.text == text).unwrap().part;
        assert_eq!(part(Row::Bible, "the"), Part::Helper);
        assert_eq!(part(Row::Bible, "world,"), Part::Whole);
        assert_eq!(part(Row::Original, "ὁ"), Part::Helper);
        assert_eq!(part(Row::Original, "Θεὸς"), Part::Whole);
        let marks: Vec<String> = dl
            .items
            .iter()
            .filter(|it| it.row == Row::Original && matches!(it.kind, ItemKind::Mark { .. }))
            .map(|it| it.text.clone())
            .collect();
        assert_eq!(marks, ["1", "2", "3", "4", "5", "6", "7"]);
        let unaligned = lay("greek,bible", None, 10_000.0);
        assert!(unaligned.items.iter().any(|it| it.row == Row::Original && it.links == [4]));
        assert!(unaligned.items.iter().all(|it| it.part == Part::Whole));
    }

    #[test]
    fn only_the_marked_verse_is_numbered_and_its_numbers_take_room() {
        let plain = lay("greek,bible", None, 10_000.0);
        let dl = lay("greek,bible", Some(16), 10_000.0);
        let marks: Vec<(Row, String)> = dl
            .items
            .iter()
            .filter(|it| matches!(it.kind, ItemKind::Mark { .. }))
            .map(|it| (it.row, it.text.clone()))
            .collect();
        let greek: Vec<&str> = marks.iter().filter(|(r, _)| *r == Row::Original).map(|(_, t)| t.as_str()).collect();
        let bible: Vec<&str> = marks.iter().filter(|(r, _)| *r == Row::Bible).map(|(_, t)| t.as_str()).collect();
        assert_eq!(greek, ["1", "2", "3", "4", "5", "6", "7"]);
        assert_eq!(bible, ["2", "5", "1", "3", "7", "7"]);
        let x = |d: &DisplayList, text: &str| d.items.iter().find(|it| it.text == text).unwrap().x;
        assert!(x(&dl, "γὰρ") > x(&plain, "γὰρ"), "a number takes no room");
        assert_eq!(dl.mark_scale, MARK_SCALE);
    }

    #[test]
    fn the_bible_is_shown_whatever_rows_are_on() {
        let dl = lay("greek", None, 10_000.0);
        assert_eq!(texts(&dl, Row::Bible, 16), texts(&lay("greek,bible", None, 10_000.0), Row::Bible, 16));
        assert!(!texts(&dl, Row::Bible, 16).is_empty());
        assert_eq!(texts(&dl, Row::Bible, 17), ["For", "God"]);
        let alone = lay("roman", None, 10_000.0);
        assert_eq!(texts(&alone, Row::Roman, 16)[0], "Óoto");
        assert!(texts(&alone, Row::Original, 16).is_empty());
    }

    #[test]
    fn a_narrow_column_wraps_every_row_inside_it_and_verses_never_share_a_line() {
        let dl = lay("greek,roman,bible", None, 150.0);
        for it in &dl.items {
            assert!(it.x >= 0.0 && it.x + it.w <= 150.0 + 0.01, "{:?} left the column", it.text);
        }
        let last16 = dl.items.iter().filter(|it| it.word().is_some_and(|(v, _)| v.verse == 16)).map(|it| it.y);
        let bottom16 = last16.fold(0.0f32, f32::max);
        let top17 = dl
            .items
            .iter()
            .filter(|it| it.word().is_some_and(|(v, _)| v.verse == 17))
            .map(|it| it.y)
            .fold(f32::MAX, f32::min);
        assert!(top17 > bottom16);
        assert!(dl.height >= top17 + 20.0);
        let numbers: Vec<f32> =
            dl.items.iter().filter(|it| matches!(it.kind, ItemKind::VerseNumber(_))).map(|it| it.x + it.w).collect();
        assert!(numbers.windows(2).all(|p| p[0] == p[1]), "verse numbers do not share a right edge");
    }
}
