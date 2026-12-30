const SHVA: char = '\u{05B0}';
const HATAF_SEGOL: char = '\u{05B1}';
const HATAF_PATAH: char = '\u{05B2}';
const HATAF_QAMATS: char = '\u{05B3}';
const HIRIQ: char = '\u{05B4}';
const TSERE: char = '\u{05B5}';
const SEGOL: char = '\u{05B6}';
const PATAH: char = '\u{05B7}';
const QAMATS: char = '\u{05B8}';
const HOLAM: char = '\u{05B9}';
const HOLAM_FOR_VAV: char = '\u{05BA}';
const QUBUTS: char = '\u{05BB}';
const DAGESH: char = '\u{05BC}';
const SHIN_DOT: char = '\u{05C1}';
const SIN_DOT: char = '\u{05C2}';
const QAMATS_QATAN: char = '\u{05C7}';
const MAQQEF: char = '\u{05BE}';
const SOF_PASUQ: char = '\u{05C3}';

const VOWELS: [(char, &str); 13] = [
    (HATAF_SEGOL, "e"),
    (HATAF_PATAH, "a"),
    (HATAF_QAMATS, "o"),
    (HIRIQ, "ee"),
    (TSERE, "e"),
    (SEGOL, "e"),
    (PATAH, "a"),
    (QAMATS, "a"),
    (HOLAM, "o"),
    (HOLAM_FOR_VAV, "o"),
    (QUBUTS, "oo"),
    (QAMATS_QATAN, "o"),
    (SHVA, ""),
];

const CONSONANTS: [(char, &str, &str); 27] = [
    ('א', "", ""),
    ('ב', "v", "b"),
    ('ג', "g", "g"),
    ('ד', "d", "d"),
    ('ה', "h", "h"),
    ('ו', "v", "v"),
    ('ז', "z", "z"),
    ('ח', "kh", "kh"),
    ('ט', "t", "t"),
    ('י', "y", "y"),
    ('כ', "kh", "k"),
    ('ך', "kh", "k"),
    ('ל', "l", "l"),
    ('מ', "m", "m"),
    ('ם', "m", "m"),
    ('נ', "n", "n"),
    ('ן', "n", "n"),
    ('ס', "s", "s"),
    ('ע', "", ""),
    ('פ', "f", "p"),
    ('ף', "f", "p"),
    ('צ', "ts", "ts"),
    ('ץ', "ts", "ts"),
    ('ק', "k", "k"),
    ('ר', "r", "r"),
    ('ש', "sh", "sh"),
    ('ת', "t", "t"),
];

const GUTTURALS_THAT_TAKE_A_FURTIVE_PATAH: [char; 3] = ['ח', 'ע', 'ה'];
const OPEN_VOWELS: [char; 2] = [PATAH, QAMATS];
const YOD_RESTS_AFTER: [char; 3] = [HIRIQ, TSERE, SEGOL];
const THE_NAME: &str = "יהוה";
const THE_NAME_SAID: &str = "yehovah";
const THE_NAME_CODES: [&str; 2] = ["H3068", "H3069"];
const ALL_AS_POINTED: [(&str, &str); 2] = [("כָּל", "kol"), ("כָל", "khol")];

#[derive(Debug, Clone, Copy, PartialEq)]
struct Letter {
    base: char,
    vowel: Option<char>,
    second: Option<char>,
    dagesh: bool,
    sin: bool,
}

fn is_consonant(c: char) -> bool {
    CONSONANTS.iter().any(|(base, _, _)| *base == c)
}

fn letters(word: &str) -> Vec<Letter> {
    let mut out: Vec<Letter> = Vec::new();
    for c in word.chars() {
        if is_consonant(c) {
            out.push(Letter { base: c, vowel: None, second: None, dagesh: false, sin: false });
            continue;
        }
        let Some(last) = out.last_mut() else { continue };
        match c {
            DAGESH => last.dagesh = true,
            SIN_DOT => last.sin = true,
            SHIN_DOT => {}
            v if VOWELS.iter().any(|(mark, _)| *mark == v) => {
                if last.vowel.is_none() || last.vowel == Some(SHVA) {
                    last.vowel = Some(v);
                } else if v != SHVA && last.second.is_none() {
                    last.second = Some(v);
                }
            }
            _ => {}
        }
    }
    out
}

