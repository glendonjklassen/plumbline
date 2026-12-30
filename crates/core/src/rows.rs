use crate::corpus::Token;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Row {
    Bible,
    Original,
    Roman,
}

pub const ROWS: [(Row, &str); 3] = [(Row::Bible, "bible"), (Row::Original, "greek"), (Row::Roman, "roman")];

impl Row {
    pub fn token(self) -> &'static str {
        ROWS.iter().find(|(row, _)| *row == self).map_or("", |(_, token)| *token)
    }

    pub fn parse(token: &str) -> Option<Row> {
        ROWS.iter().find(|(_, t)| *t == token).map(|(row, _)| *row)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RowSet {
    pub bible: bool,
    pub original: bool,
    pub roman: bool,
}

impl RowSet {
    pub const PLAIN: RowSet = RowSet { bible: true, original: false, roman: false };

    pub fn parse(tokens: &str) -> RowSet {
        let mut set = RowSet::PLAIN;
        for row in tokens.split(',').filter_map(|t| Row::parse(t.trim())) {
            match row {
                Row::Bible => set.bible = true,
                Row::Original => set.original = true,
                Row::Roman => set.roman = true,
            }
        }
        set
    }

    pub fn from_tokens<S: AsRef<str>>(tokens: &[S]) -> RowSet {
        RowSet::parse(&tokens.iter().map(AsRef::as_ref).collect::<Vec<_>>().join(","))
    }

    pub fn is_plain(self) -> bool {
        !self.original && !self.roman
    }

    pub fn tokens(self) -> Vec<&'static str> {
        ROWS.iter()
            .filter(|(row, _)| match row {
                Row::Bible => self.bible,
                Row::Original => self.original,
                Row::Roman => self.roman,
            })
            .map(|(_, token)| *token)
            .collect()
    }
}

pub const SMALLEST_ROW_PERCENT: u32 = 50;
pub const ROW_PERCENT_STEP: u32 = 5;
pub const FULL_ROW_PERCENT: u32 = 100;
pub const DEFAULT_ROW_PERCENT: u32 = 75;

pub fn row_percent(setting: u32) -> u32 {
    if setting == 0 {
        DEFAULT_ROW_PERCENT
    } else {
        setting.clamp(SMALLEST_ROW_PERCENT, FULL_ROW_PERCENT)
    }
}

pub fn row_scale(setting: u32) -> f32 {
    row_percent(setting) as f32 / FULL_ROW_PERCENT as f32
}

pub fn stored_row_percent(setting: u32) -> u32 {
    Some(row_percent(setting)).filter(|p| *p != DEFAULT_ROW_PERCENT).unwrap_or(0)
}

pub const FORMS: [(&str, &[&str]); 16] = [
    ("G1473", &["G1691", "G1698", "G1700", "G3165", "G3427", "G3450", "G2248", "G2249", "G2254", "G2257"]),
    ("G4771", &["G4571", "G4671", "G4675", "G5209", "G5210", "G5213", "G5216"]),
    (
        "G1510",
        &[
            "G1488", "G1498", "G1511", "G1526", "G2070", "G2071", "G2075", "G2076", "G2077", "G2252", "G2258", "G2277",
            "G2468", "G5600", "G5607",
        ],
    ),
    ("G3778", &["G5023", "G5025", "G5026", "G5124", "G5125", "G5126", "G5127", "G5128", "G5129", "G5130"]),
    ("G3004", &["G2036", "G2046", "G4483"]),
    ("G3708", &["G1492", "G3700"]),
    ("G2068", &["G5315"]),
    ("G2112", &["G2117"]),
    ("G3173", &["G3187", "G3185"]),
    ("G3398", &["G3397"]),
    ("G3403", &["G3415"]),
    ("G40", &["G39"]),
    ("G4057", &["G4056"]),
    ("G4240", &["G4236"]),
    ("G4302", &["G4280"]),
    ("G5225", &["G5224"]),
];

fn same_code(code: &str) -> &str {
    code
}

fn word_of(code: &str) -> &str {
    FORMS.iter().find(|(base, forms)| *base == code || forms.contains(&code)).map_or(code, |(base, _)| *base)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Part {
    #[default]
    Whole,
    Helper,
    Alone,
}

pub const PARTS: [(Part, Option<&str>); 3] =
    [(Part::Whole, None), (Part::Helper, Some("helper")), (Part::Alone, Some("alone"))];

impl Part {
    pub fn token(self) -> Option<&'static str> {
        PARTS.iter().find(|(part, _)| *part == self).and_then(|(_, token)| *token)
    }
}

pub const MARKERS: [&str; 2] = ["G3588", "H853"];

