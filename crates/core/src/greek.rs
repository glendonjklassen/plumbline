#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Letter {
    pub base: char,
    pub upper: bool,
    pub accent: bool,
    pub diaeresis: bool,
    pub breathing: bool,
}

const PLAIN: Letter = Letter { base: ' ', upper: false, accent: false, diaeresis: false, breathing: false };

const BREATHED_ROWS: [(u32, char); 10] = [
    (0x1f00, 'α'),
    (0x1f10, 'ε'),
    (0x1f20, 'η'),
    (0x1f30, 'ι'),
    (0x1f40, 'ο'),
    (0x1f50, 'υ'),
    (0x1f60, 'ω'),
    (0x1f80, 'α'),
    (0x1f90, 'η'),
    (0x1fa0, 'ω'),
];

const ACCENTED_PAIRS: [char; 7] = ['α', 'ε', 'η', 'ι', 'ο', 'υ', 'ω'];

const MARKED: &[(char, char, bool, bool, bool)] = &[
    ('\u{0386}', 'α', true, true, false),
    ('\u{0388}', 'ε', true, true, false),
    ('\u{0389}', 'η', true, true, false),
    ('\u{038a}', 'ι', true, true, false),
    ('\u{038c}', 'ο', true, true, false),
    ('\u{038e}', 'υ', true, true, false),
    ('\u{038f}', 'ω', true, true, false),
    ('\u{0390}', 'ι', false, true, true),
    ('\u{03aa}', 'ι', true, false, true),
    ('\u{03ab}', 'υ', true, false, true),
    ('\u{03ac}', 'α', false, true, false),
    ('\u{03ad}', 'ε', false, true, false),
    ('\u{03ae}', 'η', false, true, false),
    ('\u{03af}', 'ι', false, true, false),
    ('\u{03b0}', 'υ', false, true, true),
    ('\u{03c2}', 'σ', false, false, false),
    ('\u{03ca}', 'ι', false, false, true),
    ('\u{03cb}', 'υ', false, false, true),
    ('\u{03cc}', 'ο', false, true, false),
    ('\u{03cd}', 'υ', false, true, false),
    ('\u{03ce}', 'ω', false, true, false),
    ('\u{1fb0}', 'α', false, false, false),
    ('\u{1fb1}', 'α', false, false, false),
    ('\u{1fb2}', 'α', false, true, false),
    ('\u{1fb3}', 'α', false, false, false),
    ('\u{1fb4}', 'α', false, true, false),
    ('\u{1fb6}', 'α', false, true, false),
    ('\u{1fb7}', 'α', false, true, false),
    ('\u{1fb8}', 'α', true, false, false),
    ('\u{1fb9}', 'α', true, false, false),
    ('\u{1fba}', 'α', true, true, false),
    ('\u{1fbb}', 'α', true, true, false),
    ('\u{1fbc}', 'α', true, false, false),
    ('\u{1fc2}', 'η', false, true, false),
    ('\u{1fc3}', 'η', false, false, false),
    ('\u{1fc4}', 'η', false, true, false),
    ('\u{1fc6}', 'η', false, true, false),
    ('\u{1fc7}', 'η', false, true, false),
    ('\u{1fc8}', 'ε', true, true, false),
    ('\u{1fc9}', 'ε', true, true, false),
    ('\u{1fca}', 'η', true, true, false),
    ('\u{1fcb}', 'η', true, true, false),
    ('\u{1fcc}', 'η', true, false, false),
    ('\u{1fd0}', 'ι', false, false, false),
    ('\u{1fd1}', 'ι', false, false, false),
    ('\u{1fd2}', 'ι', false, true, true),
    ('\u{1fd3}', 'ι', false, true, true),
    ('\u{1fd6}', 'ι', false, true, false),
    ('\u{1fd7}', 'ι', false, true, true),
    ('\u{1fd8}', 'ι', true, false, false),
    ('\u{1fd9}', 'ι', true, false, false),
    ('\u{1fda}', 'ι', true, true, false),
    ('\u{1fdb}', 'ι', true, true, false),
    ('\u{1fe0}', 'υ', false, false, false),
    ('\u{1fe1}', 'υ', false, false, false),
    ('\u{1fe2}', 'υ', false, true, true),
    ('\u{1fe3}', 'υ', false, true, true),
    ('\u{1fe4}', 'ρ', false, false, false),
    ('\u{1fe5}', 'ρ', false, false, false),
    ('\u{1fe6}', 'υ', false, true, false),
    ('\u{1fe7}', 'υ', false, true, true),
    ('\u{1fe8}', 'υ', true, false, false),
    ('\u{1fe9}', 'υ', true, false, false),
    ('\u{1fea}', 'υ', true, true, false),
    ('\u{1feb}', 'υ', true, true, false),
    ('\u{1fec}', 'ρ', true, false, false),
    ('\u{1ff2}', 'ω', false, true, false),
    ('\u{1ff3}', 'ω', false, false, false),
    ('\u{1ff4}', 'ω', false, true, false),
    ('\u{1ff6}', 'ω', false, true, false),
    ('\u{1ff7}', 'ω', false, true, false),
    ('\u{1ff8}', 'ο', true, true, false),
    ('\u{1ff9}', 'ο', true, true, false),
    ('\u{1ffa}', 'ω', true, true, false),
    ('\u{1ffb}', 'ω', true, true, false),
    ('\u{1ffc}', 'ω', true, false, false),
];

