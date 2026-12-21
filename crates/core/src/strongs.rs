use crate::corpus::Corpus;
use crate::reference::VRef;
use crate::Error;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct StrongsEntry {
    pub lemma: Option<String>,
    pub xlit: Option<String>,
    pub pron: Option<String>,
    #[serde(rename = "derivation")]
    pub deriv: Option<String>,
    #[serde(rename = "strongs_def")]
    pub def: Option<String>,
    #[serde(rename = "kjv_def")]
    pub kjv: Option<String>,
}

pub type StrongsDict = HashMap<String, StrongsEntry>;

pub fn load_strongs(path: impl AsRef<Path>) -> Result<StrongsDict, Error> {
    let path = path.as_ref();
    let raw = std::fs::read(path).map_err(|e| Error::Io { path: path.display().to_string(), source: e })?;
    parse_strongs(&raw).map_err(|e| Error::Parse(format!("could not parse {}: {e}", path.display())))
}

pub fn parse_strongs(raw: &[u8]) -> Result<StrongsDict, serde_json::Error> {
    let mut dict: StrongsDict = serde_json::from_slice(raw)?;
    fill_greek_xlit(&mut dict);
    Ok(dict)
}

pub fn fill_greek_xlit(dict: &mut StrongsDict) {
    for (code, e) in dict.iter_mut() {
        if e.xlit.is_none() && code.starts_with('G') {
            if let Some(l) = &e.lemma {
                let r = romanize_greek(l);
                if !r.is_empty() {
                    e.xlit = Some(r);
                }
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct OccurrenceIx {
    map: HashMap<String, Vec<VRef>>,
}

#[derive(Debug, Default)]
pub struct OccurrenceIxBuilder {
    map: HashMap<String, Vec<VRef>>,
    next: usize,
}

impl OccurrenceIxBuilder {
    pub fn feed(&mut self, corpus: &Corpus, n: usize) -> bool {
        let end = (self.next + n).min(corpus.len());
        for i in self.next..end {
            let Some(v) = corpus.verse_at(i) else { continue };
            let refs: BTreeSet<&str> = v.tokens.iter().flat_map(|t| t.strongs.iter().map(String::as_str)).collect();
            let vr = v.vref();
            for r in refs {
                match self.map.get_mut(r) {
                    Some(postings) => postings.push(vr.clone()),
                    None => {
                        self.map.insert(r.to_string(), vec![vr.clone()]);
                    }
                }
            }
        }
        self.next = end;
        end < corpus.len()
    }

    pub fn finish(self) -> OccurrenceIx {
        OccurrenceIx { map: self.map }
    }
}

impl OccurrenceIx {
    pub fn build(corpus: &Corpus) -> Self {
        let mut b = OccurrenceIxBuilder::default();
        b.feed(corpus, corpus.len());
        b.finish()
    }

    pub fn verses(&self, code: &str) -> &[VRef] {
        self.map.get(code).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn count(&self, code: &str) -> usize {
        self.map.get(code).map_or(0, Vec::len)
    }

    pub fn shared_verses(&self, a: &str, b: &str) -> Vec<VRef> {
        let bs: HashSet<&VRef> = self.map.get(b).into_iter().flatten().collect();
        self.map.get(a).into_iter().flatten().filter(|v| bs.contains(v)).cloned().collect()
    }

    pub fn codes(&self) -> impl Iterator<Item = &str> {
        self.map.keys().map(String::as_str)
    }
}

const NON_NAME_CAPITALIZED: &[&str] = &[
    "I", "THOU", "HE", "SHE", "WE", "YE", "THEY", "THIS", "THAT", "THESE", "THOSE", "O", "OH", "AH", "ALAS", "LO",
    "BEHOLD", "WOE", "YEA", "NAY", "AMEN",
];

pub fn is_proper_noun(e: &StrongsEntry) -> bool {
    if let Some(sd) = &e.def {
        if let Some(w) = first_alpha_word(sd) {
            let upper = w.to_uppercase();
            if starts_upper(&w) && !NON_NAME_CAPITALIZED.contains(&upper.as_str()) {
                return true;
            }
        }
    }
    if let Some(kd) = &e.kjv {
        return name_like_list(kd);
    }
    false
}

fn first_alpha_word(t: &str) -> Option<String> {
    let w = t.split_whitespace().next()?;
    let alpha: String = w.chars().filter(|c| c.is_alphabetic()).collect();
    if alpha.is_empty() {
        None
    } else {
        Some(alpha)
    }
}

fn starts_upper(w: &str) -> bool {
    w.chars().next().is_some_and(|c| c.is_uppercase())
}

fn name_like_list(raw: &str) -> bool {
    let cleaned = raw.trim().trim_end_matches('.').trim();
    if cleaned.is_empty() {
        return false;
    }
    cleaned.split(',').all(segment_is_names)
}

fn segment_is_names(seg: &str) -> bool {
    let words: Vec<&str> = seg.split_whitespace().filter(|w| *w != "or").collect();
    !words.is_empty() && words.iter().all(|w| capitalized_word(w))
}

fn capitalized_word(w: &str) -> bool {
    let alpha: String = w.chars().filter(|c| c.is_alphabetic()).collect();
    match alpha.chars().next() {
        Some(c) => c.is_uppercase() && !NON_NAME_CAPITALIZED.contains(&alpha.to_uppercase().as_str()),
        None => false,
    }
}

#[derive(Debug, Clone, Default)]
pub struct Families {
    root_of: HashMap<String, String>,
    members: HashMap<String, Vec<String>>,
}

pub const DERIVATIONS_FORMAT: &str = "plumbline-strongs-derivations-v1";

#[derive(Deserialize)]
struct DerivationsRepr {
    format: String,
    #[serde(default)]
    entries: HashMap<String, Vec<String>>,
}

pub fn load_derivations(path: impl AsRef<Path>) -> Result<HashMap<String, Vec<String>>, Error> {
    let path = path.as_ref();
    let raw = std::fs::read(path).map_err(|e| Error::Io { path: path.display().to_string(), source: e })?;
    parse_derivations(&raw).map_err(|e| Error::Parse(format!("{}: {e}", path.display())))
}

pub fn parse_derivations(raw: &[u8]) -> Result<HashMap<String, Vec<String>>, String> {
    let repr: DerivationsRepr = serde_json::from_slice(raw).map_err(|e| e.to_string())?;
    if repr.format != DERIVATIONS_FORMAT {
        return Err(format!("format {:?}, expected {DERIVATIONS_FORMAT:?}", repr.format));
    }
    Ok(repr.entries)
}

impl Families {
    pub fn from_parents(parents: &HashMap<String, Vec<String>>) -> Families {
        let mut refs: HashMap<&str, Vec<String>> = HashMap::with_capacity(parents.len() * 2);
        for (code, ps) in parents {
            refs.entry(code.as_str()).or_default().extend(ps.iter().filter(|p| *p != code).cloned());
            for p in ps {
                refs.entry(p.as_str()).or_default();
            }
        }
        let mut root_of: HashMap<String, String> = HashMap::with_capacity(refs.len());
        let mut visiting: Vec<String> = Vec::new();
        for code in refs.keys() {
            root(code, &refs, &mut root_of, &mut visiting);
        }
        let mut members: HashMap<String, Vec<String>> = HashMap::new();
        for (code, r) in &root_of {
            members.entry(r.clone()).or_default().push(code.clone());
        }
        for v in members.values_mut() {
            v.sort_by_key(|c| code_order(c));
        }
        Families { root_of, members }
    }

    pub fn family(&self, code: &str) -> Vec<String> {
        self.root_of.get(code).and_then(|r| self.members.get(r)).cloned().unwrap_or_else(|| vec![code.to_string()])
    }
}

fn root(
    code: &str,
    refs: &HashMap<&str, Vec<String>>,
    memo: &mut HashMap<String, String>,
    visiting: &mut Vec<String>,
) -> String {
    if let Some(r) = memo.get(code) {
        return r.clone();
    }
    if visiting.iter().any(|v| v == code) {
        return code.to_string();
    }
    visiting.push(code.to_string());
    let parents: Vec<&str> = refs.get(code).map(|v| v.iter().map(String::as_str).collect()).unwrap_or_default();
    let r = match parents.as_slice() {
        [] => code.to_string(),
        [one] => root(one, refs, memo, visiting),
        many => {
            let mut roots = many.iter().map(|p| root(p, refs, memo, visiting));
            let first = roots.next().unwrap_or_else(|| code.to_string());
            if roots.all(|r| r == first) {
                first
            } else {
                code.to_string()
            }
        }
    };
    visiting.pop();
    memo.insert(code.to_string(), r.clone());
    r
}

fn code_order(code: &str) -> (char, u32) {
    let mut ch = code.chars();
    let l = ch.next().unwrap_or('?');
    (l, ch.as_str().parse().unwrap_or(u32::MAX))
}

pub fn romanize_greek(lemma: &str) -> String {
    let letters: Vec<(char, Option<(char, bool)>)> = lemma.chars().map(|c| (c, greek_base(c))).collect();
    let lower_at = |i: usize| -> Option<char> {
        letters.get(i).and_then(|(_, g)| g.map(|(b, _)| b.to_lowercase().next().unwrap_or(b)))
    };
    let mut out: Vec<String> = Vec::with_capacity(letters.len());
    for (i, (orig, g)) in letters.iter().enumerate() {
        let Some((base, rough)) = *g else {
            out.push(orig.to_string());
            continue;
        };
        let lower = base.to_lowercase().next().unwrap_or(base);
        let upper = base.is_uppercase();
        let prev = if i > 0 { lower_at(i - 1) } else { None };
        let next = lower_at(i + 1);
        let s = match lower {
            'α' => "a",
            'β' => "b",
            'γ' => match next {
                Some('γ' | 'κ' | 'ξ' | 'χ') => "n",
                _ => "g",
            },
            'δ' => "d",
            'ε' => "e",
            'ζ' => "z",
            'η' => "ē",
            'θ' => "th",
            'ι' => "i",
            'κ' => "k",
            'λ' => "l",
            'μ' => "m",
            'ν' => "n",
            'ξ' => "x",
            'ο' => "o",
            'π' => "p",
            'ρ' => {
                if rough {
                    "rh"
                } else {
                    "r"
                }
            }
            'σ' | 'ς' | 'ϲ' => "s",
            'τ' => "t",
            'υ' => match (prev, next) {
                (Some('α' | 'ε' | 'η' | 'ο' | 'ω'), _) | (_, Some('ι')) => "u",
                _ => "y",
            },
            'φ' => "ph",
            'χ' => "ch",
            'ψ' => "ps",
            'ω' => "ō",
            'ϝ' => "w",
            'ϛ' => "st",
            'ϟ' => "q",
            'ϡ' => "ss",
            _ => {
                out.push(orig.to_string());
                continue;
            }
        };
        let mut s = if upper { capitalize(s) } else { s.to_string() };
        let is_vowel = matches!(lower, 'α' | 'ε' | 'η' | 'ι' | 'ο' | 'υ' | 'ω');
        if rough && is_vowel {
            let diphthong =
                matches!((prev, lower), (Some('α' | 'ε' | 'ο' | 'υ'), 'ι') | (Some('α' | 'ε' | 'η' | 'ο'), 'υ'));
            if diphthong && !out.is_empty() {
                let first = out.pop().unwrap_or_default();
                out.push(aspirate(&first));
            } else {
                s = aspirate(&s);
            }
        }
        out.push(s);
    }
    out.concat()
}

fn aspirate(s: &str) -> String {
    match s.chars().next() {
        Some(c) if c.is_uppercase() => format!("H{}", s.to_lowercase()),
        _ => format!("h{s}"),
    }
}

fn capitalize(s: &str) -> String {
    let mut ch = s.chars();
    match ch.next() {
        Some(c) => c.to_uppercase().chain(ch).collect(),
        None => String::new(),
    }
}

fn greek_base(c: char) -> Option<(char, bool)> {
    if let Ok(i) = GREEK_MARKED.binary_search_by_key(&c, |(k, _, _)| *k) {
        let (_, base, rough) = GREEK_MARKED[i];
        return Some((base, rough));
    }
    (('Ͱ'..='Ͽ').contains(&c) && c.is_alphabetic()).then_some((c, false))
}

const GREEK_MARKED: &[(char, char, bool)] = &[
    ('\u{0386}', 'Α', false),
    ('\u{0388}', 'Ε', false),
    ('\u{0389}', 'Η', false),
    ('\u{038a}', 'Ι', false),
    ('\u{038c}', 'Ο', false),
    ('\u{038e}', 'Υ', false),
    ('\u{038f}', 'Ω', false),
    ('\u{0390}', 'ι', false),
    ('\u{03aa}', 'Ι', false),
    ('\u{03ab}', 'Υ', false),
    ('\u{03ac}', 'α', false),
    ('\u{03ad}', 'ε', false),
    ('\u{03ae}', 'η', false),
    ('\u{03af}', 'ι', false),
    ('\u{03b0}', 'υ', false),
    ('\u{03ca}', 'ι', false),
    ('\u{03cb}', 'υ', false),
    ('\u{03cc}', 'ο', false),
    ('\u{03cd}', 'υ', false),
    ('\u{03ce}', 'ω', false),
    ('\u{03d3}', 'ϒ', false),
    ('\u{03d4}', 'ϒ', false),
    ('\u{1f00}', 'α', false),
    ('\u{1f01}', 'α', true),
    ('\u{1f02}', 'α', false),
    ('\u{1f03}', 'α', true),
    ('\u{1f04}', 'α', false),
    ('\u{1f05}', 'α', true),
    ('\u{1f06}', 'α', false),
    ('\u{1f07}', 'α', true),
    ('\u{1f08}', 'Α', false),
    ('\u{1f09}', 'Α', true),
    ('\u{1f0a}', 'Α', false),
    ('\u{1f0b}', 'Α', true),
    ('\u{1f0c}', 'Α', false),
    ('\u{1f0d}', 'Α', true),
    ('\u{1f0e}', 'Α', false),
    ('\u{1f0f}', 'Α', true),
    ('\u{1f10}', 'ε', false),
    ('\u{1f11}', 'ε', true),
    ('\u{1f12}', 'ε', false),
    ('\u{1f13}', 'ε', true),
    ('\u{1f14}', 'ε', false),
    ('\u{1f15}', 'ε', true),
    ('\u{1f18}', 'Ε', false),
    ('\u{1f19}', 'Ε', true),
    ('\u{1f1a}', 'Ε', false),
    ('\u{1f1b}', 'Ε', true),
    ('\u{1f1c}', 'Ε', false),
    ('\u{1f1d}', 'Ε', true),
    ('\u{1f20}', 'η', false),
    ('\u{1f21}', 'η', true),
    ('\u{1f22}', 'η', false),
    ('\u{1f23}', 'η', true),
    ('\u{1f24}', 'η', false),
    ('\u{1f25}', 'η', true),
    ('\u{1f26}', 'η', false),
    ('\u{1f27}', 'η', true),
    ('\u{1f28}', 'Η', false),
    ('\u{1f29}', 'Η', true),
    ('\u{1f2a}', 'Η', false),
    ('\u{1f2b}', 'Η', true),
    ('\u{1f2c}', 'Η', false),
    ('\u{1f2d}', 'Η', true),
    ('\u{1f2e}', 'Η', false),
    ('\u{1f2f}', 'Η', true),
    ('\u{1f30}', 'ι', false),
    ('\u{1f31}', 'ι', true),
    ('\u{1f32}', 'ι', false),
    ('\u{1f33}', 'ι', true),
    ('\u{1f34}', 'ι', false),
    ('\u{1f35}', 'ι', true),
    ('\u{1f36}', 'ι', false),
    ('\u{1f37}', 'ι', true),
    ('\u{1f38}', 'Ι', false),
    ('\u{1f39}', 'Ι', true),
    ('\u{1f3a}', 'Ι', false),
    ('\u{1f3b}', 'Ι', true),
    ('\u{1f3c}', 'Ι', false),
    ('\u{1f3d}', 'Ι', true),
    ('\u{1f3e}', 'Ι', false),
    ('\u{1f3f}', 'Ι', true),
    ('\u{1f40}', 'ο', false),
    ('\u{1f41}', 'ο', true),
    ('\u{1f42}', 'ο', false),
    ('\u{1f43}', 'ο', true),
    ('\u{1f44}', 'ο', false),
    ('\u{1f45}', 'ο', true),
    ('\u{1f48}', 'Ο', false),
    ('\u{1f49}', 'Ο', true),
    ('\u{1f4a}', 'Ο', false),
    ('\u{1f4b}', 'Ο', true),
    ('\u{1f4c}', 'Ο', false),
    ('\u{1f4d}', 'Ο', true),
    ('\u{1f50}', 'υ', false),
    ('\u{1f51}', 'υ', true),
    ('\u{1f52}', 'υ', false),
    ('\u{1f53}', 'υ', true),
    ('\u{1f54}', 'υ', false),
    ('\u{1f55}', 'υ', true),
    ('\u{1f56}', 'υ', false),
    ('\u{1f57}', 'υ', true),
    ('\u{1f59}', 'Υ', true),
    ('\u{1f5b}', 'Υ', true),
    ('\u{1f5d}', 'Υ', true),
    ('\u{1f5f}', 'Υ', true),
    ('\u{1f60}', 'ω', false),
    ('\u{1f61}', 'ω', true),
    ('\u{1f62}', 'ω', false),
    ('\u{1f63}', 'ω', true),
    ('\u{1f64}', 'ω', false),
    ('\u{1f65}', 'ω', true),
    ('\u{1f66}', 'ω', false),
    ('\u{1f67}', 'ω', true),
    ('\u{1f68}', 'Ω', false),
    ('\u{1f69}', 'Ω', true),
    ('\u{1f6a}', 'Ω', false),
    ('\u{1f6b}', 'Ω', true),
    ('\u{1f6c}', 'Ω', false),
    ('\u{1f6d}', 'Ω', true),
    ('\u{1f6e}', 'Ω', false),
    ('\u{1f6f}', 'Ω', true),
    ('\u{1f70}', 'α', false),
    ('\u{1f71}', 'α', false),
    ('\u{1f72}', 'ε', false),
    ('\u{1f73}', 'ε', false),
    ('\u{1f74}', 'η', false),
    ('\u{1f75}', 'η', false),
    ('\u{1f76}', 'ι', false),
    ('\u{1f77}', 'ι', false),
    ('\u{1f78}', 'ο', false),
    ('\u{1f79}', 'ο', false),
    ('\u{1f7a}', 'υ', false),
    ('\u{1f7b}', 'υ', false),
    ('\u{1f7c}', 'ω', false),
    ('\u{1f7d}', 'ω', false),
    ('\u{1f80}', 'α', false),
    ('\u{1f81}', 'α', true),
    ('\u{1f82}', 'α', false),
    ('\u{1f83}', 'α', true),
    ('\u{1f84}', 'α', false),
    ('\u{1f85}', 'α', true),
    ('\u{1f86}', 'α', false),
    ('\u{1f87}', 'α', true),
    ('\u{1f88}', 'Α', false),
    ('\u{1f89}', 'Α', true),
    ('\u{1f8a}', 'Α', false),
    ('\u{1f8b}', 'Α', true),
    ('\u{1f8c}', 'Α', false),
    ('\u{1f8d}', 'Α', true),
    ('\u{1f8e}', 'Α', false),
    ('\u{1f8f}', 'Α', true),
    ('\u{1f90}', 'η', false),
    ('\u{1f91}', 'η', true),
    ('\u{1f92}', 'η', false),
    ('\u{1f93}', 'η', true),
    ('\u{1f94}', 'η', false),
    ('\u{1f95}', 'η', true),
    ('\u{1f96}', 'η', false),
    ('\u{1f97}', 'η', true),
    ('\u{1f98}', 'Η', false),
    ('\u{1f99}', 'Η', true),
    ('\u{1f9a}', 'Η', false),
    ('\u{1f9b}', 'Η', true),
    ('\u{1f9c}', 'Η', false),
    ('\u{1f9d}', 'Η', true),
    ('\u{1f9e}', 'Η', false),
    ('\u{1f9f}', 'Η', true),
    ('\u{1fa0}', 'ω', false),
    ('\u{1fa1}', 'ω', true),
    ('\u{1fa2}', 'ω', false),
    ('\u{1fa3}', 'ω', true),
    ('\u{1fa4}', 'ω', false),
    ('\u{1fa5}', 'ω', true),
    ('\u{1fa6}', 'ω', false),
    ('\u{1fa7}', 'ω', true),
    ('\u{1fa8}', 'Ω', false),
    ('\u{1fa9}', 'Ω', true),
    ('\u{1faa}', 'Ω', false),
    ('\u{1fab}', 'Ω', true),
    ('\u{1fac}', 'Ω', false),
    ('\u{1fad}', 'Ω', true),
    ('\u{1fae}', 'Ω', false),
    ('\u{1faf}', 'Ω', true),
    ('\u{1fb0}', 'α', false),
    ('\u{1fb1}', 'α', false),
    ('\u{1fb2}', 'α', false),
    ('\u{1fb3}', 'α', false),
    ('\u{1fb4}', 'α', false),
    ('\u{1fb6}', 'α', false),
    ('\u{1fb7}', 'α', false),
    ('\u{1fb8}', 'Α', false),
    ('\u{1fb9}', 'Α', false),
    ('\u{1fba}', 'Α', false),
    ('\u{1fbb}', 'Α', false),
    ('\u{1fbc}', 'Α', false),
    ('\u{1fbe}', 'ι', false),
    ('\u{1fc2}', 'η', false),
    ('\u{1fc3}', 'η', false),
    ('\u{1fc4}', 'η', false),
    ('\u{1fc6}', 'η', false),
    ('\u{1fc7}', 'η', false),
    ('\u{1fc8}', 'Ε', false),
    ('\u{1fc9}', 'Ε', false),
    ('\u{1fca}', 'Η', false),
    ('\u{1fcb}', 'Η', false),
    ('\u{1fcc}', 'Η', false),
    ('\u{1fd0}', 'ι', false),
    ('\u{1fd1}', 'ι', false),
    ('\u{1fd2}', 'ι', false),
    ('\u{1fd3}', 'ι', false),
    ('\u{1fd6}', 'ι', false),
    ('\u{1fd7}', 'ι', false),
    ('\u{1fd8}', 'Ι', false),
    ('\u{1fd9}', 'Ι', false),
    ('\u{1fda}', 'Ι', false),
    ('\u{1fdb}', 'Ι', false),
    ('\u{1fe0}', 'υ', false),
    ('\u{1fe1}', 'υ', false),
    ('\u{1fe2}', 'υ', false),
    ('\u{1fe3}', 'υ', false),
    ('\u{1fe4}', 'ρ', false),
    ('\u{1fe5}', 'ρ', true),
    ('\u{1fe6}', 'υ', false),
    ('\u{1fe7}', 'υ', false),
    ('\u{1fe8}', 'Υ', false),
    ('\u{1fe9}', 'Υ', false),
    ('\u{1fea}', 'Υ', false),
    ('\u{1feb}', 'Υ', false),
    ('\u{1fec}', 'Ρ', true),
    ('\u{1ff2}', 'ω', false),
    ('\u{1ff3}', 'ω', false),
    ('\u{1ff4}', 'ω', false),
    ('\u{1ff6}', 'ω', false),
    ('\u{1ff7}', 'ω', false),
    ('\u{1ff8}', 'Ο', false),
    ('\u{1ff9}', 'Ο', false),
    ('\u{1ffa}', 'Ω', false),
    ('\u{1ffb}', 'Ω', false),
    ('\u{1ffc}', 'Ω', false),
];

#[cfg(test)]
mod tests {
    #[test]
    fn sliced_occurrence_build_matches_the_one_shot_build() {
        const SAMPLE: &str = concat!(
            r#"{"format":"x","tokenization":"kjv1769-tok2","verses":3}"#,
            "\n",
            r#"{"b":"Gen","c":1,"v":1,"t":[["","In","",["H7225"],0],["","God","",["H430"],0]]}"#,
            "\n",
            r#"{"b":"Gen","c":1,"v":2,"t":[["","God","",["H430"],0],["","moved","",["H7363"],0]]}"#,
            "\n",
            r#"{"b":"Gen","c":1,"v":3,"t":[["","God","",["H430","H430"],0]]}"#,
        );
        let corpus = corpus::from_str(SAMPLE).unwrap();
        let whole = OccurrenceIx::build(&corpus);
        for n in 1..=corpus.len() + 2 {
            let mut b = OccurrenceIxBuilder::default();
            while b.feed(&corpus, n) {}
            let sliced = b.finish();
            for code in ["H430", "H7225", "H7363", "H9999"] {
                assert_eq!(whole.verses(code), sliced.verses(code), "slice {n} changed {code}");
            }
        }
        assert_eq!(whole.verses("H430").len(), 3);
    }

    use super::*;
    use crate::corpus;

    const SAMPLE: &str = concat!(
        r#"{"format":"x","tokenization":"kjv1769-tok2","verses":3}"#,
        "\n",
        r#"{"b":"Gen","c":1,"t":[["","God","",["H430"],0],["","created","",["H1254"],0]],"v":1}"#,
        "\n",
        r#"{"b":"Gen","c":1,"t":[["","God","",["H430"],0]],"v":2}"#,
        "\n",
        r#"{"b":"John","c":1,"t":[["","God","",["H430"],0],["","created","",["H1254"],0]],"v":1}"#,
    );

    #[test]
    fn occurrence_index_counts_and_shares() {
        let c = corpus::from_str(SAMPLE).unwrap();
        let ix = OccurrenceIx::build(&c);
        assert_eq!(ix.count("H430"), 3);
        assert_eq!(ix.count("H1254"), 2);
        let shared = ix.shared_verses("H430", "H1254");
        assert_eq!(shared, vec![VRef::new("Gen", 1, 1), VRef::new("John", 1, 1)]);
    }

    #[test]
    fn proper_noun_heuristic() {
        let name = StrongsEntry { def: Some("Nob, a place in Palestine".into()), ..Default::default() };
        assert!(is_proper_noun(&name));

        let common = StrongsEntry { def: Some("to drive (an animal, chariot)".into()), ..Default::default() };
        assert!(!is_proper_noun(&common));

        let pronoun = StrongsEntry { def: Some("I exist".into()), ..Default::default() };
        assert!(!is_proper_noun(&pronoun));

        let via_kjv = StrongsEntry {
            def: Some("a Gadarene or inhabitant of Gadara".into()),
            kjv: Some("Gadarene".into()),
            ..Default::default()
        };
        assert!(is_proper_noun(&via_kjv));
    }

    #[test]
    fn proper_noun_reads_past_leading_whitespace() {
        let indented = StrongsEntry { def: Some("  \n\tNob, a place in Palestine".into()), ..Default::default() };
        assert!(is_proper_noun(&indented));

        let indented_common =
            StrongsEntry { def: Some("   to drive (an animal, chariot)".into()), ..Default::default() };
        assert!(!is_proper_noun(&indented_common));
    }

    #[test]
    fn strongs_entry_json_field_names() {
        let json = r#"{"lemma":"רֵאשִׁית","xlit":"rêʼshîyth","strongs_def":"the first","kjv_def":"beginning"}"#;
        let e: StrongsEntry = serde_json::from_str(json).unwrap();
        assert_eq!(e.lemma.as_deref(), Some("רֵאשִׁית"));
        assert_eq!(e.def.as_deref(), Some("the first"));
        assert_eq!(e.kjv.as_deref(), Some("beginning"));
        assert_eq!(e.deriv, None);
    }

    fn parents(rows: &[(&str, &[&str])]) -> HashMap<String, Vec<String>> {
        rows.iter().map(|(c, ps)| (c.to_string(), ps.iter().map(|p| p.to_string()).collect())).collect()
    }

    #[test]
    fn the_derivation_file_is_read_by_its_stamp() {
        let ok = br#"{"format":"plumbline-strongs-derivations-v1","entries":{"G26":["G25"]}}"#;
        assert_eq!(parse_derivations(ok).unwrap()["G26"], ["G25"]);
        let other = br#"{"format":"plumbline-strongs-derivations-v2","entries":{}}"#;
        assert!(parse_derivations(other).unwrap_err().contains("v2"));
        assert!(parse_derivations(b"{not json").is_err());
        assert!(parse_derivations(br#"{"format":"plumbline-strongs-derivations-v1"}"#).unwrap().is_empty());
    }

    #[test]
    fn a_family_is_everything_under_one_root() {
        let f = Families::from_parents(&parents(&[
            ("G1139", &["G1142"]),
            ("G1140", &["G1142"]),
            ("G1141", &["G1140", "G1142"]),
            ("G1225", &["G1223", "G906"]),
            ("G1228", &["G1225"]),
            ("H2617", &["H2616"]),
            ("H2603", &["H2603"]),
        ]));
        assert_eq!(f.family("G1140"), ["G1139", "G1140", "G1141", "G1142"]);
        assert_eq!(f.family("G1142"), f.family("G1139"));
        assert_eq!(f.family("G1228"), ["G1225", "G1228"]);
        assert_eq!(f.family("G906"), ["G906"]);
        assert_eq!(f.family("G1223"), ["G1223"]);
        assert_eq!(f.family("H2617"), ["H2616", "H2617"]);
        assert_eq!(f.family("H2616"), ["H2616", "H2617"]);
        assert_eq!(f.family("H2603"), ["H2603"]);
        assert_eq!(f.family("G9999"), ["G9999"]);
    }

    #[test]
    fn a_derivation_cycle_terminates() {
        let f = Families::from_parents(&parents(&[("G1", &["G2"]), ("G2", &["G1"]), ("G3", &["G9"])]));
        let fam = f.family("G1");
        assert_eq!(fam, ["G1", "G2"]);
        assert_eq!(f.family("G2"), fam);
        assert_eq!(f.family("G3"), ["G3", "G9"]);
    }

    #[test]
    fn greek_is_romanized_the_sbl_way() {
        for (lemma, want) in [
            ("δαιμόνιον", "daimonion"),
            ("δαίμων", "daimōn"),
            ("δαιμονίζομαι", "daimonizomai"),
            ("ἀγάπη", "agapē"),
            ("Ἰησοῦς", "Iēsous"),
            ("Χριστός", "Christos"),
            ("ἁμαρτία", "hamartia"),
            ("οὗτος", "houtos"),
            ("υἱός", "huios"),
            ("ἄγγελος", "angelos"),
            ("εὐαγγέλιον", "euangelion"),
            ("ψυχή", "psychē"),
            ("ῥῆμα", "rhēma"),
            ("Ἑβραῖος", "Hebraios"),
            ("ζῷον", "zōon"),
            ("Μωϋσῆς", "Mōusēs"),
            ("θεός", "theos"),
            ("ἐγκράτεια", "enkrateia"),
            ("Ῥώμη", "Rhōmē"),
            ("ἀλλ’ ἤ", "all’ ē"),
            ("abc", "abc"),
        ] {
            assert_eq!(romanize_greek(lemma), want, "{lemma}");
        }
    }

    #[test]
    fn parsing_fills_greek_transliterations_and_keeps_the_rest() {
        let raw = r#"{
          "G26":{"lemma":"ἀγάπη"},
          "G1":{"lemma":"Α","xlit":"shipped"},
          "G2":{"strongs_def":"no lemma"},
          "H1":{"lemma":"אָב","xlit":"ʼâb"},
          "H2":{"lemma":"אֵם"}
        }"#;
        let d = parse_strongs(raw.as_bytes()).unwrap();
        assert_eq!(d["G26"].xlit.as_deref(), Some("agapē"));
        assert_eq!(d["G1"].xlit.as_deref(), Some("shipped"), "a shipped transliteration is kept");
        assert_eq!(d["G2"].xlit, None);
        assert_eq!(d["H1"].xlit.as_deref(), Some("ʼâb"));
        assert_eq!(d["H2"].xlit, None, "Hebrew is never derived: the data carries its own");
    }
}
