use std::collections::HashMap;
use std::path::Path;

use serde::Deserialize;

use crate::corpus::Verse;
use crate::reference::VRef;

pub const FLAG_RERENDERED: u32 = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AkjvSpan {
    pub start: u16,
    pub end: u16,
    pub text: String,
}

#[derive(Debug, Clone, Default)]
pub struct Akjv {
    ix: HashMap<VRef, Vec<AkjvSpan>>,
    source: String,
}

#[derive(Deserialize)]
struct HeaderWire {
    tokenization: String,
    #[serde(default)]
    source: String,
}

#[derive(Deserialize)]
struct VerseWire {
    b: String,
    c: u16,
    v: u16,
    d: Vec<(u16, u16, String)>,
}

impl Akjv {
    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn verse_count(&self) -> usize {
        self.ix.len()
    }

    pub fn spans(&self, vref: &VRef) -> &[AkjvSpan] {
        self.ix.get(vref).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn span_at(&self, vref: &VRef, tok: u16) -> Option<&AkjvSpan> {
        self.spans(vref).iter().find(|s| s.start <= tok && tok <= s.end)
    }

    pub fn overlay_verse(&self, verse: &Verse) -> Option<Verse> {
        let spans = self.spans(&verse.vref());
        if spans.is_empty() {
            return None;
        }
        let mut out = verse.clone();
        for s in spans {
            let (a, b) = (s.start as usize, s.end as usize);
            if a >= out.tokens.len() || b >= out.tokens.len() {
                continue;
            }
            let post = out.tokens[b].post.clone();
            let t = &mut out.tokens[a];
            t.word = s.text.clone();
            t.post = post;
            t.flags |= FLAG_RERENDERED;
            for t in &mut out.tokens[a + 1..=b] {
                t.pre.clear();
                t.word.clear();
                t.post.clear();
                t.flags = 0;
            }
        }
        Some(out)
    }

    pub fn parse(tok_version: &str, text: &str) -> Option<Akjv> {
        let mut lines = text.lines().filter(|l| !l.trim().is_empty());
        let header: HeaderWire = serde_json::from_str(lines.next()?).ok()?;
        if header.tokenization != tok_version {
            return None;
        }
        let mut ix: HashMap<VRef, Vec<AkjvSpan>> = HashMap::new();
        for line in lines {
            let Ok(w) = serde_json::from_str::<VerseWire>(line) else { continue };
            let mut spans: Vec<AkjvSpan> =
                w.d.into_iter()
                    .filter(|(s, e, _)| s <= e)
                    .map(|(start, end, text)| AkjvSpan { start, end, text })
                    .collect();
            if spans.is_empty() {
                continue;
            }
            spans.sort_by_key(|s| s.start);
            ix.insert(VRef::new(&w.b, w.c, w.v), spans);
        }
        Some(Akjv { ix, source: header.source })
    }
}

pub fn load_akjv(tok_version: &str, path: impl AsRef<Path>) -> Option<Akjv> {
    let path = path.as_ref();
    if let Ok(bytes) = std::fs::read(akjvb_path(path)) {
        if let Some(a) = parse_akjv_bin(tok_version, &bytes) {
            return Some(a);
        }
    }
    Akjv::parse(tok_version, &std::fs::read_to_string(path).ok()?)
}

pub fn akjvb_path(path: &Path) -> std::path::PathBuf {
    path.with_extension("akjvb")
}

const AKJVB_MAGIC: &[u8; 8] = b"PLAKJV01";
const AKJVB_HEADER: usize = 24;

fn push_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

pub fn encode_akjv_bin(tok_version: &str, text: &str) -> Option<Vec<u8>> {
    let a = Akjv::parse(tok_version, text)?;

    let mut refs: Vec<&VRef> = a.ix.keys().collect();
    refs.sort_by(|x, y| (&x.book, x.chapter, x.verse).cmp(&(&y.book, y.chapter, y.verse)));

    let mut texts: Vec<&str> = Vec::new();
    let mut tx: HashMap<&str, u16> = HashMap::new();
    macro_rules! intern {
        ($s:expr) => {{
            let s: &str = $s;
            match tx.get(s) {
                Some(&i) => i,
                None => {
                    let i = u16::try_from(texts.len()).ok()?;
                    texts.push(s);
                    tx.insert(s, i);
                    i
                }
            }
        }};
    }

    let mut verses: Vec<[u16; 4]> = Vec::with_capacity(refs.len());
    let mut spans: Vec<[u16; 4]> = Vec::new();
    for r in &refs {
        let ss = &a.ix[*r];
        let book = intern!(r.book.as_str());
        verses.push([book, r.chapter, r.verse, u16::try_from(ss.len()).ok()?]);
        for s in ss {
            let t = intern!(s.text.as_str());
            spans.push([s.start, s.end, t, 0]);
        }
    }

    let mut out = Vec::new();
    out.extend_from_slice(AKJVB_MAGIC);
    out.extend_from_slice(&(verses.len() as u32).to_le_bytes());
    out.extend_from_slice(&(spans.len() as u32).to_le_bytes());
    out.extend_from_slice(&(texts.len() as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    push_str(&mut out, tok_version);
    push_str(&mut out, &a.source);
    for t in &texts {
        push_str(&mut out, t);
    }
    for v in &verses {
        for x in v {
            out.extend_from_slice(&x.to_le_bytes());
        }
    }
    for s in &spans {
        for x in s {
            out.extend_from_slice(&x.to_le_bytes());
        }
    }
    Some(out)
}

pub fn parse_akjv_bin(tok_version: &str, bytes: &[u8]) -> Option<Akjv> {
    if bytes.len() < AKJVB_HEADER || &bytes[..8] != AKJVB_MAGIC {
        return None;
    }
    let u32_at =
        |o: usize| -> Option<usize> { Some(u32::from_le_bytes(bytes.get(o..o + 4)?.try_into().ok()?) as usize) };
    let verse_count = u32_at(8)?;
    let span_count = u32_at(12)?;
    let text_count = u32_at(16)?;

    let mut at = AKJVB_HEADER;
    let take_str = |at: &mut usize| -> Option<String> {
        let len = u32::from_le_bytes(bytes.get(*at..*at + 4)?.try_into().ok()?) as usize;
        *at += 4;
        let s = std::str::from_utf8(bytes.get(*at..*at + len)?).ok()?.to_string();
        *at += len;
        while *at % 4 != 0 {
            *at += 1;
        }
        Some(s)
    };

    if take_str(&mut at)? != tok_version {
        return None;
    }
    let source = take_str(&mut at)?;
    let mut texts: Vec<String> = Vec::with_capacity(text_count);
    for _ in 0..text_count {
        texts.push(take_str(&mut at)?);
    }

    let verses_at = at;
    let spans_at = verses_at.checked_add(verse_count.checked_mul(8)?)?;
    if bytes.len() < spans_at.checked_add(span_count.checked_mul(8)?)? {
        return None;
    }
    let u16_at = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]);

    let mut ix: HashMap<VRef, Vec<AkjvSpan>> = HashMap::with_capacity(verse_count);
    let mut s_at = spans_at;
    for i in 0..verse_count {
        let v = verses_at + i * 8;
        let book = texts.get(u16_at(v) as usize)?;
        let vref = VRef::new(book.as_str(), u16_at(v + 2), u16_at(v + 4));
        let n = u16_at(v + 6) as usize;
        let mut ss = Vec::with_capacity(n);
        for _ in 0..n {
            ss.push(AkjvSpan {
                start: u16_at(s_at),
                end: u16_at(s_at + 2),
                text: texts.get(u16_at(s_at + 4) as usize)?.clone(),
            });
            s_at += 8;
        }
        ix.insert(vref, ss);
    }
    Some(Akjv { ix, source })
}

#[cfg(test)]
mod tests {
    use super::*;