pub fn letter(c: char) -> Option<Letter> {
    let n = c as u32;
    if ('α'..='ω').contains(&c) && c != 'ς' {
        return Some(Letter { base: c, ..PLAIN });
    }
    if ('Α'..='Ω').contains(&c) && n != 0x03a2 {
        return Some(Letter { base: char::from_u32(n + 0x20)?, upper: true, ..PLAIN });
    }
    if let Ok(i) = MARKED.binary_search_by_key(&c, |row| row.0) {
        let (_, base, upper, accent, diaeresis) = MARKED[i];
        return Some(Letter { base, upper, accent, diaeresis, breathing: false });
    }
    if (0x1f70..=0x1f7d).contains(&n) {
        return Some(Letter { base: ACCENTED_PAIRS[((n - 0x1f70) / 2) as usize], accent: true, ..PLAIN });
    }
    let row = BREATHED_ROWS.iter().find(|(start, _)| (*start..*start + 16).contains(&n))?;
    let low = n - row.0;
    char::from_u32(n).filter(|c| c.is_alphabetic())?;
    Some(Letter { base: row.1, upper: low >= 8, accent: low % 8 >= 2, diaeresis: false, breathing: true })
}

const ELISION: [char; 4] = ['\u{1fbf}', '\u{1fbd}', '\u{2019}', '\u{02bc}'];

const VOWELS: [(char, &str); 7] =
    [('α', "a"), ('ε', "e"), ('η', "ee"), ('ι', "ee"), ('ο', "o"), ('υ', "ee"), ('ω', "o")];

const VOWEL_PAIRS: [(char, char, &str, bool); 8] = [
    ('α', 'ι', "e", false),
    ('ε', 'ι', "ee", false),
    ('ο', 'ι', "ee", false),
    ('υ', 'ι', "ee", false),
    ('ο', 'υ', "oo", false),
    ('α', 'υ', "a", true),
    ('ε', 'υ', "e", true),
    ('η', 'υ', "ee", true),
];

const CONSONANTS: [(char, &str); 15] = [
    ('β', "v"),
    ('δ', "th"),
    ('ζ', "z"),
    ('θ', "th"),
    ('κ', "k"),
    ('λ', "l"),
    ('μ', "m"),
    ('ν', "n"),
    ('ξ', "x"),
    ('π', "p"),
    ('ρ', "r"),
    ('τ', "t"),
    ('φ', "f"),
    ('χ', "kh"),
    ('ψ', "ps"),
];

const VOICELESS: [char; 9] = ['θ', 'κ', 'ξ', 'π', 'σ', 'τ', 'φ', 'χ', 'ψ'];
const VOICING: [char; 4] = ['β', 'γ', 'δ', 'μ'];
const FRONT: [char; 4] = ['ε', 'η', 'ι', 'υ'];

