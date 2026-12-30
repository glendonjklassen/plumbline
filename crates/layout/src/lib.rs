use plumbline_core::corpus::{Verse, FLAG_PARA, FLAG_TITLE};
use plumbline_core::rows::Part;
use plumbline_core::VRef;

pub mod memo;
pub mod rows;

pub use memo::{MeasureMemo, Memoized};
pub use plumbline_core::rows::Row;
pub use rows::{layout_rows, RowVerse, RowsConfig};

pub trait Measure {
    fn text_width(&self, text: &str) -> f32;
}

#[derive(Debug, Clone, Copy)]
pub struct LayoutConfig {
    pub width: f32,
    pub line_height: f32,
    pub space_width: f32,
    pub verse_num_gap: f32,
    pub para_indent: f32,
    pub para_spacing: f32,
    pub verse_break: bool,
    pub verse_numbers: bool,
    pub chapter_label: bool,
    pub rtl: bool,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        LayoutConfig {
            width: 640.0,
            line_height: 28.0,
            space_width: 6.0,
            verse_num_gap: 4.0,
            para_indent: 16.0,
            para_spacing: 8.0,
            verse_break: false,
            verse_numbers: true,
            chapter_label: false,
            rtl: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemKind {
    VerseNumber(u16),
    Word { verse: VRef, token_index: u32 },
    Mark { verse: VRef },
}

#[derive(Debug, Clone)]
pub struct PlacedItem {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub text: String,
    pub kind: ItemKind,
    pub flags: u32,
    pub strongs: Vec<String>,
    pub row: Row,
    pub links: Vec<u16>,
    pub part: Part,
}

impl PlacedItem {
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }

    pub fn word(&self) -> Option<(&VRef, u32)> {
        match &self.kind {
            ItemKind::Word { verse, token_index } => Some((verse, *token_index)),
            ItemKind::VerseNumber(_) | ItemKind::Mark { .. } => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DisplayList {
    pub items: Vec<PlacedItem>,
    pub height: f32,
    pub width: f32,
    pub rtl: bool,
    pub mark_scale: f32,
    pub original_scale: f32,
    pub roman_scale: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub verse: VRef,
    pub token_index: u32,
    pub strongs: Vec<String>,
    pub row: Row,
    pub links: Vec<u16>,
}

impl DisplayList {
    pub fn hit_test(&self, px: f32, py: f32) -> Option<Hit> {
        self.items.iter().find_map(|it| {
            if it.contains(px, py) {
                it.word().map(|(v, ti)| Hit {
                    verse: v.clone(),
                    token_index: ti,
                    strongs: it.strongs.clone(),
                    row: it.row,
                    links: it.links.clone(),
                })
            } else {
                None
            }
        })
    }
}

struct Pen {
    x: f32,
    y: f32,
    line_started: bool,
}

impl Pen {
    fn newline(&mut self, cfg: &LayoutConfig) {
        self.x = 0.0;
        self.y += cfg.line_height;
        self.line_started = false;
    }
}

pub fn layout_chapter<M: Measure>(verses: &[Verse], m: &M, cfg: &LayoutConfig) -> DisplayList {
    let mut items: Vec<PlacedItem> = Vec::new();
    let mut pen = Pen { x: 0.0, y: 0.0, line_started: false };

    for (vi, verse) in verses.iter().enumerate() {
        let vref = verse.vref();

        if pen.line_started && verse.tokens.first().is_some_and(|t| t.has_flag(FLAG_PARA)) {
            pen.y += cfg.para_spacing;
            pen.newline(cfg);
            pen.x = cfg.para_indent;
        } else if cfg.verse_break && pen.line_started {
            pen.newline(cfg);
        } else if cfg.chapter_label && vi == 0 {
            pen.x = cfg.para_indent;
        }

        let num = if cfg.chapter_label && vi == 0 {
            format!("{}:{}", verse.chapter, verse.verse)
        } else {
            verse.verse.to_string()
        };
        let num_w = if cfg.verse_numbers { m.text_width(&num) } else { 0.0 };
        let mut first_measured = verse.tokens.first().map(|t| {
            let text = t.render();
            let w = m.text_width(&text);
            (text, w)
        });
        let first_w = first_measured.as_ref().map_or(0.0, |(_, w)| *w);
        let lead = if cfg.verse_numbers { num_w + cfg.verse_num_gap } else { 0.0 };
        if pen.line_started && pen.x + lead + first_w > cfg.width {
            pen.newline(cfg);
        }
        if cfg.verse_numbers {
            items.push(PlacedItem {
                x: pen.x,
                y: pen.y,
                w: num_w,
                h: cfg.line_height,
                text: num,
                kind: ItemKind::VerseNumber(verse.verse),
                flags: 0,
                strongs: Vec::new(),
                row: Row::Bible,
                links: Vec::new(),
                part: Part::Whole,
            });
            pen.x += lead;
            pen.line_started = true;
        }

        for (ti, token) in verse.tokens.iter().enumerate() {
            if ti > 0 && token.has_flag(FLAG_PARA) && pen.line_started {
                pen.y += cfg.para_spacing;
                pen.newline(cfg);
                pen.x = cfg.para_indent;
            }

            let (text, w) = match first_measured.take() {
                Some(fm) if ti == 0 => fm,
                _ => {
                    let text = token.render();
                    let w = m.text_width(&text);
                    (text, w)
                }
            };

            if text.is_empty() {
                continue;
            }

            if pen.line_started && pen.x + w > cfg.width {
                pen.newline(cfg);
            }

            items.push(PlacedItem {
                x: pen.x,
                y: pen.y,
                w,
                h: cfg.line_height,
                text,
                kind: ItemKind::Word { verse: vref.clone(), token_index: ti as u32 },
                flags: token.flags,
                strongs: token.strongs.clone(),
                row: Row::Bible,
                links: Vec::new(),
                part: Part::Whole,
            });
            pen.x += w + cfg.space_width;
            pen.line_started = true;
        }
    }

    if cfg.rtl {
        for it in &mut items {
            it.x = cfg.width - it.x - it.w;
        }
    }

    let height = if items.is_empty() { 0.0 } else { pen.y + cfg.line_height };
    DisplayList {
        items,
        height,
        width: cfg.width,
        rtl: cfg.rtl,
        mark_scale: 0.0,
        original_scale: 1.0,
        roman_scale: 1.0,
    }
}

pub fn is_title_flag(flags: u32) -> bool {
    flags & FLAG_TITLE != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use plumbline_core::corpus;

    struct Mono {
        char_w: f32,
    }
    impl Measure for Mono {
        fn text_width(&self, text: &str) -> f32 {
            text.chars().count() as f32 * self.char_w
        }
    }

    const SAMPLE: &str = concat!(
        r#"{"format":"x","tokenization":"kjv1769-tok2","verses":2}"#,
        "\n",
        r#"{"b":"Gen","c":1,"t":[["","In","",[],0],["","the","",[],0],["","beginning","",["H7225"],0],["","God","",["H430"],0]],"v":1}"#,
        "\n",
        r#"{"b":"Gen","c":2,"t":[["","Thus","",[],8],["","the","",[],0],["","heavens",".",["H8064"],0]],"v":1}"#,
    );

    const ARABIC: &str = concat!(
        r#"{"format":"x","tokenization":"svd1865-tok1","verses":1}"#,
        "\n",
        r#"{"b":"Gen","c":1,"t":[["","فِي","",[],8],["","ٱلْبَدْءِ","",[],0],["","خَلَقَ","",[],0],["","ٱللهُ","",[],0],["","ٱلسَّمَاوَاتِ","",[],0],["","وَٱلْأَرْضَ",".",[],0]],"v":1}"#,
    );

    const CHINESE: &str = concat!(
        r#"{"format":"x","tokenization":"cuv1919t-tok1","verses":1}"#,
        "\n",
        r#"{"b":"Gen","c":1,"t":[["","起","",[],0],["","初","",[],0],["","神","",[],0],["","創","",[],0],["","造","",[],0],["","天","",[],0],["","地","。",[],0]],"v":1}"#,
    );

    #[test]
    fn cjk_sets_snug_and_breaks_between_any_two_characters() {
        let c = corpus::from_str(CHINESE).unwrap();
        let verses = c.chapter_verses("Gen", 1);
        let m = Mono { char_w: 10.0 };

        let wide = LayoutConfig { width: 10_000.0, space_width: 0.0, verse_numbers: false, ..Default::default() };
        let dl = layout_chapter(verses, &m, &wide);
        assert_eq!(dl.items.len(), 7);
        for pair in dl.items.windows(2) {
            assert_eq!(pair[1].x, pair[0].x + pair[0].w, "a gap opened before {:?}", pair[1].text);
        }

        let narrow = LayoutConfig { width: 45.0, space_width: 0.0, verse_numbers: false, ..Default::default() };
        let dl = layout_chapter(verses, &m, &narrow);
        let first_y = dl.items[0].y;
        let first_line: Vec<&PlacedItem> = dl.items.iter().filter(|it| it.y == first_y).collect();
        assert_eq!(first_line.len(), 4, "expected four characters on the first line");
        let second = &dl.items[4];
        assert_eq!(second.x, 0.0, "the wrapped character must open its line at the margin");
        assert!(second.y > first_y);
    }

    #[test]
    fn rtl_mirrors_the_line_without_relaying_it_out() {
        let c = corpus::from_str(ARABIC).unwrap();
        let verses = c.chapter_verses("Gen", 1);
        let m = Mono { char_w: 10.0 };
        let ltr = LayoutConfig { width: 220.0, verse_numbers: true, ..Default::default() };
        let rtl = LayoutConfig { rtl: true, ..ltr };

        let a = layout_chapter(verses, &m, &ltr);
        let b = layout_chapter(verses, &m, &rtl);

        assert!(a.items.len() > 6, "the sample must wrap for this test to mean anything");
        assert_eq!(a.height, b.height);
        let ys: Vec<f32> = a.items.iter().map(|i| i.y).collect();
        let ys_rtl: Vec<f32> = b.items.iter().map(|i| i.y).collect();
        assert_eq!(ys, ys_rtl, "a word changed line when the direction flipped");

        for (l, r) in a.items.iter().zip(&b.items) {
            assert_eq!(r.text, l.text, "the mirror reordered the item list");
            assert_eq!(r.x, ltr.width - l.x - l.w);
            assert!(r.x >= -0.01 && r.x + r.w <= ltr.width + 0.01, "{:?} left the column", r.text);
        }

        let first = b.items.iter().find(|i| i.text == "فِي").unwrap();
        let last = b.items.iter().find(|i| i.text.starts_with("وَٱلْأَرْضَ")).unwrap();
        assert!(first.x > last.x, "the verse reads left to right");
        let num = b.items.iter().find(|i| matches!(i.kind, ItemKind::VerseNumber(1))).unwrap();
        assert_eq!(num.x + num.w, ltr.width, "the verse number does not sit at the right edge");
        assert!(num.x > first.x, "the verse number is not outboard of the first word");
        let rightmost_word =
            b.items.iter().filter(|i| i.y == first.y && i.word().is_some()).fold(f32::MIN, |acc, i| acc.max(i.x));
        assert_eq!(first.x, rightmost_word, "the verse's first word is not the rightmost word on its line");

        let hit = b.hit_test(first.x + 1.0, first.y + 1.0).expect("no word under the first word's box");
        assert_eq!(hit.token_index, 0);
    }

    #[test]
    fn lays_out_and_hit_tests() {
        let c = corpus::from_str(SAMPLE).unwrap();
        let verses = c.chapter_verses("Gen", 1);
        let m = Mono { char_w: 10.0 };
        let cfg = LayoutConfig {
            width: 10_000.0,
            line_height: 20.0,
            space_width: 5.0,
            verse_num_gap: 4.0,
            para_indent: 16.0,
            para_spacing: 8.0,
            verse_break: false,
            verse_numbers: true,
            chapter_label: false,
            rtl: false,
        };
        let dl = layout_chapter(verses, &m, &cfg);

        assert_eq!(dl.items.len(), 5);

        let god = dl.items.iter().find(|it| it.word() == Some((&VRef::new("Gen", 1, 1), 3))).unwrap();
        assert_eq!(god.text, "God");
        let hit = dl.hit_test(god.x + 1.0, god.y + 1.0).unwrap();
        assert_eq!(hit.token_index, 3);
        assert_eq!(hit.strongs, vec!["H430".to_string()]);

        let num = &dl.items[0];
        assert!(matches!(num.kind, ItemKind::VerseNumber(1)));
        assert!(dl.hit_test(num.x + 1.0, num.y + 1.0).is_none());
    }

    #[test]
    fn wraps_to_multiple_lines() {
        let c = corpus::from_str(SAMPLE).unwrap();
        let verses = c.chapter_verses("Gen", 1);
        let m = Mono { char_w: 10.0 };
        let cfg = LayoutConfig { width: 60.0, ..Default::default() };
        let dl = layout_chapter(verses, &m, &cfg);
        let distinct_ys: std::collections::BTreeSet<i32> = dl.items.iter().map(|it| it.y as i32).collect();
        assert!(distinct_ys.len() > 1, "expected multiple lines, got {distinct_ys:?}");
        assert!(dl.height >= cfg.line_height);
    }

    #[test]
    fn paragraph_flag_breaks_line() {
        let c = corpus::from_str(SAMPLE).unwrap();
        let mut verses = c.chapter_verses("Gen", 1).to_vec();
        verses.extend_from_slice(c.chapter_verses("Gen", 2));
        let m = Mono { char_w: 8.0 };
        let cfg = LayoutConfig { width: 10_000.0, ..Default::default() };
        let dl = layout_chapter(&verses, &m, &cfg);
        let num = dl
            .items
            .iter()
            .find(|it| matches!(it.kind, ItemKind::VerseNumber(1)) && it.y > 0.0)
            .expect("Gen 2:1's number on the paragraph line");
        let thus = dl.items.iter().find(|it| it.text == "Thus").unwrap();
        assert_eq!(num.x, cfg.para_indent);
        assert_eq!(num.y, thus.y);
        assert_eq!(thus.x, cfg.para_indent + num.w + cfg.verse_num_gap);
    }
}

#[cfg(test)]
mod para_tests {
    use super::*;
    use plumbline_core::corpus;

    struct Mono;
    impl Measure for Mono {
        fn text_width(&self, text: &str) -> f32 {
            text.chars().count() as f32 * 10.0
        }
    }

    #[test]
    fn paragraph_break_carries_the_verse_number() {
        let sample = concat!(
            r#"{"format":"x","tokenization":"kjv1769-tok2","verses":2}"#,
            "\n",
            r#"{"b":"Gen","c":1,"t":[["","In","",[],0],["","the","",[],0]],"v":1}"#,
            "\n",
            r#"{"b":"Gen","c":1,"t":[["","Thus","",[],8],["","ended","",[],0]],"v":2}"#,
        );
        let c = corpus::from_str(sample).unwrap();
        let cfg = LayoutConfig {
            width: 10_000.0,
            line_height: 20.0,
            space_width: 5.0,
            verse_num_gap: 4.0,
            para_indent: 16.0,
            para_spacing: 8.0,
            verse_break: false,
            verse_numbers: true,
            chapter_label: false,
            rtl: false,
        };
        let dl = layout_chapter(c.chapter_verses("Gen", 1), &Mono, &cfg);

        let num2 =
            dl.items.iter().find(|it| matches!(it.kind, ItemKind::VerseNumber(2))).expect("verse 2 number placed");
        let thus = dl.items.iter().find(|it| it.text == "Thus").unwrap();
        let v1_word = dl.items.iter().find(|it| it.text == "In").unwrap();

        assert_eq!(num2.y, thus.y, "number must ride the paragraph break");
        assert!(num2.y > v1_word.y);
        assert_eq!(num2.x, cfg.para_indent);
    }

    #[test]
    fn verse_number_wraps_with_its_first_word() {
        let sample = concat!(
            r#"{"format":"x","tokenization":"kjv1769-tok2","verses":2}"#,
            "\n",
            r#"{"b":"Gen","c":1,"t":[["","abcdefgh","",[],0]],"v":1}"#,
            "\n",
            r#"{"b":"Gen","c":1,"t":[["","wide","",[],0]],"v":2}"#,
        );
        let c = corpus::from_str(sample).unwrap();
        let cfg = LayoutConfig {
            width: 110.0,
            line_height: 20.0,
            space_width: 5.0,
            verse_num_gap: 4.0,
            para_indent: 16.0,
            para_spacing: 8.0,
            verse_break: false,
            verse_numbers: true,
            chapter_label: false,
            rtl: false,
        };
        let dl = layout_chapter(c.chapter_verses("Gen", 1), &Mono, &cfg);
        let num2 = dl.items.iter().find(|it| matches!(it.kind, ItemKind::VerseNumber(2))).unwrap();
        let wide = dl.items.iter().find(|it| it.text == "wide").unwrap();
        assert_eq!(num2.y, wide.y, "the number wraps as a unit with its word");
    }

    #[test]
    fn a_chapter_label_names_the_chapter_on_its_first_verse_only() {
        let sample = concat!(
            r#"{"format":"x","tokenization":"kjv1769-tok2","verses":2}"#,
            "\n",
            r#"{"b":"Ps","c":41,"t":[["","alpha","",[],0]],"v":1}"#,
            "\n",
            r#"{"b":"Ps","c":41,"t":[["","beta","",[],0]],"v":2}"#,
        );
        let c = corpus::from_str(sample).unwrap();
        let plain = LayoutConfig { width: 10_000.0, ..Default::default() };
        let labelled = LayoutConfig { chapter_label: true, ..plain };
        let numbers = |cfg: &LayoutConfig| -> Vec<String> {
            layout_chapter(c.chapter_verses("Ps", 41), &Mono, cfg)
                .items
                .iter()
                .filter(|it| matches!(it.kind, ItemKind::VerseNumber(_)))
                .map(|it| it.text.clone())
                .collect()
        };
        assert_eq!(numbers(&plain), ["1", "2"]);
        assert_eq!(numbers(&labelled), ["41:1", "2"]);

        let with = layout_chapter(c.chapter_verses("Ps", 41), &Mono, &labelled);
        let label = &with.items[0];
        let alpha = with.items.iter().find(|it| it.text == "alpha").unwrap();
        assert_eq!(label.kind, ItemKind::VerseNumber(1));
        assert_eq!(label.x, labelled.para_indent, "a labelled chapter opens indented, as a paragraph does");
        assert_eq!(
            alpha.x,
            labelled.para_indent + label.w + labelled.verse_num_gap,
            "the word starts after the whole label"
        );
        let unlabelled = layout_chapter(c.chapter_verses("Ps", 41), &Mono, &plain);
        assert_eq!(unlabelled.items[0].x, 0.0, "a chapter on its own page opens at the margin");

        let off = LayoutConfig { verse_numbers: false, ..labelled };
        assert!(numbers(&off).is_empty());
    }

    #[test]
    fn verse_numbers_off_emits_none_and_reclaims_their_width() {
        let sample = concat!(
            r#"{"format":"x","tokenization":"kjv1769-tok2","verses":2}"#,
            "\n",
            r#"{"b":"Gen","c":1,"t":[["","alpha","",[],0]],"v":1}"#,
            "\n",
            r#"{"b":"Gen","c":1,"t":[["","beta","",[],0]],"v":2}"#,
        );
        let c = corpus::from_str(sample).unwrap();
        let base = LayoutConfig {
            width: 10_000.0,
            line_height: 20.0,
            space_width: 5.0,
            verse_num_gap: 4.0,
            para_indent: 16.0,
            para_spacing: 8.0,
            verse_break: false,
            verse_numbers: true,
            chapter_label: false,
            rtl: false,
        };
        let off = LayoutConfig { verse_numbers: false, ..base };

        let with = layout_chapter(c.chapter_verses("Gen", 1), &Mono, &base);
        let without = layout_chapter(c.chapter_verses("Gen", 1), &Mono, &off);

        assert!(with.items.iter().any(|it| matches!(it.kind, ItemKind::VerseNumber(_))));
        assert!(
            !without.items.iter().any(|it| matches!(it.kind, ItemKind::VerseNumber(_))),
            "numbers off must emit no number boxes"
        );

        let alpha = without.items.iter().find(|it| it.text == "alpha").unwrap();
        assert_eq!(alpha.x, 0.0);
        let beta_with = with.items.iter().find(|it| it.text == "beta").unwrap();
        let beta_without = without.items.iter().find(|it| it.text == "beta").unwrap();
        assert_eq!(beta_with.x - beta_without.x, 2.0 * (10.0 + base.verse_num_gap));
        assert_eq!(beta_without.x, 5.0 * 10.0 + base.space_width);
    }
}