fn vowel_sound(mark: char) -> &'static str {
    VOWELS.iter().find(|(v, _)| *v == mark).map_or("", |(_, s)| *s)
}

fn sounded(l: &Letter) -> bool {
    l.vowel.is_some_and(|v| v != SHVA)
}

fn consonant_sound(l: &Letter) -> &'static str {
    if l.base == 'ש' {
        return if l.sin { "s" } else { "sh" };
    }
    CONSONANTS
        .iter()
        .find(|(base, _, _)| *base == l.base)
        .map_or("", |(_, soft, hard)| if l.dagesh { hard } else { soft })
}

fn silent_carrier(l: &Letter) -> bool {
    matches!(l.base, 'א' | 'ע')
}

fn push_vowel(out: &mut String, sound: &str, breaks: bool) {
    if sound.is_empty() {
        return;
    }
    if breaks && out.chars().last().is_some_and(|c| "aeiou".contains(c)) {
        out.push('\'');
    }
    out.push_str(sound);
}

fn say(ls: &[Letter]) -> String {
    let mut out = String::new();
    let last = ls.len().saturating_sub(1);
    let mut i = 0;
    while i < ls.len() {
        let l = &ls[i];
        let before = i.checked_sub(1).map(|p| &ls[p]);
        let after = ls.get(i + 1);
        if l.base == 'ו' && l.vowel.is_none() && l.dagesh && before.is_none_or(|p| !sounded(p)) {
            push_vowel(&mut out, "oo", false);
            i += 1;
            continue;
        }
        if l.base == 'ו' && matches!(l.vowel, Some(HOLAM)) && !l.dagesh && before.is_some_and(|p| !sounded(p)) {
            push_vowel(&mut out, "o", before.is_some_and(silent_carrier));
            i += 1;
            continue;
        }
        if l.base == 'י' && l.vowel.is_none() && !l.dagesh {
            if let Some(p) = before {
                if p.vowel.is_some_and(|v| YOD_RESTS_AFTER.contains(&v)) {
                    i += 1;
                    continue;
                }
                if i == last && sounded(p) {
                    out.push('i');
                    i += 1;
                    continue;
                }
                if i + 1 == last && after.is_some_and(|n| n.base == 'ו' && n.vowel.is_none()) {
                    i += 1;
                    continue;
                }
            }
        }
        if i == last && l.base == 'ה' && !l.dagesh && l.vowel.is_none() && i > 0 {
            i += 1;
            continue;
        }
        if l.base == 'א' && l.vowel.is_none() {
            i += 1;
            continue;
        }
        let furtive = i == last
            && i > 0
            && l.vowel == Some(PATAH)
            && GUTTURALS_THAT_TAKE_A_FURTIVE_PATAH.contains(&l.base)
            && (l.base != 'ה' || l.dagesh);
        if furtive {
            out.push('a');
            out.push_str(consonant_sound(l));
            i += 1;
            continue;
        }
        let hard_he = l.base == 'ה';
        let l_sound = if hard_he { "h" } else { consonant_sound(l) };
        out.push_str(l_sound);
        match l.vowel {
            Some(SHVA) => {
                let opens = i == 0;
                let second_of_two = before.is_some_and(|p| p.vowel == Some(SHVA)) && i != last;
                if (opens || second_of_two) && !silent_carrier(l) {
                    out.push('e');
                }
            }
            Some(v) => match l.second {
                Some(w) => {
                    let (open, close) = if OPEN_VOWELS.contains(&v) { (v, w) } else { (w, v) };
                    push_vowel(&mut out, vowel_sound(open), silent_carrier(l));
                    out.push('y');
                    out.push_str(vowel_sound(close));
                }
                None => push_vowel(&mut out, vowel_sound(v), silent_carrier(l)),
            },
            None => {}
        }
        i += 1;
    }
    out
}