const STRESSED: [(char, char); 5] = [('a', 'á'), ('e', 'é'), ('i', 'í'), ('o', 'ó'), ('u', 'ú')];

fn vowel(base: char) -> Option<&'static str> {
    VOWELS.iter().find(|(v, _)| *v == base).map(|(_, s)| *s)
}

fn pair(first: &Letter, second: Option<&Letter>) -> Option<(&'static str, bool)> {
    let second = second?;
    if first.accent || first.breathing || second.diaeresis {
        return None;
    }
    VOWEL_PAIRS.iter().find(|(a, b, _, _)| *a == first.base && *b == second.base).map(|(_, _, s, glide)| (*s, *glide))
}

fn stress(sound: &str) -> String {
    let mut out: Vec<char> = sound.chars().collect();
    let marked = out.iter_mut().find_map(|c| STRESSED.iter().find(|(plain, _)| plain == c).map(|(_, m)| (c, *m)));
    if let Some((c, m)) = marked {
        *c = m;
    }
    out.into_iter().collect()
}

struct Sound {
    text: String,
    vowel: bool,
    stressed: bool,
    tail: &'static str,
}

fn sounds(letters: &[Option<Letter>], raw: &[char]) -> Vec<Sound> {
    let at = |i: usize| letters.get(i).and_then(|l| l.as_ref());
    let base_at = |i: usize| at(i).map(|l| l.base);
    let front_at = |i: usize| match at(i) {
        Some(l) if FRONT.contains(&l.base) => true,
        Some(l) => pair(l, at(i + 1)).is_some_and(|(s, _)| s == "e" || s == "ee"),
        None => false,
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < letters.len() {
        let Some(l) = letters[i] else {
            let c = raw[i];
            let text = if ELISION.contains(&c) { "'".to_string() } else { c.to_string() };
            out.push(Sound { text, vowel: false, stressed: false, tail: "" });
            i += 1;
            continue;
        };
        if let Some(single) = vowel(l.base) {
            if let Some((sound, glide)) = pair(&l, at(i + 1)) {
                let stressed = at(i + 1).is_some_and(|n| n.accent);
                let tail = match (glide, base_at(i + 2)) {
                    (false, _) => "",
                    (true, None) => "f",
                    (true, Some(next)) if VOICELESS.contains(&next) => "f",
                    (true, Some(_)) => "v",
                };
                out.push(Sound { text: sound.to_string(), vowel: true, stressed, tail });
                i += 2;
                continue;
            }
            out.push(Sound { text: single.to_string(), vowel: true, stressed: l.accent, tail: "" });
            i += 1;
            continue;
        }
        let next = base_at(i + 1);
        let start = i == 0;
        let (text, used) = match (l.base, next) {
            ('γ', Some('γ')) => ("ng", 2),
            ('γ', Some('κ')) if start => ("g", 2),
            ('γ', Some('κ')) => ("ng", 2),
            ('γ', Some('ξ' | 'χ')) => ("n", 1),
            ('γ', _) if front_at(i + 1) => ("y", 1),
            ('γ', _) => ("g", 1),
            ('μ', Some('π')) if start => ("b", 2),
            ('μ', Some('π')) => ("mb", 2),
            ('ν', Some('τ')) if start => ("d", 2),
            ('ν', Some('τ')) => ("nd", 2),
            ('σ', Some(n)) if VOICING.contains(&n) => ("z", 1),
            ('σ', _) => ("s", 1),
            (base, _) => (CONSONANTS.iter().find(|(c, _)| *c == base).map_or("", |(_, s)| *s), 1),
        };
        out.push(Sound { text: text.to_string(), vowel: false, stressed: false, tail: "" });
        i += used;
    }
    out
}

pub fn romanise(word: &str) -> String {
    let raw: Vec<char> = word.chars().collect();
    let letters: Vec<Option<Letter>> = raw.iter().map(|c| letter(*c)).collect();
    if letters.iter().all(Option::is_none) {
        return word.to_string();
    }
    let parts = sounds(&letters, &raw);
    let syllables = parts.iter().filter(|s| s.vowel).count();
    let mut out = String::new();
    for s in &parts {
        if s.vowel && s.stressed && syllables > 1 {
            out.push_str(&stress(&s.text));
        } else {
            out.push_str(&s.text);
        }
        out.push_str(s.tail);
    }
    if letters.iter().flatten().next().is_some_and(|l| l.upper) {
        let mut chars = out.chars();
        if let Some(first) = chars.next() {
            out = first.to_uppercase().chain(chars).collect();
        }
    }
    out
}

const MARKS: [(char, char); 2] = [(';', '?'), ('·', ';')];

pub fn romanise_marks(text: &str) -> String {
    text.chars().map(|c| MARKS.iter().find(|(greek, _)| *greek == c).map_or(c, |(_, latin)| *latin)).collect()
}

pub fn romanise_token(t: &crate::corpus::Token) -> String {
    format!("{}{}{}", romanise_marks(&t.pre), romanise(&t.word), romanise_marks(&t.post))
}

pub struct AlphabetRow {
    pub upper: char,
    pub lower: &'static str,
    pub name: &'static str,
    pub sound: &'static str,
}

pub const ALPHABET: [AlphabetRow; 24] = [
    AlphabetRow { upper: 'Α', lower: "α", name: "ἄλφα", sound: "guide.greek.sound.alpha" },
    AlphabetRow { upper: 'Β', lower: "β", name: "βῆτα", sound: "guide.greek.sound.beta" },
    AlphabetRow { upper: 'Γ', lower: "γ", name: "γάμμα", sound: "guide.greek.sound.gamma" },
    AlphabetRow { upper: 'Δ', lower: "δ", name: "δέλτα", sound: "guide.greek.sound.delta" },
    AlphabetRow { upper: 'Ε', lower: "ε", name: "ἔψιλον", sound: "guide.greek.sound.epsilon" },
    AlphabetRow { upper: 'Ζ', lower: "ζ", name: "ζῆτα", sound: "guide.greek.sound.zeta" },
    AlphabetRow { upper: 'Η', lower: "η", name: "ἦτα", sound: "guide.greek.sound.eta" },
    AlphabetRow { upper: 'Θ', lower: "θ", name: "θῆτα", sound: "guide.greek.sound.theta" },
    AlphabetRow { upper: 'Ι', lower: "ι", name: "ἰῶτα", sound: "guide.greek.sound.iota" },
    AlphabetRow { upper: 'Κ', lower: "κ", name: "κάππα", sound: "guide.greek.sound.kappa" },
    AlphabetRow { upper: 'Λ', lower: "λ", name: "λάμδα", sound: "guide.greek.sound.lambda" },
    AlphabetRow { upper: 'Μ', lower: "μ", name: "μῦ", sound: "guide.greek.sound.mu" },
    AlphabetRow { upper: 'Ν', lower: "ν", name: "νῦ", sound: "guide.greek.sound.nu" },
    AlphabetRow { upper: 'Ξ', lower: "ξ", name: "ξῖ", sound: "guide.greek.sound.xi" },
    AlphabetRow { upper: 'Ο', lower: "ο", name: "ὄμικρον", sound: "guide.greek.sound.omicron" },
    AlphabetRow { upper: 'Π', lower: "π", name: "πῖ", sound: "guide.greek.sound.pi" },
    AlphabetRow { upper: 'Ρ', lower: "ρ", name: "ῥῶ", sound: "guide.greek.sound.rho" },
    AlphabetRow { upper: 'Σ', lower: "σ ς", name: "σίγμα", sound: "guide.greek.sound.sigma" },
    AlphabetRow { upper: 'Τ', lower: "τ", name: "ταῦ", sound: "guide.greek.sound.tau" },
    AlphabetRow { upper: 'Υ', lower: "υ", name: "ὔψιλον", sound: "guide.greek.sound.upsilon" },
    AlphabetRow { upper: 'Φ', lower: "φ", name: "φῖ", sound: "guide.greek.sound.phi" },
    AlphabetRow { upper: 'Χ', lower: "χ", name: "χῖ", sound: "guide.greek.sound.chi" },
    AlphabetRow { upper: 'Ψ', lower: "ψ", name: "ψῖ", sound: "guide.greek.sound.psi" },
    AlphabetRow { upper: 'Ω', lower: "ω", name: "ὠμέγα", sound: "guide.greek.sound.omega" },
];

pub const GUIDE_NOTES: [&str; 8] = [
    "guide.greek.vowels",
    "guide.greek.pairs",
    "guide.greek.glides",
    "guide.greek.clusters",
    "guide.greek.marks",
    "guide.greek.stops",
    "guide.greek.lit",
    "guide.greek.alignment",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_verse_is_said_the_modern_way() {
        let said: Vec<String> = "Οὕτω γὰρ ἠγάπησεν ὁ Θεὸς τὸν κόσμον".split(' ').map(romanise).collect();
        assert_eq!(said.join(" "), "Óoto gar eegápeesen o Theós ton kózmon");
    }

    #[test]
    fn each_rule_has_its_word() {
        for (greek, said) in [
            ("υἱὸν", "eeón"),
            ("αὐτοῦ", "aftóo"),
            ("εὐαγγέλιον", "evangéleeon"),
            ("πιστεύων", "peestévon"),
            ("Ἰησοῦς", "Eeeesóos"),
            ("Χριστοῦ", "Khreestóo"),
            ("ἄγγελος", "ángelos"),
            ("γένεσις", "yénesees"),
            ("ἐγώ", "egó"),
            ("καὶ", "ke"),
            ("εἰς", "ees"),
            ("πέντε", "pénde"),
            ("λαμπάς", "lambás"),
            ("Δαβίδ", "Thavéeth"),
            ("ζωὴν", "zoéen"),
            ("ψυχή", "pseekhée"),
            ("ἀλλ᾿", "all'"),
            ("ᾅδης", "áthees"),
            ("πραΰς", "praées"),
            ("ῥῆμα", "réema"),
            ("ἐλέγχω", "elénkho"),
            ("Εὔα", "Éva"),
        ] {
            assert_eq!(romanise(greek), said, "{greek}");
        }
    }

    #[test]
    fn the_alphabet_names_itself() {
        let names: Vec<String> = ALPHABET.iter().map(|row| romanise(row.name)).collect();
        assert_eq!(
            names,
            [
                "álfa",
                "véeta",
                "gámma",
                "thélta",
                "épseelon",
                "zéeta",
                "éeta",
                "théeta",
                "eeóta",
                "káppa",
                "lámtha",
                "mee",
                "nee",
                "xee",
                "ómeekron",
                "pee",
                "ro",
                "séegma",
                "taf",
                "éepseelon",
                "fee",
                "khee",
                "psee",
                "oméga",
            ]
        );
    }

    #[test]
    fn greek_stops_become_latin_ones() {
        assert_eq!(romanise_marks(";"), "?");
        assert_eq!(romanise_marks("·"), ";");
        assert_eq!(romanise_marks(","), ",");
    }

    #[test]
    fn every_letter_of_the_shipped_text_is_read() {
        let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let Ok(c) = crate::corpus::load_corpus(repo.join("data/tr1894.jsonl")) else {
            println!("no data pack; skipping");
            return;
        };
        let mut unread = std::collections::BTreeSet::new();
        for v in c.verses_iter() {
            for t in &v.tokens {
                for ch in t.word.chars() {
                    let numeral = matches!(ch, '\u{0374}' | '\u{0384}' | '\u{03db}');
                    if letter(ch).is_none() && !ELISION.contains(&ch) && !numeral {
                        unread.insert(ch);
                    }
                }
                let said = romanise(&t.word);
                assert!(!said.is_empty(), "{} says nothing", t.word);
            }
        }
        assert!(unread.is_empty(), "letters the table does not read: {unread:?}");
    }
}
