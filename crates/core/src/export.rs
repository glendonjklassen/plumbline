use crate::corpus::{render_tokens, Corpus, Verse};
use crate::reference::VRef;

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

pub fn copy_text(corpus: &Corpus, vref: &VRef, kind: CopyKind, lang: crate::i18n::Lang) -> Option<String> {
    match kind {
        CopyKind::Verse | CopyKind::VerseRef | CopyKind::VerseMarkdown => {
            let v = corpus.verse(vref)?;
            let text = verse_text(v);
            Some(match kind {
                CopyKind::Verse => text,
                CopyKind::VerseRef => format!("{text} — {}", vref.display_in(lang)),
                CopyKind::VerseMarkdown => format!("> {text}\n>\n> — *{}*", vref.display_in(lang)),
                _ => unreachable!(),
            })
        }
        CopyKind::Chapter | CopyKind::ChapterMarkdown => {
            let verses = corpus.chapter_verses(&vref.book, vref.chapter);
            if verses.is_empty() {
                return None;
            }
            let chapter_ref = vref.chapter_display_in(lang);
            let mut out = String::new();
            for v in verses {
                let title = v.title();
                if !title.is_empty() {
                    out.push_str(&title);
                    out.push('\n');
                }
                match kind {
                    CopyKind::Chapter => {
                        out.push_str(&format!("{} {}\n", v.verse, v.body()));
                    }
                    CopyKind::ChapterMarkdown => {
                        out.push_str(&format!("**{}** {}\n", v.verse, v.body()));
                    }
                    _ => unreachable!(),
                }
            }
            Some(match kind {
                CopyKind::Chapter => format!("{}\n— {chapter_ref}", out.trim_end()),
                CopyKind::ChapterMarkdown => {
                    let quoted = out.trim_end().lines().map(|l| format!("> {l}")).collect::<Vec<_>>().join("\n");
                    format!("{quoted}\n>\n> — *{chapter_ref}*")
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
    if from.book != through.book || from.chapter != through.chapter || through.verse < from.verse {
        return None;
    }
    if through.verse == from.verse {
        return copy_text(corpus, from, kind, lang);
    }
    let mut bodies = Vec::new();
    for v in from.verse..=through.verse {
        let Some(verse) = corpus.verse(&VRef::new(from.book.clone(), from.chapter, v)) else {
            continue;
        };
        let text = verse_text(verse);
        if !text.is_empty() {
            bodies.push(text);
        }
    }
    if bodies.is_empty() {
        return None;
    }
    let text = bodies.join(" ");
    let shown = format!("{}\u{2013}{}", from.display_in(lang), through.verse);
    Some(match kind {
        CopyKind::Verse => text,
        CopyKind::VerseRef => format!("{text} — {shown}"),
        CopyKind::VerseMarkdown => format!("> {text}\n>\n> — *{shown}*"),
        CopyKind::Chapter | CopyKind::ChapterMarkdown => return None,
    })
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
