use crate::corpus::{render_tokens, Corpus, Verse};
use crate::greek::romanise_token;
use crate::reference::VRef;
use crate::rows::RowSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyKind {
    Verse,
    VerseRef,
    VerseMarkdown,
    Chapter,
    ChapterMarkdown,
}

impl CopyKind {
    pub fn token(self) -> &'static str {
        match self {
            CopyKind::Verse => "verse",
            CopyKind::VerseRef => "verseRef",
            CopyKind::VerseMarkdown => "verseMarkdown",
            CopyKind::Chapter => "chapter",
            CopyKind::ChapterMarkdown => "chapterMarkdown",
        }
    }
}

pub fn parse_kind(t: &str) -> Option<CopyKind> {
    Some(match t {
        "verse" => CopyKind::Verse,
        "verseRef" => CopyKind::VerseRef,
        "verseMarkdown" => CopyKind::VerseMarkdown,
        "chapter" => CopyKind::Chapter,
        "chapterMarkdown" => CopyKind::ChapterMarkdown,
        _ => return None,
    })
}

fn verse_text(v: &Verse) -> String {
    let title = v.title();
    let body = v.body();
    match (title.is_empty(), body.is_empty()) {
        (false, false) => format!("{title} {body}"),
        (false, true) => title,
        _ => body,
    }
}

#[derive(Clone, Copy)]
pub struct Alongside<'a> {
    pub original: &'a Corpus,
    pub rows: RowSet,
}

fn original_lines(along: Option<&Alongside>, vref: &VRef) -> Vec<String> {
    let Some(a) = along else {
        return Vec::new();
    };
    let Some(v) = a.original.verse(vref) else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    if a.rows.original {
        lines.push(verse_text(v));
    }
    if a.rows.roman {
        lines.push(v.tokens.iter().map(romanise_token).collect::<Vec<_>>().join(" "));
    }
    lines.retain(|l| !l.is_empty());
    lines
}

fn quoted(lines: &[String], shown: &str) -> String {
    let body = lines.iter().map(|l| format!("> {l}")).collect::<Vec<_>>().join("\n>\n");
    format!("{body}\n>\n> — *{shown}*")
}

fn shaped(lines: &[String], shown: &str, kind: CopyKind) -> Option<String> {
    Some(match kind {
        CopyKind::Verse => lines.join("\n"),
        CopyKind::VerseRef => format!("{} — {shown}", lines.join("\n")),
        CopyKind::VerseMarkdown => quoted(lines, shown),
        CopyKind::Chapter | CopyKind::ChapterMarkdown => return None,
    })
}

pub fn copy_text(corpus: &Corpus, vref: &VRef, kind: CopyKind, lang: crate::i18n::Lang) -> Option<String> {
    copy_text_alongside(corpus, None, vref, kind, lang)
}

pub fn copy_text_alongside(
    corpus: &Corpus,
    along: Option<&Alongside>,
    vref: &VRef,
    kind: CopyKind,
    lang: crate::i18n::Lang,
) -> Option<String> {
    match kind {
        CopyKind::Verse | CopyKind::VerseRef | CopyKind::VerseMarkdown => {
            let v = corpus.verse(vref)?;
            let mut lines = original_lines(along, vref);
            lines.push(verse_text(v));
            shaped(&lines, &vref.display_in(lang), kind)
        }
        CopyKind::Chapter | CopyKind::ChapterMarkdown => {
            let verses = corpus.chapter_verses(&vref.book, vref.chapter);
            if verses.is_empty() {
                return None;
            }
            let chapter_ref = vref.chapter_display_in(lang);
            let numbered = |n: u16, text: &str| match kind {
                CopyKind::ChapterMarkdown => format!("**{n}** {text}\n"),
                _ => format!("{n} {text}\n"),
            };
            let mut out = String::new();
            for v in verses {
                let beside = original_lines(along, &v.vref());
                if !beside.is_empty() && !out.is_empty() {
                    out.push('\n');
                }
                let title = v.title();
                if !title.is_empty() {
                    out.push_str(&title);
                    out.push('\n');
                }
                for line in &beside {
                    out.push_str(&numbered(v.verse, line));
                }
                out.push_str(&numbered(v.verse, &v.body()));
            }
            Some(match kind {
                CopyKind::Chapter => format!("{}\n— {chapter_ref}", out.trim_end()),
                CopyKind::ChapterMarkdown => {
                    let quoted =
                        out.trim_end().lines().map(|l| format!("> {l}").trim_end().to_string()).collect::<Vec<_>>();
                    format!("{}\n>\n> — *{chapter_ref}*", quoted.join("\n"))
                }
                _ => unreachable!(),
            })
        }
    }
}

