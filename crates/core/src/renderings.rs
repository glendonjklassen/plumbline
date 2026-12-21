use crate::corpus::{Corpus, FLAG_ADDED};
use crate::reference::VRef;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderingOcc {
    pub vref: VRef,
    pub span: (u16, u16),
}

#[derive(Debug, Clone)]
struct Rendering {
    label: String,
    occs: Vec<RenderingOcc>,
}

#[derive(Debug, Clone, Copy)]
pub struct RenderingView<'a> {
    pub label: &'a str,
    pub count: usize,
    pub occs: &'a [RenderingOcc],
}

#[derive(Debug, Clone, Default)]
pub struct Renderings {
    by_code: HashMap<String, HashMap<String, Rendering>>,
    by_word: HashMap<String, HashMap<String, usize>>,
    sole: HashMap<String, HashMap<String, usize>>,
}

#[derive(Default)]
struct Bucket {
    surfaces: HashMap<String, usize>,
    occs: Vec<RenderingOcc>,
}

impl Renderings {
    pub fn build(corpus: &Corpus) -> Renderings {
        let mut b = RenderingsBuilder::default();
        b.feed(corpus, corpus.len());
        b.finish()
    }
}

#[derive(Default)]
pub struct RenderingsBuilder {
    by_code: HashMap<String, HashMap<String, Bucket>>,
    by_word: HashMap<String, HashMap<String, usize>>,
    sole: HashMap<String, HashMap<String, usize>>,
    next: usize,
}

impl RenderingsBuilder {
    pub fn feed(&mut self, corpus: &Corpus, n: usize) -> bool {
        let end = (self.next + n).min(corpus.len());
        for i in self.next..end {
            let Some(v) = corpus.verse_at(i) else { continue };
            let by_code = &mut self.by_code;
            let by_word = &mut self.by_word;
            let vr = v.vref();
            let mut verse_runs: HashMap<String, Vec<String>> = HashMap::new();
            let last = v.tokens.len().saturating_sub(1) as u16;
            let mut open: HashMap<String, (u16, String)> = HashMap::new();

            for (i, t) in v.tokens.iter().enumerate() {
                let idx = i as u16;
                let added = t.has_flag(FLAG_ADDED);

                if !added && !t.strongs.is_empty() {
                    let nword = normalize(&t.word);
                    if !nword.is_empty() {
                        let mut seen: Vec<&str> = Vec::new();
                        for code in &t.strongs {
                            if seen.contains(&code.as_str()) {
                                continue;
                            }
                            seen.push(code.as_str());
                            let counts = by_word.entry(nword.clone()).or_default();
                            *counts.entry(code.clone()).or_insert(0) += 1;
                        }
                    }
                }

                let active: Vec<&str> = if added {
                    Vec::new()
                } else {
                    let mut s: Vec<&str> = Vec::new();
                    for c in &t.strongs {
                        if !s.contains(&c.as_str()) {
                            s.push(c.as_str());
                        }
                    }
                    s
                };

                let to_close: Vec<String> = open.keys().filter(|k| !active.contains(&k.as_str())).cloned().collect();
                for code in to_close {
                    let (start, surface) = open.remove(&code).unwrap();
                    verse_runs.entry(code.clone()).or_default().push(normalize(&surface));
                    record(by_code, &code, surface, RenderingOcc { vref: vr.clone(), span: (start, idx - 1) });
                }

                for code in active {
                    match open.get_mut(code) {
                        Some((_, surface)) => {
                            surface.push(' ');
                            surface.push_str(&t.word);
                        }
                        None => {
                            open.insert(code.to_string(), (idx, t.word.clone()));
                        }
                    }
                }
            }

            for (code, (start, surface)) in open.drain() {
                verse_runs.entry(code.clone()).or_default().push(normalize(&surface));
                record(by_code, &code, surface, RenderingOcc { vref: vr.clone(), span: (start, last) });
            }

            for (code, surfaces) in verse_runs {
                let word = &surfaces[0];
                if word.is_empty() || word.contains(' ') || surfaces.iter().any(|s| s != word) {
                    continue;
                }
                *self.sole.entry(word.clone()).or_default().entry(code).or_insert(0) += 1;
            }
        }
        self.next = end;
        end < corpus.len()
    }