    const OVERLAY: &str = concat!(
        r#"{"format":"overlay-akjv-v1","tokenization":"kjv1769-tok2","source":"AKJV 1999 (public domain)"}"#,
        "\n",
        r#"{"b":"John","c":3,"v":3,"d":[[3,3,"to"],[5,6,"Truly, truly"],[9,10,"to you"]]}"#,
        "\n",
        r#"{"b":"Gen","c":1,"v":2,"d":[[7,7,"on"]]}"#,
        "\n",
        r#"{"b":"Ps","c":23,"v":1,"d":[[2,2,""]]}"#,
    );

    fn overlay() -> Akjv {
        Akjv::parse("kjv1769-tok2", OVERLAY).unwrap()
    }

    #[test]
    fn parses_spans_and_finds_them_by_token() {
        let a = overlay();
        assert_eq!(a.verse_count(), 3);
        assert_eq!(a.source(), "AKJV 1999 (public domain)");
        let john = VRef::new("John", 3, 3);
        assert_eq!(a.spans(&john).len(), 3);
        assert_eq!(a.span_at(&john, 3).map(|s| s.text.as_str()), Some("to"));
        assert_eq!(a.span_at(&john, 5).map(|s| s.text.as_str()), Some("Truly, truly"));
        assert_eq!(a.span_at(&john, 6).map(|s| s.text.as_str()), Some("Truly, truly"));
        assert_eq!(a.span_at(&john, 4), None);
        assert_eq!(a.span_at(&john, 99), None);
        assert!(a.spans(&VRef::new("Rev", 1, 1)).is_empty());
        assert_eq!(a.span_at(&VRef::new("Ps", 23, 1), 2).map(|s| s.text.as_str()), Some(""));
    }