pub fn copy_range_text(
    corpus: &Corpus,
    from: &VRef,
    through: &VRef,
    kind: CopyKind,
    lang: crate::i18n::Lang,
) -> Option<String> {
    copy_range_text_alongside(corpus, None, from, through, kind, lang)
}

pub fn copy_range_text_alongside(
    corpus: &Corpus,
    along: Option<&Alongside>,
    from: &VRef,
    through: &VRef,
    kind: CopyKind,
    lang: crate::i18n::Lang,
) -> Option<String> {
    if from.book != through.book || from.chapter != through.chapter || through.verse < from.verse {
        return None;
    }
    if through.verse == from.verse {
        return copy_text_alongside(corpus, along, from, kind, lang);
    }
    let mut bodies = Vec::new();
    let mut beside: Vec<Vec<String>> = Vec::new();
    for v in from.verse..=through.verse {
        let vref = VRef::new(from.book.clone(), from.chapter, v);
        let Some(verse) = corpus.verse(&vref) else {
            continue;
        };
        let text = verse_text(verse);
        if !text.is_empty() {
            bodies.push(text);
        }
        for (row, line) in original_lines(along, &vref).into_iter().enumerate() {
            if beside.len() <= row {
                beside.push(Vec::new());
            }
            beside[row].push(line);
        }
    }
    if bodies.is_empty() {
        return None;
    }
    let mut lines: Vec<String> = beside.iter().map(|row| row.join(" ")).collect();
    lines.push(bodies.join(" "));
    let shown = format!("{}\u{2013}{}", from.display_in(lang), through.verse);
    shaped(&lines, &shown, kind)
}