fn is_marker(token: &Token) -> bool {
    token.strongs.iter().any(|code| MARKERS.contains(&code.as_str()))
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Pairing {
    pub of_bible: Vec<Vec<u16>>,
    pub of_original: Vec<Vec<u16>>,
    pub bible_parts: Vec<Part>,
    pub original_parts: Vec<Part>,
}

impl Pairing {
    pub fn part_of_bible(&self, bible_token: usize) -> Part {
        self.bible_parts.get(bible_token).copied().unwrap_or_default()
    }

    pub fn part_of_original(&self, original_token: usize, original: &[Token]) -> Part {
        let Some(part) = self.original_parts.get(original_token).copied() else {
            return Part::Whole;
        };
        let helped = |n: &u16| original.get(*n as usize - 1).is_some_and(|t| !is_marker(t));
        let marks = part == Part::Whole
            && original.get(original_token).is_some_and(is_marker)
            && self.group(original_token).iter().any(helped);
        if marks {
            Part::Helper
        } else {
            part
        }
    }

    pub fn group(&self, original_token: usize) -> Vec<u16> {
        match self.of_original.get(original_token) {
            Some(group) if !group.is_empty() => group.clone(),
            _ => vec![original_token as u16 + 1],
        }
    }

    pub fn partners(&self, bible_token: usize) -> &[u16] {
        self.of_bible.get(bible_token).map_or(&[], Vec::as_slice)
    }
}

struct Run {
    tokens: Vec<usize>,
}

fn runs_of(bible: &[Token], free: &[bool], carries: impl Fn(&Token) -> bool) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    let mut last: Option<usize> = None;
    for (i, t) in bible.iter().enumerate() {
        if !free[i] || !carries(t) {
            continue;
        }
        match (last, runs.last_mut()) {
            (Some(prev), Some(run)) if prev + 1 == i => run.tokens.push(i),
            _ => runs.push(Run { tokens: vec![i] }),
        }
        last = Some(i);
    }
    runs
}

fn merge_to(mut runs: Vec<Run>, want: usize) -> Vec<Run> {
    while runs.len() > want {
        let mut best = 0;
        let mut best_gap = usize::MAX;
        for k in 0..runs.len() - 1 {
            let end = *runs[k].tokens.last().unwrap_or(&0);
            let start = *runs[k + 1].tokens.first().unwrap_or(&0);
            let gap = start.saturating_sub(end);
            if gap < best_gap {
                best_gap = gap;
                best = k;
            }
        }
        let next = runs.remove(best + 1);
        runs[best].tokens.extend(next.tokens);
    }
    runs
}

fn pass(
    original: &[Token],
    bible: &[Token],
    taken: &mut [bool],
    out: &mut [Vec<u16>],
    key: fn(&str) -> &str,
    whole_words: bool,
) {
    let open: Vec<&Token> = original.iter().enumerate().filter(|(g, _)| !taken[*g]).map(|(_, t)| t).collect();
    let forms = open.iter().flat_map(|t| t.strongs.iter().skip(1)).filter(|_| !whole_words);
    let lemmas = open.iter().filter_map(|t| t.strongs.first());
    let mut keys: Vec<&str> = Vec::new();
    for code in forms.chain(lemmas) {
        let k = key(code);
        if !keys.contains(&k) {
            keys.push(k);
        }
    }
    for k in keys {
        let free: Vec<bool> = out.iter().map(|partners| !whole_words || partners.is_empty()).collect();
        let carries = |t: &Token| t.strongs.iter().any(|c| key(c) == k);
        let words: Vec<usize> = (0..original.len()).filter(|g| !taken[*g] && carries(&original[*g])).collect();
        if words.is_empty() {
            continue;
        }
        let runs = merge_to(runs_of(bible, &free, carries), words.len());
        for (run, g) in runs.iter().zip(&words) {
            taken[*g] = true;
            for b in &run.tokens {
                out[*b].push(*g as u16 + 1);
            }
        }
    }
}

pub fn pair(original: &[Token], bible: &[Token]) -> Pairing {
    let mut out: Vec<Vec<u16>> = vec![Vec::new(); bible.len()];
    let mut taken = vec![false; original.len()];
    pass(original, bible, &mut taken, &mut out, same_code, false);
    pass(original, bible, &mut taken, &mut out, word_of, true);
    for partners in &mut out {
        partners.sort_unstable();
        partners.dedup();
    }
    Pairing { of_bible: out, of_original: Vec::new(), ..Pairing::default() }
}

