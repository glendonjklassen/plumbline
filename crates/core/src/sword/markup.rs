use crate::corpus::{Token, FLAG_ADDED, FLAG_DIVINE, FLAG_PARA, FLAG_TITLE};

use super::conf::Conf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Markup {
    Osis,
    Thml,
    Gbf,
    Plain,
}

pub const MARKUPS: [(&str, Markup); 6] = [
    ("osis", Markup::Osis),
    ("tei", Markup::Osis),
    ("thml", Markup::Thml),
    ("gbf", Markup::Gbf),
    ("plain", Markup::Plain),
    ("", Markup::Plain),
];

pub fn markup_of(conf: &Conf) -> Markup {
    let token = conf.token("SourceType");
    MARKUPS.iter().find(|(t, _)| *t == token).map_or(Markup::Plain, |(_, m)| *m)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Keep,
    Skip,
    Added,
    Divine,
    Title,
    Word,
    Quote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rule {
    Enter(Mode),
    Leave,
    Para,
    Break,
    OsisTitle,
    OsisDiv,
    OsisMilestone,
    OsisLb,
    OsisQuote,
    ThmlSync,
    ThmlDiv,
}

const OSIS: [(&str, Rule); 24] = [
    ("note", Rule::Enter(Mode::Skip)),
    ("figure", Rule::Enter(Mode::Skip)),
    ("head", Rule::Enter(Mode::Skip)),
    ("speaker", Rule::Enter(Mode::Skip)),
    ("title", Rule::OsisTitle),
    ("div", Rule::OsisDiv),
    ("milestone", Rule::OsisMilestone),
    ("lb", Rule::OsisLb),
    ("q", Rule::OsisQuote),
    ("p", Rule::Para),
    ("l", Rule::Break),
    ("lg", Rule::Break),
    ("br", Rule::Break),
    ("list", Rule::Break),
    ("item", Rule::Break),
    ("table", Rule::Break),
    ("row", Rule::Break),
    ("cell", Rule::Break),
    ("transchange", Rule::Enter(Mode::Added)),
    ("divinename", Rule::Enter(Mode::Divine)),
    ("w", Rule::Enter(Mode::Word)),
    ("seg", Rule::Enter(Mode::Keep)),
    ("hi", Rule::Enter(Mode::Keep)),
    ("foreign", Rule::Enter(Mode::Keep)),
];

const THML: [(&str, Rule); 19] = [
    ("note", Rule::Enter(Mode::Skip)),
    ("deleted", Rule::Enter(Mode::Skip)),
    ("title", Rule::Enter(Mode::Skip)),
    ("h1", Rule::Enter(Mode::Skip)),
    ("h2", Rule::Enter(Mode::Skip)),
    ("h3", Rule::Enter(Mode::Skip)),
    ("h4", Rule::Enter(Mode::Skip)),
    ("h5", Rule::Enter(Mode::Skip)),
    ("h6", Rule::Enter(Mode::Skip)),
    ("div", Rule::ThmlDiv),
    ("sync", Rule::ThmlSync),
    ("i", Rule::Enter(Mode::Added)),
    ("added", Rule::Enter(Mode::Added)),
    ("p", Rule::Para),
    ("br", Rule::Break),
    ("table", Rule::Break),
    ("tr", Rule::Break),
    ("td", Rule::Break),
    ("li", Rule::Break),
];

const GBF: [(&str, Rule); 16] = [
    ("FI", Rule::Enter(Mode::Added)),
    ("Fi", Rule::Leave),
    ("RF", Rule::Enter(Mode::Skip)),
    ("Rf", Rule::Leave),
    ("TS", Rule::Enter(Mode::Skip)),
    ("Ts", Rule::Leave),
    ("TT", Rule::Enter(Mode::Skip)),
    ("Tt", Rule::Leave),
    ("TB", Rule::Enter(Mode::Skip)),
    ("Tb", Rule::Leave),
    ("TH", Rule::Enter(Mode::Title)),
    ("Th", Rule::Leave),
    ("CM", Rule::Para),
    ("CL", Rule::Break),
    ("CG", Rule::Break),
    ("CT", Rule::Break),
];

const SKIPPED_DIVS: [&str; 6] = ["colophon", "introduction", "preface", "sechead", "title", "bibliography"];

pub fn is_punct(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_punctuation();
    }
    matches!(
        c as u32,
        0x00A1 | 0x00A7 | 0x00AB | 0x00B6 | 0x00B7 | 0x00BB | 0x00BF
            | 0x037E | 0x0387
            | 0x055A..=0x055F | 0x0589 | 0x058A
            | 0x05BE | 0x05C0 | 0x05C3 | 0x05C6 | 0x05F3 | 0x05F4
            | 0x060C | 0x060D | 0x061B | 0x061F | 0x066A..=0x066D | 0x06D4
            | 0x0964 | 0x0965 | 0x0970
            | 0x0E2F | 0x0E46 | 0x0E4F | 0x0E5A | 0x0E5B
            | 0x104A..=0x104F
            | 0x1361..=0x1368
            | 0x17D4..=0x17DA
            | 0x2000..=0x206F
            | 0x2E00..=0x2E7F
            | 0x3000..=0x303F
            | 0xFE10..=0xFE1F | 0xFE30..=0xFE6F
            | 0xFF01..=0xFF0F | 0xFF1A..=0xFF20 | 0xFF3B..=0xFF40 | 0xFF5B..=0xFF65
    )
}