    pub fn finish(self) -> Renderings {
        let by_code = self
            .by_code
            .into_iter()
            .map(|(code, inner)| {
                let inner = inner
                    .into_iter()
                    .map(|(norm, b)| (norm, Rendering { label: pick_label(&b.surfaces), occs: b.occs }))
                    .collect();
                (code, inner)
            })
            .collect();

        Renderings { by_code, by_word: self.by_word, sole: self.sole }
    }
}

impl Renderings {
    pub fn renderings(&self, code: &str) -> Vec<RenderingView<'_>> {
        let mut out: Vec<RenderingView<'_>> = self
            .by_code
            .get(code)
            .into_iter()
            .flatten()
            .map(|(_, r)| RenderingView { label: &r.label, count: r.occs.len(), occs: &r.occs })
            .collect();
        out.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.label.cmp(b.label)));
        out
    }

    pub fn word_codes(&self, word: &str) -> Vec<(&str, usize)> {
        let key = normalize(word);
        let mut out: Vec<(&str, usize)> =
            self.by_word.get(&key).into_iter().flatten().map(|(c, n)| (c.as_str(), *n)).collect();
        out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        out
    }

    pub fn word_sole_codes(&self, word: &str) -> Vec<(&str, usize)> {
        let mut out: Vec<(&str, usize)> =
            self.sole.get(&normalize(word)).into_iter().flatten().map(|(c, n)| (c.as_str(), *n)).collect();
        out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        out
    }

    pub fn rendering_occs(&self, code: &str, rendering: &str) -> &[RenderingOcc] {
        let key = normalize(rendering);
        self.by_code.get(code).and_then(|m| m.get(&key)).map(|r| r.occs.as_slice()).unwrap_or(&[])
    }
}

fn record(by_code: &mut HashMap<String, HashMap<String, Bucket>>, code: &str, surface: String, occ: RenderingOcc) {
    let norm = normalize(&surface);
    if norm.is_empty() {
        return;
    }
    let bucket = match by_code.get_mut(code) {
        Some(inner) => inner.entry(norm).or_default(),
        None => by_code.entry(code.to_string()).or_default().entry(norm).or_default(),
    };
    *bucket.surfaces.entry(surface).or_insert(0) += 1;
    bucket.occs.push(occ);
}

fn pick_label(surfaces: &HashMap<String, usize>) -> String {
    surfaces
        .iter()
        .max_by(|(sa, ca), (sb, cb)| ca.cmp(cb).then_with(|| sb.cmp(sa)))
        .map(|(s, _)| s.clone())
        .unwrap_or_default()
}