pub fn is_tagged(tokens: &[Token]) -> bool {
    tokens.iter().any(|t| !t.strongs.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_with_no_size_chosen_is_three_quarters_and_a_chosen_size_is_held_to_its_bounds() {
        assert_eq!(row_scale(0), 0.75);
        assert_eq!(row_scale(100), 1.0);
        assert_eq!(row_percent(20), SMALLEST_ROW_PERCENT);
        assert_eq!(row_percent(400), FULL_ROW_PERCENT);
        assert_eq!(stored_row_percent(75), 0, "the default is the absent key");
        assert_eq!(stored_row_percent(100), 100, "full size is a choice and is kept");
        assert_eq!(stored_row_percent(0), 0);
    }

    fn tok(word: &str, codes: &[&str]) -> Token {
        Token {
            pre: String::new(),
            word: word.into(),
            post: String::new(),
            strongs: codes.iter().map(|c| c.to_string()).collect(),
            flags: 0,
        }
    }

    #[test]
    fn rows_parse_from_their_tokens_and_fall_back_to_the_bible_alone() {
        assert_eq!(RowSet::parse(""), RowSet::PLAIN);
        assert_eq!(RowSet::parse("bible"), RowSet::PLAIN);
        assert_eq!(RowSet::parse("nonsense"), RowSet::PLAIN);
        let all = RowSet::parse("greek,roman,bible");
        assert_eq!(all, RowSet { bible: true, original: true, roman: true });
        assert_eq!(all.tokens(), ["bible", "greek", "roman"]);
        let alone = RowSet::parse("greek");
        assert_eq!(alone, RowSet { bible: true, original: true, roman: false });
        assert_eq!(alone.tokens(), ["bible", "greek"]);
        assert_eq!(RowSet::from_tokens(&["roman", "bible"]), RowSet { bible: true, original: false, roman: true });
    }

    #[test]
    fn a_word_finds_its_partner_whatever_the_order() {
        let greek = [
            tok("Οὕτω", &["G3779"]),
            tok("γὰρ", &["G1063"]),
            tok("ἠγάπησεν", &["G25"]),
            tok("ὁ", &["G3588"]),
            tok("Θεὸς", &["G2316"]),
            tok("τὸν", &["G3588"]),
            tok("κόσμον", &["G2889"]),
        ];
        let english = [
            tok("For", &["G1063"]),
            tok("God", &["G2316"]),
            tok("so", &["G3779"]),
            tok("loved", &["G25"]),
            tok("the", &["G2889"]),
            tok("world", &["G2889"]),
        ];
        let p = pair(&greek, &english);
        assert_eq!(p.of_bible, [vec![2], vec![5], vec![1], vec![3], vec![7], vec![7]]);
    }

    #[test]
    fn a_word_said_twice_pairs_in_order_and_a_split_phrase_stays_one_word() {
        let greek = [tok("Ἰσαάκ", &["G2464"]), tok("Ἰσαὰκ", &["G2464"]), tok("ἀπόληται", &["G622"])];
        let english = [
            tok("Isaac", &["G2464"]),
            tok("and", &[]),
            tok("Isaac", &["G2464"]),
            tok("should", &["G622"]),
            tok("not", &["G3361"]),
            tok("perish", &["G622"]),
        ];
        let p = pair(&greek, &english);
        assert_eq!(p.of_bible, [vec![1], vec![], vec![2], vec![3], vec![], vec![3]]);
    }

    #[test]
    fn a_form_number_finds_the_word_it_is_a_form_of() {
        let greek = [tok("εἶπεν", &["G3004"]), tok("μου", &["G1473", "G3450"]), tok("με", &["G1473", "G3165"])];
        let english = [tok("me", &["G3165"]), tok("said", &["G2036"]), tok("my", &["G3450"])];
        let p = pair(&greek, &english);
        assert_eq!(p.of_bible, [vec![3], vec![1], vec![2]]);
    }

    #[test]
    fn an_untagged_bible_pairs_nothing() {
        let greek = [tok("Θεὸς", &["G2316"])];
        let plain = [tok("Dieu", &[])];
        assert!(!is_tagged(&plain));
        assert_eq!(pair(&greek, &plain).of_bible, [Vec::<u16>::new()]);
    }

    #[test]
    fn the_shipped_revelation_8_11_pairs_each_word_with_its_own_greek_word() {
        use crate::corpus::load_corpus;
        use crate::reference::VRef;
        let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (Ok(kjv), Ok(greek)) =
            (load_corpus(repo.join("data/kjv.jsonl")), load_corpus(repo.join("data/tr1894.jsonl")))
        else {
            println!("no data pack; skipping");
            return;
        };
        let at = VRef::new("Rev", 8, 11);
        let bible = &kjv.verse(&at).unwrap().tokens;
        let original = &greek.verse(&at).unwrap().tokens;
        let pairing = pair(original, bible);
        let partner = |nth: usize, word: &str| -> Vec<&str> {
            let (i, _) = bible.iter().enumerate().filter(|(_, t)| t.word == word).nth(nth).unwrap();
            pairing.partners(i).iter().map(|g| original[*g as usize - 1].word.as_str()).collect()
        };
        assert_eq!(partner(0, "Wormwood"), ["Ἄψινθος"]);
        assert_eq!(partner(0, "wormwood"), ["ἄψινθον"]);
        assert_eq!(partner(0, "waters"), ["ὑδάτων"]);
        assert_eq!(partner(1, "waters"), ["ὑδάτων"]);
        assert_eq!(partner(0, "many"), ["πολλοὶ"]);
        assert_eq!(partner(0, "men"), ["ἀνθρώπων"]);
        assert_eq!(partner(0, "died"), ["ἀπέθανον"]);
        assert_eq!(partner(0, "bitter"), ["ἐπικράνθησαν"]);
        assert_ne!(pairing.partners(15), pairing.partners(24), "each mention of the waters has its own Greek word");
    }
}