pub fn plain_join<'a, I: IntoIterator<Item = &'a Verse>>(verses: I) -> String {
    verses.into_iter().map(|v| render_tokens(v.tokens.iter())).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::from_str;

    const SAMPLE: &str = concat!(
        r#"{"format":"overlay-kjv-canonical","tokenization":"kjv1769-tok2","verses":3}"#,
        "\n",
        r#"{"b":"John","c":3,"t":[["","For","",[],0],["","God","",["H430"],0],["","so","",[],0],["","loved","",[],0]],"v":16}"#,
        "\n",
        r#"{"b":"John","c":3,"t":[["","For","",[],0],["","God","",[],0],["","sent","",[],0]],"v":17}"#,
        "\n",
        r#"{"b":"John","c":3,"t":[["","He","",[],0],["","that","",[],0],["","believeth","",[],0]],"v":18}"#,
    );

    #[test]
    fn verse_shapes() {
        let c = from_str(SAMPLE).unwrap();
        let v = VRef::new("John", 3, 16);
        let en = crate::i18n::Lang::En;
        assert_eq!(copy_text(&c, &v, CopyKind::Verse, en).unwrap(), "For God so loved");
        assert_eq!(copy_text(&c, &v, CopyKind::VerseRef, en).unwrap(), "For God so loved — John 3:16");
        assert_eq!(copy_text(&c, &v, CopyKind::VerseMarkdown, en).unwrap(), "> For God so loved\n>\n> — *John 3:16*");
    }

    #[test]
    fn range_shapes() {
        let c = from_str(SAMPLE).unwrap();
        let en = crate::i18n::Lang::En;
        let a = VRef::new("John", 3, 16);
        let b = VRef::new("John", 3, 18);
        assert_eq!(
            copy_range_text(&c, &a, &b, CopyKind::Verse, en).unwrap(),
            "For God so loved For God sent He that believeth"
        );
        assert_eq!(
            copy_range_text(&c, &a, &b, CopyKind::VerseRef, en).unwrap(),
            "For God so loved For God sent He that believeth — John 3:16\u{2013}18"
        );
        assert_eq!(
            copy_range_text(&c, &a, &b, CopyKind::VerseMarkdown, en).unwrap(),
            "> For God so loved For God sent He that believeth\n>\n> — *John 3:16\u{2013}18*"
        );
        assert_eq!(copy_range_text(&c, &a, &a, CopyKind::VerseRef, en).unwrap(), "For God so loved — John 3:16");
        assert!(copy_range_text(&c, &b, &a, CopyKind::Verse, en).is_none());
        assert!(copy_range_text(&c, &a, &VRef::new("John", 4, 1), CopyKind::Verse, en).is_none());
        assert_eq!(
            copy_range_text(&c, &a, &VRef::new("John", 3, 19), CopyKind::Verse, en).unwrap(),
            "For God so loved For God sent He that believeth"
        );
        assert!(
            copy_range_text(&c, &VRef::new("John", 3, 19), &VRef::new("John", 3, 20), CopyKind::Verse, en).is_none()
        );
        assert!(copy_range_text(&c, &a, &b, CopyKind::Chapter, en).is_none());
    }

    #[test]
    fn chapter_shapes() {
        let c = from_str(SAMPLE).unwrap();
        let v = VRef::new("John", 3, 16);
        let en = crate::i18n::Lang::En;
        let plain = copy_text(&c, &v, CopyKind::Chapter, en).unwrap();
        assert!(plain.starts_with("16 For God so loved\n17 For God sent\n18 He that believeth"));
        assert!(plain.ends_with("— John 3"));
        let md = copy_text(&c, &v, CopyKind::ChapterMarkdown, en).unwrap();
        assert!(md.starts_with("> **16** For God so loved"));
        assert!(md.ends_with("> — *John 3*"));
    }

    #[test]
    fn a_copied_chapter_is_named_in_the_readers_language() {
        let c = from_str(SAMPLE).unwrap();
        let v = VRef::new("John", 3, 16);
        let de = crate::i18n::Lang::De;
        let plain = copy_text(&c, &v, CopyKind::Chapter, de).unwrap();
        assert!(plain.ends_with(&format!("— {}", v.chapter_display_in(de))), "{plain}");
        assert!(!plain.contains("John 3"), "the English book name survived: {plain}");
        let one = copy_text(&c, &v, CopyKind::VerseRef, de).unwrap();
        assert!(one.contains("Johannes"), "{one}");
    }

    const GREEK: &str = concat!(
        r#"{"format":"overlay-kjv-canonical","tokenization":"kjv1769-tok2","verses":2}"#,
        "\n",
        r#"{"b":"John","c":3,"t":[["","Οὕτω","",[],0],["","γὰρ","",[],0],["","ἠγάπησεν","·",[],0]],"v":16}"#,
        "\n",
        r#"{"b":"John","c":3,"t":[["","οὐ","",[],0],["","γὰρ","",[],0]],"v":17}"#,
    );

    #[test]
    fn the_rows_shown_are_copied_above_the_bible() {
        let c = from_str(SAMPLE).unwrap();
        let g = from_str(GREEK).unwrap();
        let en = crate::i18n::Lang::En;
        let v = VRef::new("John", 3, 16);
        let both = Alongside { original: &g, rows: RowSet::parse("greek,roman") };
        assert_eq!(
            copy_text_alongside(&c, Some(&both), &v, CopyKind::VerseRef, en).unwrap(),
            "Οὕτω γὰρ ἠγάπησεν·\nÓoto gar eegápeesen;\nFor God so loved — John 3:16"
        );
        let greek = Alongside { original: &g, rows: RowSet::parse("greek") };
        assert_eq!(
            copy_text_alongside(&c, Some(&greek), &v, CopyKind::VerseMarkdown, en).unwrap(),
            "> Οὕτω γὰρ ἠγάπησεν·\n>\n> For God so loved\n>\n> — *John 3:16*"
        );
        let plain = Alongside { original: &g, rows: RowSet::PLAIN };
        assert_eq!(copy_text_alongside(&c, Some(&plain), &v, CopyKind::Verse, en).unwrap(), "For God so loved");
        assert_eq!(
            copy_range_text_alongside(&c, Some(&greek), &v, &VRef::new("John", 3, 18), CopyKind::VerseRef, en).unwrap(),
            "Οὕτω γὰρ ἠγάπησεν· οὐ γὰρ\nFor God so loved For God sent He that believeth — John 3:16\u{2013}18"
        );
        assert_eq!(
            copy_text_alongside(&c, Some(&greek), &v, CopyKind::Chapter, en).unwrap(),
            "16 Οὕτω γὰρ ἠγάπησεν·\n16 For God so loved\n\n17 οὐ γὰρ\n17 For God sent\n18 He that believeth\n— John 3"
        );
        assert_eq!(
            copy_text_alongside(&c, Some(&greek), &v, CopyKind::ChapterMarkdown, en).unwrap(),
            "> **16** Οὕτω γὰρ ἠγάπησεν·\n> **16** For God so loved\n>\n> **17** οὐ γὰρ\n> **17** For God sent\n> **18** He that believeth\n>\n> — *John 3*"
        );
    }

    #[test]
    fn unknown_verse_is_none() {
        let c = from_str(SAMPLE).unwrap();
        assert!(copy_text(&c, &VRef::new("John", 99, 1), CopyKind::Verse, crate::i18n::Lang::En).is_none());
        assert!(copy_text(&c, &VRef::new("John", 99, 1), CopyKind::Chapter, crate::i18n::Lang::En).is_none());
    }

    #[test]
    fn kind_tokens_roundtrip() {
        for k in
            [CopyKind::Verse, CopyKind::VerseRef, CopyKind::VerseMarkdown, CopyKind::Chapter, CopyKind::ChapterMarkdown]
        {
            assert_eq!(parse_kind(k.token()), Some(k));
        }
        assert_eq!(parse_kind("nope"), None);
    }
}