pub fn normalize(s: &str) -> String {
    s.split_whitespace()
        .map(|w| w.chars().filter(|c| c.is_alphabetic()).flat_map(|c| c.to_lowercase()).collect::<String>())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus;

    const SAMPLE: &str = concat!(
        r#"{"format":"x","tokenization":"kjv1769-tok2","verses":7}"#,
        "\n",
        r#"{"b":"1Cor","c":13,"v":1,"t":[["","charity",",",["G26"],0]]}"#,
        "\n",
        r#"{"b":"1Cor","c":13,"v":4,"t":[["","Charity","",["G26"],0],["","suffereth","",["G3114"],0],["","long","",["G3114"],0]]}"#,
        "\n",
        r#"{"b":"1Cor","c":13,"v":5,"t":[["","God","",["H430","H999"],0]]}"#,
        "\n",
        r#"{"b":"1Cor","c":13,"v":6,"t":[["","loved","",["G25"],0],["","the","",["G9999"],1],["","world","",["G25"],0]]}"#,
        "\n",
        r#"{"b":"1Cor","c":13,"v":7,"t":[["","love","",["G25"],0]]}"#,
        "\n",
        r#"{"b":"1Cor","c":13,"v":8,"t":[["","love","",["G5368"],0]]}"#,
        "\n",
        r#"{"b":"1Cor","c":13,"v":9,"t":[["","the","",["G2316"],0],["","living","",["G2198"],0],["","God","",["G2316"],0]]}"#,
    );

    fn build() -> Renderings {
        Renderings::build(&corpus::from_str(SAMPLE).unwrap())
    }

    #[test]
    fn sliced_build_matches_the_one_shot_build() {
        let corpus = corpus::from_str(SAMPLE).unwrap();
        let whole = Renderings::build(&corpus);
        for n in 1..=corpus.len() + 2 {
            let mut b = RenderingsBuilder::default();
            while b.feed(&corpus, n) {}
            let sliced = b.finish();
            for code in ["G26", "G3114", "G25", "G5368", "H430", "H999"] {
                let a: Vec<_> = whole.renderings(code).iter().map(|r| (r.label, r.count)).collect();
                let c: Vec<_> = sliced.renderings(code).iter().map(|r| (r.label, r.count)).collect();
                assert_eq!(a, c, "slice size {n} changed {code}");
            }
            for word in ["god", "love", "charity"] {
                assert_eq!(whole.word_codes(word), sliced.word_codes(word), "slice {n}, word {word}");
            }
        }
    }

    #[test]
    fn contiguous_run_is_one_rendering() {
        let r = build();
        let g3114 = r.renderings("G3114");
        assert_eq!(g3114.len(), 1);
        assert_eq!(g3114[0].label, "suffereth long");
        assert_eq!(g3114[0].count, 1);
        assert_eq!(g3114[0].occs[0].span, (1, 2));
        assert_eq!(g3114[0].occs[0].vref, VRef::new("1Cor", 13, 4));
    }

    #[test]
    fn case_and_punctuation_fold_together() {
        let r = build();
        let g26 = r.renderings("G26");
        assert_eq!(g26.len(), 1, "Charity/charity, must group");
        assert_eq!(g26[0].count, 2);
        assert_eq!(normalize(g26[0].label), "charity");
    }

    #[test]
    fn multi_code_token_extends_every_code() {
        let r = build();
        for code in ["H430", "H999"] {
            let rs = r.renderings(code);
            assert_eq!(rs.len(), 1, "{code} rendered once");
            assert_eq!(normalize(rs[0].label), "god");
            assert_eq!(rs[0].occs[0].span, (0, 0));
        }
    }

    #[test]
    fn added_or_untagged_word_breaks_the_run() {
        let r = build();
        let mut labels: Vec<&str> = r.renderings("G25").iter().map(|v| v.label).collect();
        labels.sort();
        assert_eq!(labels, ["love", "loved", "world"]);
        for v in r.renderings("G25") {
            assert_eq!(v.count, 1);
            assert_eq!(v.occs[0].span.0, v.occs[0].span.1);
        }
    }

    #[test]
    fn flag_added_token_is_ignored_even_with_a_code() {
        let r = build();
        assert!(r.renderings("G9999").is_empty());
        assert!(!r.word_codes("the").iter().any(|(c, _)| *c == "G9999"));
    }

    #[test]
    fn reverse_index_reveals_the_split() {
        let r = build();
        assert_eq!(r.word_codes("love"), vec![("G25", 1), ("G5368", 1)]);
        assert_eq!(r.word_codes("Love"), r.word_codes("love"));
    }

    #[test]
    fn sole_codes_leave_out_the_phrase_a_word_only_sits_inside() {
        let r = build();
        assert_eq!(r.word_codes("suffereth"), vec![("G3114", 1)]);
        assert!(r.word_sole_codes("suffereth").is_empty());
        assert_eq!(r.word_sole_codes("love"), vec![("G25", 1), ("G5368", 1)]);
        assert_eq!(r.word_sole_codes("Charity,"), vec![("G26", 2)]);
        assert!(r.word_sole_codes("nope").is_empty());
        assert_eq!(r.word_codes("the"), vec![("G2316", 1)]);
        assert!(r.word_sole_codes("the").is_empty());
        assert_eq!(r.word_sole_codes("God"), vec![("H430", 1), ("H999", 1)]);
        assert!(r.word_sole_codes("loved").is_empty());
        assert!(r.renderings("G25").iter().any(|v| v.label == "loved"));
    }

    #[test]
    fn rendering_occs_filters_by_rendering() {
        let r = build();
        let occs = r.rendering_occs("G25", "loved");
        assert_eq!(occs.len(), 1);
        assert_eq!(occs[0].vref, VRef::new("1Cor", 13, 6));
        assert_eq!(occs[0].span, (0, 0));
        assert!(r.rendering_occs("G25", "nope").is_empty());
    }
}