pub fn is_unspaced(c: char) -> bool {
    crate::search::is_han(c) || matches!(c as u32, 0x3041..=0x3096 | 0x30A1..=0x30FA)
}

fn strong_code(raw: &str, greek: bool) -> Option<String> {
    let s = raw.trim();
    let s = s.rsplit(':').next().unwrap_or(s);
    let mut chars = s.chars();
    let first = chars.next()?;
    let (prefix, digits) = match first.to_ascii_uppercase() {
        'H' => ('H', chars.as_str()),
        'G' => ('G', chars.as_str()),
        d if d.is_ascii_digit() => (if greek { 'G' } else { 'H' }, s),
        _ => return None,
    };
    let digits: String = digits.chars().take_while(|c| c.is_ascii_digit()).collect();
    let n: u32 = digits.parse().ok()?;
    (n > 0).then(|| format!("{prefix}{n}"))
}

fn attr<'a>(attrs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    attrs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

#[derive(Debug, PartialEq, Eq)]
enum TagKind {
    Open,
    Close,
    Empty,
}

struct Tag {
    name: String,
    kind: TagKind,
    attrs: Vec<(String, String)>,
}

fn parse_tag(body: &str) -> Tag {
    let body = body.trim();
    let (kind, body) = if let Some(rest) = body.strip_prefix('/') {
        (TagKind::Close, rest)
    } else if let Some(rest) = body.strip_suffix('/') {
        (TagKind::Empty, rest)
    } else {
        (TagKind::Open, body)
    };
    let body = body.trim();
    let name_end = body.find(char::is_whitespace).unwrap_or(body.len());
    let name = body[..name_end].to_ascii_lowercase();
    let mut attrs = Vec::new();
    let mut rest = body[name_end..].trim_start();
    while let Some(eq) = rest.find('=') {
        let key = rest[..eq].trim().to_ascii_lowercase();
        let after = rest[eq + 1..].trim_start();
        let Some(quote) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else { break };
        let Some(end) = after[1..].find(quote) else { break };
        attrs.push((key, decode_entities(&after[1..1 + end])));
        rest = after[end + 2..].trim_start();
    }
    Tag { name, kind, attrs }
}

fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        let Some(end) = tail.find(';').filter(|e| *e <= 10) else {
            out.push('&');
            rest = &tail[1..];
            continue;
        };
        let name = &tail[1..end];
        let known = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => name
                .strip_prefix("#x")
                .or_else(|| name.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| name.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match known {
            Some(c) => {
                out.push(c);
                rest = &tail[end + 1..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

pub struct VerseReader {
    markup: Markup,
    greek: bool,
    para: bool,
}

type Open = (String, Mode, Vec<String>, (usize, usize));

struct Pass<'a> {
    reader: &'a mut VerseReader,
    tokens: Vec<Token>,
    stack: Vec<Open>,
    cur: String,
    cur_flags: u32,
    cur_codes: Vec<String>,
    cur_solo: bool,
    spaced: bool,
    lead: String,
}

impl Pass<'_> {
    fn depth(&self, mode: Mode) -> bool {
        self.stack.iter().any(|(_, m, _, _)| *m == mode)
    }

    fn flags(&self) -> u32 {
        let mut f = 0;
        for (_, m, _, _) in &self.stack {
            f |= match m {
                Mode::Added => FLAG_ADDED,
                Mode::Divine => FLAG_DIVINE,
                Mode::Title => FLAG_TITLE,
                _ => 0,
            };
        }
        f
    }

    fn has_word(&self) -> bool {
        self.cur.chars().any(|c| !is_punct(c))
    }

    fn flush(&mut self) {
        if self.cur.is_empty() {
            return;
        }
        let cur = std::mem::take(&mut self.cur);
        let codes = std::mem::take(&mut self.cur_codes);
        let flags = std::mem::take(&mut self.cur_flags);
        self.cur_solo = false;
        let first = cur.char_indices().find(|(_, c)| !is_punct(*c)).map(|(i, _)| i);
        let Some(first) = first else {
            let in_title = self.depth(Mode::Title);
            match self.tokens.last_mut() {
                Some(prev) if !in_title || prev.flags & FLAG_TITLE != 0 => {
                    if self.spaced {
                        prev.post.push(' ');
                    }
                    prev.post.push_str(&cur);
                }
                _ => {
                    self.lead.push_str(&cur);
                    self.lead.push(' ');
                }
            }
            self.spaced = false;
            return;
        };
        let last =
            cur.char_indices().rev().find(|(_, c)| !is_punct(*c)).map(|(i, c)| i + c.len_utf8()).unwrap_or(cur.len());
        let mut flags = flags;
        if std::mem::take(&mut self.reader.para) {
            flags |= FLAG_PARA;
        }
        let mut pre = std::mem::take(&mut self.lead);
        pre.push_str(&cur[..first]);
        let word =
            if flags & FLAG_DIVINE != 0 { cur[first..last].to_uppercase() } else { cur[first..last].to_string() };
        self.tokens.push(Token { pre, word, post: cur[last..].to_string(), strongs: codes, flags });
        self.spaced = false;
    }

    fn text(&mut self, raw: &str) {
        if self.depth(Mode::Skip) {
            return;
        }
        let decoded = decode_entities(raw);
        for c in decoded.chars() {
            if c.is_whitespace() || c == '\u{00A0}' {
                self.flush();
                self.spaced = true;
                continue;
            }
            let word_char = !is_punct(c);
            if word_char && (self.cur_solo || (is_unspaced(c) && self.has_word())) {
                self.flush();
            }
            if word_char {
                self.cur_flags |= self.flags();
                self.cur_solo = is_unspaced(c);
            }
            self.cur.push(c);
        }
    }

    fn codes(&mut self, codes: Vec<String>, from: (usize, usize)) {
        let grew = self.tokens.len() > from.0 || self.cur.len() > from.1;
        let target = if !grew {
            None
        } else if self.has_word() {
            Some(&mut self.cur_codes)
        } else {
            self.tokens.last_mut().map(|t| &mut t.strongs)
        };
        if let Some(list) = target {
            for c in codes {
                if !list.contains(&c) {
                    list.push(c);
                }
            }
        }
    }

    fn enter(&mut self, name: &str, mode: Mode, codes: Vec<String>, open: bool) {
        if open {
            let from = (self.tokens.len(), self.cur.len());
            self.stack.push((name.to_string(), mode, codes, from));
        }
    }

    fn leave(&mut self, name: &str) {
        let Some(at) = self.stack.iter().rposition(|(n, _, _, _)| n == name) else { return };
        if self.stack[at].1 == Mode::Title {
            self.flush();
        }
        let (_, mode, codes, from) = self.stack.remove(at);
        match mode {
            Mode::Word => self.codes(codes, from),
            Mode::Quote => {
                if let Some(mark) = codes.first() {
                    self.text(mark);
                }
            }
            _ => {}
        }
    }

    fn apply(&mut self, rule: Rule, tag: &Tag) {
        let open = tag.kind == TagKind::Open;
        let a = |k: &str| attr(&tag.attrs, k).unwrap_or("");
        match rule {
            Rule::Enter(Mode::Word) => {
                let greek = self.reader.greek;
                let codes: Vec<String> = a("lemma").split_whitespace().filter_map(|c| strong_code(c, greek)).collect();
                self.enter(&tag.name, Mode::Word, codes, open);
            }
            Rule::Enter(mode) => self.enter(&tag.name, mode, Vec::new(), open),
            Rule::Leave => {}
            Rule::Para => {
                self.flush();
                self.reader.para = true;
            }
            Rule::Break => self.flush(),
            Rule::OsisTitle => {
                let canonical = a("type").eq_ignore_ascii_case("psalm") || a("canonical").eq_ignore_ascii_case("true");
                self.flush();
                self.enter(&tag.name, if canonical { Mode::Title } else { Mode::Skip }, Vec::new(), open);
            }
            Rule::OsisDiv | Rule::ThmlDiv => {
                let kind = if rule == Rule::OsisDiv { a("type") } else { a("class") }.to_ascii_lowercase();
                if kind == "paragraph" {
                    self.flush();
                    self.reader.para = true;
                }
                let mode = if SKIPPED_DIVS.contains(&kind.as_str()) { Mode::Skip } else { Mode::Keep };
                self.enter(&tag.name, mode, Vec::new(), open);
            }
            Rule::OsisMilestone => match a("type") {
                "x-p" | "x-extra-p" => {
                    self.flush();
                    self.reader.para = true;
                }
                "cQuote" => {
                    let mark = a("marker").to_string();
                    self.text(&mark);
                }
                _ => {}
            },
            Rule::OsisLb => {
                self.flush();
                if a("type").contains("paragraph") {
                    self.reader.para = true;
                }
            }
            Rule::OsisQuote => {
                let stated = attr(&tag.attrs, "marker");
                let voiced = attr(&tag.attrs, "who").is_some();
                let inner = a("level").parse::<u32>().is_ok_and(|l| l % 2 == 0);
                let closing = attr(&tag.attrs, "eid").is_some();
                let default = match (closing, inner) {
                    (false, false) => "\u{201C}",
                    (false, true) => "\u{2018}",
                    (true, false) => "\u{201D}",
                    (true, true) => "\u{2019}",
                };
                let mark = match stated {
                    Some(m) => m.to_string(),
                    None if voiced => String::new(),
                    None => default.to_string(),
                };
                self.text(&mark);
                if open {
                    let end = match stated {
                        Some(_) => Vec::new(),
                        None if voiced => Vec::new(),
                        None => vec![if inner { "\u{2019}" } else { "\u{201D}" }.to_string()],
                    };
                    self.enter(&tag.name, Mode::Quote, end, true);
                }
            }
            Rule::ThmlSync => {
                if a("type").eq_ignore_ascii_case("strongs") {
                    let greek = self.reader.greek;
                    let codes: Vec<String> = strong_code(a("value"), greek).into_iter().collect();
                    self.codes(codes, (0, 0));
                }
            }
        }
    }

    fn xml(&mut self, body: &str, table: &[(&str, Rule)]) {
        if body.starts_with('!') || body.starts_with('?') {
            return;
        }
        let tag = parse_tag(body);
        if tag.kind == TagKind::Close {
            self.leave(&tag.name);
            return;
        }
        match table.iter().find(|(n, _)| *n == tag.name) {
            Some((_, rule)) => self.apply(*rule, &tag),
            None => self.enter(&tag.name, Mode::Keep, Vec::new(), tag.kind == TagKind::Open),
        }
    }

    fn gbf(&mut self, body: &str) {
        let greek = self.reader.greek;
        if let Some(code) = body.strip_prefix("WG").or_else(|| body.strip_prefix("WH")) {
            let lettered = format!("{}{}", &body[1..2], code);
            self.codes(strong_code(&lettered, greek).into_iter().collect(), (0, 0));
            return;
        }
        let Some((name, rule)) = GBF.iter().find(|(n, _)| *n == body) else { return };
        match rule {
            Rule::Leave => self.leave(&name.to_ascii_uppercase()),
            Rule::Enter(mode) => {
                if *mode == Mode::Title {
                    self.flush();
                }
                self.enter(name, *mode, Vec::new(), true);
            }
            other => self.apply(*other, &Tag { name: name.to_string(), kind: TagKind::Empty, attrs: Vec::new() }),
        }
    }
}

impl VerseReader {
    pub fn new(markup: Markup, greek: bool) -> VerseReader {
        VerseReader { markup, greek, para: false }
    }

    pub fn set_greek(&mut self, greek: bool) {
        self.greek = greek;
    }

    pub fn read(&mut self, raw: &str) -> Vec<Token> {
        let markup = self.markup;
        let mut pass = Pass {
            reader: self,
            tokens: Vec::new(),
            stack: Vec::new(),
            cur: String::new(),
            cur_flags: 0,
            cur_codes: Vec::new(),
            cur_solo: false,
            spaced: false,
            lead: String::new(),
        };
        if markup == Markup::Plain {
            pass.text(raw);
        } else {
            let mut rest = raw;
            while let Some(lt) = rest.find('<') {
                pass.text(&rest[..lt]);
                let Some(gt) = rest[lt..].find('>') else {
                    rest = &rest[lt + 1..];
                    continue;
                };
                let body = &rest[lt + 1..lt + gt];
                match markup {
                    Markup::Osis => pass.xml(body, &OSIS),
                    Markup::Thml => pass.xml(body, &THML),
                    Markup::Gbf => pass.gbf(body),
                    Markup::Plain => {}
                }
                rest = &rest[lt + gt + 1..];
            }
            pass.text(rest);
        }
        pass.flush();
        if !pass.lead.is_empty() {
            let lead = std::mem::take(&mut pass.lead);
            if let Some(last) = pass.tokens.last_mut() {
                last.post.push(' ');
                last.post.push_str(lead.trim_end());
            }
        }
        pass.tokens
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(markup: Markup, raw: &str) -> Vec<Token> {
        VerseReader::new(markup, false).read(raw)
    }

    fn shape(tokens: &[Token]) -> Vec<(String, String, String, Vec<String>, u32)> {
        tokens.iter().map(|t| (t.pre.clone(), t.word.clone(), t.post.clone(), t.strongs.clone(), t.flags)).collect()
    }

    fn words(tokens: &[Token]) -> Vec<&str> {
        tokens.iter().map(|t| t.word.as_str()).collect()
    }

    #[test]
    fn the_kjv_osis_verse_reads_as_the_shipped_corpus_does() {
        let raw = r#"<w lemma="strong:H07225">In the beginning</w> <w lemma="strong:H0430">God</w> <w lemma="strong:H0853 strong:H01254" morph="strongMorph:TH8804">created</w> <w lemma="strong:H08064">the heaven</w> <w lemma="strong:H0853">and</w> <w lemma="strong:H0776">the earth</w>."#;
        let t = read(Markup::Osis, raw);
        assert_eq!(words(&t), ["In", "the", "beginning", "God", "created", "the", "heaven", "and", "the", "earth"]);
        assert_eq!(t[2].strongs, ["H7225"]);
        assert!(t[0].strongs.is_empty() && t[1].strongs.is_empty());
        assert_eq!(t[4].strongs, ["H853", "H1254"]);
        assert_eq!(t[9].post, ".");
        assert_eq!(t[9].strongs, ["H776"]);
    }

    #[test]
    fn a_tag_around_no_word_gives_its_number_to_no_word() {
        let t = read(
            Markup::Osis,
            r#"<w lemma="strong:H430">God</w> <w lemma="strong:H853"></w><w lemma="strong:H1254">created</w>"#,
        );
        assert_eq!(t[0].strongs, ["H430"]);
        assert_eq!(t[1].strongs, ["H1254"]);
    }

    #[test]
    fn a_title_ends_where_its_tag_ends_even_with_no_space_after_it() {
        let t = read(
            Markup::Osis,
            r#"<title type="psalm">A Psalm of David.</title><divineName>Lord</divineName>, how are they increased"#,
        );
        assert_eq!(t[3].word, "David");
        assert!(t[3].flags & FLAG_TITLE != 0);
        assert_eq!((t[4].word.as_str(), t[4].post.as_str(), t[4].flags), ("LORD", ",", FLAG_DIVINE));
    }

    #[test]
    fn added_words_the_divine_name_notes_and_paragraphs_are_marked() {
        let raw = r#"<milestone marker="¶" type="x-p"/>And the <divineName>Lord</divineName> God <transChange type="added">was</transChange> there<note type="study">Heb. a note</note>, saith he."#;
        let t = read(Markup::Osis, raw);
        assert_eq!(words(&t), ["And", "the", "LORD", "God", "was", "there", "saith", "he"]);
        assert_eq!(t[0].flags, FLAG_PARA);
        assert_eq!(t[2].flags, FLAG_DIVINE);
        assert_eq!(t[4].flags, FLAG_ADDED);
        assert_eq!(t[5].post, ",");
        assert_eq!(t[7].post, ".");
    }

    #[test]
    fn a_psalm_title_is_kept_as_title_tokens_and_a_section_heading_is_dropped() {
        let raw = r#"<title type="psalm">A Psalm of David.</title><title>The Shepherd</title>The Lord is my shepherd."#;
        let t = read(Markup::Osis, raw);
        assert_eq!(words(&t), ["A", "Psalm", "of", "David", "The", "Lord", "is", "my", "shepherd"]);
        assert!(t[..4].iter().all(|x| x.flags & FLAG_TITLE != 0));
        assert!(t[4..].iter().all(|x| x.flags & FLAG_TITLE == 0));
        assert_eq!(t[3].post, ".");
    }

    #[test]
    fn a_paragraph_mark_at_the_end_of_a_verse_marks_the_next_verse() {
        let mut r = VerseReader::new(Markup::Osis, true);
        let first = r.read(r#"Jesus wept.<milestone type="x-p"/>"#);
        assert!(first.iter().all(|t| t.flags == 0));
        let second = r.read("Then said the Jews");
        assert_eq!(second[0].flags, FLAG_PARA);
        assert_eq!(second[1].flags, 0);
    }

    #[test]
    fn quotation_marks_come_from_the_marker_or_the_level() {
        let t = read(
            Markup::Osis,
            r#"He said, <q marker="«">Come</q> and <q level="1" sID="a"/>see<q level="1" eID="a"/>."#,
        );
        assert_eq!(shape(&t)[2].0, "«");
        assert_eq!(t[4].pre, "\u{201C}");
        assert_eq!(t[4].post, "\u{201D}.");
        let red = read(Markup::Osis, r#"<q who="Jesus" marker="">Follow me</q>."#);
        assert_eq!(red[0].pre, "");
        assert_eq!(red[1].post, ".");
    }

    #[test]
    fn thml_and_gbf_carry_strongs_numbers_on_the_word_before() {
        let t = read(
            Markup::Thml,
            r#"In the beginning<sync type="Strongs" value="H07225" /> God<sync type="Strongs" value="H430" /> <i>was</i><note>n</note>."#,
        );
        assert_eq!(words(&t), ["In", "the", "beginning", "God", "was"]);
        assert_eq!(t[2].strongs, ["H7225"]);
        assert_eq!(t[3].strongs, ["H430"]);
        assert_eq!(t[4].flags, FLAG_ADDED);
        assert_eq!(t[4].post, ".");
        let g = VerseReader::new(Markup::Gbf, true)
            .read("In the beginning<WG746> was<WG2258> <FI>the<Fi> Word<RF>a footnote<Rf>,<CM>");
        assert_eq!(words(&g), ["In", "the", "beginning", "was", "the", "Word"]);
        assert_eq!(g[2].strongs, ["G746"]);
        assert_eq!(g[3].strongs, ["G2258"]);
        assert_eq!(g[4].flags, FLAG_ADDED);
        assert_eq!(g[5].post, ",");
    }

    #[test]
    fn chinese_is_one_character_a_token_with_its_punctuation_behind_it() {
        let t = read(Markup::Plain, "起初，神创造天地。");
        assert_eq!(words(&t), ["起", "初", "神", "创", "造", "天", "地"]);
        assert_eq!(t[1].post, "，");
        assert_eq!(t[6].post, "。");
    }

    #[test]
    fn punctuation_standing_alone_joins_the_word_beside_it() {
        let t = read(Markup::Plain, "« Venez — dit-il — et voyez ! »");
        assert_eq!(words(&t), ["Venez", "dit-il", "et", "voyez"]);
        assert_eq!(t[0].pre, "« ");
        assert_eq!(t[0].post, " —");
        assert_eq!(t[3].post, " ! »");
    }

    #[test]
    fn hebrew_points_and_spanish_marks_stay_with_their_word() {
        let t = read(Markup::Plain, "בְּרֵאשִׁ֖ית בָּרָ֣א אֱלֹהִ֑ים׃ ¿Qué?");
        assert_eq!(words(&t), ["בְּרֵאשִׁ֖ית", "בָּרָ֣א", "אֱלֹהִ֑ים", "Qué"]);
        assert_eq!(t[2].post, "׃");
        assert_eq!((t[3].pre.as_str(), t[3].post.as_str()), ("¿", "?"));
    }

    #[test]
    fn entities_are_decoded_and_broken_markup_never_panics() {
        let t = read(Markup::Osis, "Tom &amp; Jerry&#8217;s &lt;house&gt; &unknown; <w lemma='strong:G25'>agape");
        assert_eq!(t[0].post, " &");
        assert_eq!(t[1].word, "Jerry\u{2019}s");
        assert_eq!(t.last().unwrap().word, "agape");
        for raw in ["<", "<<>>", "<w lemma=", "a < b", "&", "&#xZZ;", "</w></w>", "<note>unclosed"] {
            let _ = read(Markup::Osis, raw);
            let _ = read(Markup::Thml, raw);
            let _ = read(Markup::Gbf, raw);
        }
    }

    #[test]
    fn a_strongs_number_is_normalised_or_refused() {
        assert_eq!(strong_code("strong:H07225", false).as_deref(), Some("H7225"));
        assert_eq!(strong_code("G3588", false).as_deref(), Some("G3588"));
        assert_eq!(strong_code("0430", false).as_deref(), Some("H430"));
        assert_eq!(strong_code("25", true).as_deref(), Some("G25"));
        assert_eq!(strong_code("lemma.TR:αγαπη", true), None);
        assert_eq!(strong_code("H0", false), None);
    }

    #[test]
    fn the_markup_comes_from_the_conf() {
        assert_eq!(markup_of(&Conf::parse(b"[X]\nSourceType=OSIS\n")), Markup::Osis);
        assert_eq!(markup_of(&Conf::parse(b"[X]\nSourceType=ThML\n")), Markup::Thml);
        assert_eq!(markup_of(&Conf::parse(b"[X]\nSourceType=GBF\n")), Markup::Gbf);
        assert_eq!(markup_of(&Conf::parse(b"[X]\n")), Markup::Plain);
    }
}