pub fn romanise(word: &str) -> String {
    if let Some((_, said)) = ALL_AS_POINTED.iter().find(|(pointed, _)| *pointed == word) {
        return (*said).to_string();
    }
    let ls = letters(word);
    if ls.is_empty() {
        return word.to_string();
    }
    say(&ls)
}

fn romanise_name(word: &str) -> String {
    let ls = letters(word);
    let name = THE_NAME.chars().count();
    let bases: String = ls.iter().map(|l| l.base).collect();
    if ls.len() < name || !bases.ends_with(THE_NAME) {
        return romanise(word);
    }
    let prefix = &ls[..ls.len() - name];
    format!("{}{}", say(prefix), THE_NAME_SAID)
}

pub fn romanise_marks(text: &str) -> String {
    text.chars()
        .filter_map(|c| match c {
            MAQQEF => Some('-'),
            SOF_PASUQ => None,
            other => Some(other),
        })
        .collect()
}

pub fn romanise_token(t: &crate::corpus::Token) -> String {
    let word = if t.strongs.iter().any(|c| THE_NAME_CODES.contains(&c.as_str())) {
        romanise_name(&t.word)
    } else {
        romanise(&t.word)
    };
    format!("{}{}{}", romanise_marks(&t.pre), word, romanise_marks(&t.post))
}

pub struct AlphabetRow {
    pub letter: &'static str,
    pub name: &'static str,
    pub sound: &'static str,
}

pub const ALPHABET: [AlphabetRow; 22] = [
    AlphabetRow { letter: "א", name: "alef", sound: "guide.hebrew.sound.alef" },
    AlphabetRow { letter: "בּ ב", name: "bet", sound: "guide.hebrew.sound.bet" },
    AlphabetRow { letter: "ג", name: "geemel", sound: "guide.hebrew.sound.gimel" },
    AlphabetRow { letter: "ד", name: "dalet", sound: "guide.hebrew.sound.dalet" },
    AlphabetRow { letter: "ה", name: "he", sound: "guide.hebrew.sound.he" },
    AlphabetRow { letter: "ו", name: "vav", sound: "guide.hebrew.sound.vav" },
    AlphabetRow { letter: "ז", name: "zayeen", sound: "guide.hebrew.sound.zayin" },
    AlphabetRow { letter: "ח", name: "khet", sound: "guide.hebrew.sound.khet" },
    AlphabetRow { letter: "ט", name: "tet", sound: "guide.hebrew.sound.tet" },
    AlphabetRow { letter: "י", name: "yod", sound: "guide.hebrew.sound.yod" },
    AlphabetRow { letter: "כּ כ ך", name: "kaf", sound: "guide.hebrew.sound.kaf" },
    AlphabetRow { letter: "ל", name: "lamed", sound: "guide.hebrew.sound.lamed" },
    AlphabetRow { letter: "מ ם", name: "mem", sound: "guide.hebrew.sound.mem" },
    AlphabetRow { letter: "נ ן", name: "noon", sound: "guide.hebrew.sound.nun" },
    AlphabetRow { letter: "ס", name: "samekh", sound: "guide.hebrew.sound.samekh" },
    AlphabetRow { letter: "ע", name: "ayeen", sound: "guide.hebrew.sound.ayin" },
    AlphabetRow { letter: "פּ פ ף", name: "pe", sound: "guide.hebrew.sound.pe" },
    AlphabetRow { letter: "צ ץ", name: "tsadee", sound: "guide.hebrew.sound.tsadi" },
    AlphabetRow { letter: "ק", name: "kof", sound: "guide.hebrew.sound.qof" },
    AlphabetRow { letter: "ר", name: "resh", sound: "guide.hebrew.sound.resh" },
    AlphabetRow { letter: "שׁ שׂ", name: "sheen", sound: "guide.hebrew.sound.shin" },
    AlphabetRow { letter: "ת", name: "tav", sound: "guide.hebrew.sound.tav" },
];