    #[test]
    fn overlaying_a_verse_keeps_corpus_token_indices() {
        use crate::corpus;
        const KJV: &str = concat!(
            r#"{"format":"x","tokenization":"kjv1769-tok2","verses":1}"#,
            "\n",
            r#"{"b":"John","c":3,"v":16,"t":[["","For","",[],0],["","God","",["G2316"],0],"#,
            r#"["","so","",[],0],["","loved",",",["G25"],0],["","the","",[],0],"#,
            r#"["","world",".",["G2889"],0]]}"#,
        );
        const OV: &str = concat!(
            r#"{"format":"overlay-akjv-v1","tokenization":"kjv1769-tok2","source":"AKJV"}"#,
            "\n",
            r#"{"b":"John","c":3,"v":16,"d":[[2,3,"so much loved"],[5,5,"earth"]]}"#,
        );
        let c = corpus::from_str(KJV).unwrap();
        let v = c.verse_at(0).unwrap();
        let a = Akjv::parse("kjv1769-tok2", OV).unwrap();
        let o = a.overlay_verse(v).expect("this verse is re-rendered");

        assert_eq!(o.tokens.len(), v.tokens.len());
        assert_eq!(o.tokens[0].word, "For");
        assert_eq!(o.tokens[1].word, "God");
        assert_eq!(o.tokens[1].strongs, vec!["G2316".to_string()]);
        assert_eq!(o.tokens[2].word, "so much loved");
        assert_eq!(o.tokens[2].post, ",");
        assert!(o.tokens[2].has_flag(FLAG_RERENDERED));
        assert_eq!(o.tokens[3].render(), "");
        assert_eq!(o.tokens[3].strongs, vec!["G25".to_string()]);
        assert_eq!(o.tokens[5].strongs, vec!["G2889".to_string()]);
        assert_eq!(o.tokens[5].word, "earth");
        assert!(o.tokens[5].has_flag(FLAG_RERENDERED));
        assert!(!o.tokens[4].has_flag(FLAG_RERENDERED));

        let plain = corpus::from_str(KJV.replace("John", "Rev").as_str()).unwrap();
        assert!(a.overlay_verse(plain.verse_at(0).unwrap()).is_none());
    }

    #[test]
    fn a_span_past_the_end_of_the_verse_is_ignored() {
        use crate::corpus;
        const KJV: &str = concat!(
            r#"{"format":"x","tokenization":"kjv1769-tok2","verses":1}"#,
            "\n",
            r#"{"b":"Gen","c":1,"v":1,"t":[["","In","",[],0],["","the","",[],0]]}"#,
        );
        const OV: &str = concat!(
            r#"{"format":"overlay-akjv-v1","tokenization":"kjv1769-tok2","source":"x"}"#,
            "\n",
            r#"{"b":"Gen","c":1,"v":1,"d":[[0,0,"At"],[7,9,"nonsense"]]}"#,
        );
        let c = corpus::from_str(KJV).unwrap();
        let a = Akjv::parse("kjv1769-tok2", OV).unwrap();
        let o = a.overlay_verse(c.verse_at(0).unwrap()).unwrap();
        assert_eq!(o.tokens[0].word, "At");
        assert_eq!(o.tokens.len(), 2);
    }

    #[test]
    fn a_stale_overlay_is_refused() {
        assert!(Akjv::parse("kjv1611-tok1", OVERLAY).is_none());
        assert!(Akjv::parse("kjv1769-tok2", "").is_none());
        assert!(Akjv::parse("kjv1769-tok2", "not json at all").is_none());
    }

    #[test]
    fn packed_loads_identically_to_the_text() {
        let text = overlay();
        let bytes = encode_akjv_bin("kjv1769-tok2", OVERLAY).expect("encodes");
        let packed = parse_akjv_bin("kjv1769-tok2", &bytes).unwrap();
        assert_eq!(packed.verse_count(), text.verse_count());
        assert_eq!(packed.source(), text.source());
        for r in [VRef::new("John", 3, 3), VRef::new("Gen", 1, 2), VRef::new("Ps", 23, 1)] {
            assert_eq!(packed.spans(&r), text.spans(&r), "{r:?}");
            for tok in 0..12u16 {
                assert_eq!(packed.span_at(&r, tok), text.span_at(&r, tok), "{r:?} tok {tok}");
            }
        }
    }

    #[test]
    fn packing_is_deterministic() {
        let a = encode_akjv_bin("kjv1769-tok2", OVERLAY).unwrap();
        for _ in 0..8 {
            assert_eq!(encode_akjv_bin("kjv1769-tok2", OVERLAY).unwrap(), a);
        }
    }

    #[test]
    fn a_bad_packed_file_is_none_not_garbage() {
        let good = encode_akjv_bin("kjv1769-tok2", OVERLAY).unwrap();
        assert!(parse_akjv_bin("kjv1769-tok2", b"not an akjvb").is_none());
        assert!(parse_akjv_bin("kjv1769-tok2", &good[..good.len() - 8]).is_none());
        assert!(parse_akjv_bin("kjv1769-tok2", &[]).is_none());
        assert!(parse_akjv_bin("kjv1611-tok1", &good).is_none());
        assert!(encode_akjv_bin("kjv1611-tok1", OVERLAY).is_none());
    }
}