pub const GUIDE_NOTES: [&str; 8] = [
    "guide.hebrew.direction",
    "guide.hebrew.vowels",
    "guide.hebrew.shva",
    "guide.hebrew.dot",
    "guide.hebrew.letters",
    "guide.hebrew.name",
    "guide.hebrew.lit",
    "guide.hebrew.alignment",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn said(verse: &str) -> String {
        verse.split(' ').map(romanise).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn a_verse_is_said_the_modern_way() {
        assert_eq!(said("בְּרֵאשִׁית בָּרָא אֱלֹהִים אֵת הַשָּׁמַיִם וְאֵת הָאָרֶץ"), "beresheet bara eloheem et hashamayeem ve'et ha'arets");
    }

    #[test]
    fn each_rule_has_its_word() {
        for (hebrew, latin) in [
            ("שָׁלוֹם", "shalom"),
            ("רוּחַ", "rooakh"),
            ("נֹחַ", "noakh"),
            ("תּוֹרָה", "tora"),
            ("יִשְׂרָאֵל", "yeesra'el"),
            ("דָּוִד", "daveed"),
            ("מֶלֶךְ", "melekh"),
            ("אָבִיו", "aveev"),
            ("בָּנָיו", "banav"),
            ("אֲדֹנָי", "adonai"),
            ("גּוֹי", "goi"),
            ("וּבָנִים", "oovaneem"),
            ("מִצְוָה", "meetsva"),
            ("כָּל", "kol"),
            ("שְׁמַע", "shema"),
            ("יִכְתְּבוּ", "yeekhtevoo"),
            ("עָוֺן", "avon"),
            ("צִיּוֹן", "tseeyon"),
            ("אֱלֹהַּ", "eloah"),
            ("יְרוּשָׁלִַם", "yerooshalayeem"),
        ] {
            assert_eq!(romanise(hebrew), latin, "{hebrew}");
        }
    }

    #[test]
    fn the_name_is_said_as_the_king_james_spells_it() {
        let token = |word: &str, code: &str| crate::corpus::Token {
            pre: String::new(),
            word: word.to_string(),
            post: String::new(),
            strongs: vec![code.to_string()],
            flags: 0,
        };
        assert_eq!(romanise_token(&token("יְהוָה", "H3068")), "yehovah");
        assert_eq!(romanise_token(&token("לַיהוָה", "H3068")), "layehovah");
        assert_eq!(romanise_token(&token("וַיהוָה", "H3068")), "vayehovah");
        assert_eq!(romanise_token(&token("יְהוִה", "H3069")), "yehovah");
    }

    #[test]
    fn a_joining_line_becomes_a_hyphen_and_the_verse_end_is_dropped() {
        let token = crate::corpus::Token {
            pre: String::new(),
            word: "עַל".to_string(),
            post: "־".to_string(),
            strongs: Vec::new(),
            flags: 0,
        };
        assert_eq!(romanise_token(&token), "al-");
        assert_eq!(romanise_marks("׃"), "");
    }

    #[test]
    fn every_word_of_the_shipped_text_is_said_in_latin_letters_alone() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/wlc.jsonl");
        let Ok(corpus) = crate::corpus::load_corpus(&path) else {
            return;
        };
        for verse in corpus.verses_iter() {
            for t in &verse.tokens {
                let latin = romanise_token(t);
                assert!(
                    !latin.is_empty(),
                    "{} {}:{} {} is said as nothing",
                    verse.book,
                    verse.chapter,
                    verse.verse,
                    t.word
                );
                assert!(
                    latin.chars().all(|c| c.is_ascii_lowercase() || c == '\'' || c == '-'),
                    "{} {}:{} {} is said as {latin}",
                    verse.book,
                    verse.chapter,
                    verse.verse,
                    t.word
                );
            }
        }
    }
}
