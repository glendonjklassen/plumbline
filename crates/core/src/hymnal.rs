use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::Error;

pub const FORMAT: &str = "hymnal-v2";
pub const FORMAT_KEYED: &str = "hymnal-v1";

#[derive(Debug, Clone, Deserialize)]
pub struct HymnText {
    #[serde(default)]
    pub lang: String,
    pub title: String,
    pub author: String,
    #[serde(default)]
    pub translator: Option<String>,
    #[serde(default)]
    pub year: Option<u32>,
    pub stanzas: Vec<String>,
    #[serde(default)]
    pub chorus: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Hymn {
    pub id: String,
    pub number: u32,
    pub tune: String,
    pub meter: String,
    pub key: String,
    #[serde(deserialize_with = "texts_listed_or_keyed")]
    pub texts: Vec<HymnText>,
}

impl Hymn {
    pub fn text(&self, lang: &str) -> Option<&HymnText> {
        self.texts.iter().find(|t| t.lang == lang)
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum TextsOnFile {
    Listed(Vec<HymnText>),
    Keyed(BTreeMap<String, HymnText>),
}

fn texts_listed_or_keyed<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<HymnText>, D::Error> {
    Ok(match TextsOnFile::deserialize(d)? {
        TextsOnFile::Listed(texts) => texts,
        TextsOnFile::Keyed(by_lang) => by_lang.into_iter().map(|(lang, text)| HymnText { lang, ..text }).collect(),
    })
}

#[derive(Deserialize)]
struct HymnalDoc {
    format: String,
    hymns: Vec<Hymn>,
}

#[derive(Debug, Clone, Default)]
pub struct Hymnal {
    pub hymns: Vec<Hymn>,
}

impl Hymnal {
    pub fn get(&self, id: &str) -> Option<&Hymn> {
        self.hymns.iter().find(|h| h.id == id)
    }
}

pub fn load(path: impl AsRef<Path>) -> Result<Hymnal, Error> {
    let path = path.as_ref();
    match std::fs::read_to_string(path) {
        Ok(raw) => from_str(&raw),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Hymnal::default()),
        Err(e) => Err(Error::Io { path: path.display().to_string(), source: e }),
    }
}

pub fn from_str(raw: &str) -> Result<Hymnal, Error> {
    let doc: HymnalDoc = serde_json::from_str(raw).map_err(|e| Error::Parse(format!("hymnal: {e}")))?;
    if doc.format != FORMAT && doc.format != FORMAT_KEYED {
        return Err(Error::Parse(format!("hymnal: format {:?}, expected {FORMAT:?}", doc.format)));
    }
    let mut hymns = doc.hymns;
    hymns.sort_by_key(|h| h.number);
    Ok(Hymnal { hymns })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub chord: Option<String>,
    pub text: String,
}

pub fn parse_line(line: &str) -> Vec<Segment> {
    let mut segs: Vec<Segment> = Vec::new();
    let mut text = String::new();
    let mut chord: Option<String> = None;
    let mut rest = line;
    loop {
        match rest.find('[') {
            None => {
                text.push_str(rest);
                break;
            }
            Some(at) => {
                text.push_str(&rest[..at]);
                let after = &rest[at + 1..];
                match after.find(']') {
                    Some(end) if is_chord(&after[..end]) => {
                        if chord.is_some() || !text.is_empty() {
                            segs.push(Segment { chord: chord.take(), text: std::mem::take(&mut text) });
                        }
                        chord = Some(after[..end].to_string());
                        rest = &after[end + 1..];
                    }
                    Some(end) => {
                        text.push('[');
                        text.push_str(&after[..end]);
                        text.push(']');
                        rest = &after[end + 1..];
                    }
                    None => {
                        text.push('[');
                        text.push_str(after);
                        break;
                    }
                }
            }
        }
    }
    if chord.is_some() || !text.is_empty() || segs.is_empty() {
        segs.push(Segment { chord, text });
    }
    segs
}

pub fn stanza_lines(stanza: &str, semis: i32, flats: bool) -> Vec<Vec<Segment>> {
    stanza
        .split('\n')
        .map(|line| {
            let mut segs = parse_line(line);
            if semis != 0 {
                for s in &mut segs {
                    if let Some(c) = &s.chord {
                        s.chord = Some(transpose_chord(c, semis, flats));
                    }
                }
            }
            segs
        })
        .collect()
}

const QUALITIES: [&str; 23] = [
    "mmaj7", "7sus4", "add11", "add13", "m7b5", "maj7", "dim7", "aug7", "sus2", "sus4", "add9", "add2", "maj", "min",
    "dim", "aug", "m7", "11", "13", "m", "6", "7", "9",
];

fn letter_pitch(c: u8) -> Option<i32> {
    Some(match c {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return None,
    })
}

fn parse_root(s: &str) -> Option<(i32, &str)> {
    let mut pitch = letter_pitch(*s.as_bytes().first()?)?;
    let mut rest = &s[1..];
    match rest.as_bytes().first() {
        Some(b'#') => {
            pitch += 1;
            rest = &rest[1..];
        }
        Some(b'b') => {
            pitch -= 1;
            rest = &rest[1..];
        }
        _ => {}
    }
    Some((pitch.rem_euclid(12), rest))
}

fn valid_quality(mut q: &str) -> bool {
    'outer: while !q.is_empty() {
        for t in QUALITIES {
            if let Some(rest) = q.strip_prefix(t) {
                q = rest;
                continue 'outer;
            }
        }
        return false;
    }
    true
}

pub fn is_chord(s: &str) -> bool {
    let Some((_, rest)) = parse_root(s) else { return false };
    let (quality, bass) = match rest.split_once('/') {
        Some((q, b)) => (q, Some(b)),
        None => (rest, None),
    };
    if !valid_quality(quality) {
        return false;
    }
    match bass {
        Some(b) => matches!(parse_root(b), Some((_, ""))),
        None => true,
    }
}

const SHARPS: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const FLATS: [&str; 12] = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];

fn spell(pitch: i32, flats: bool) -> &'static str {
    let table = if flats { &FLATS } else { &SHARPS };
    table[pitch.rem_euclid(12) as usize]
}

pub fn transpose_chord(chord: &str, semis: i32, flats: bool) -> String {
    if !is_chord(chord) {
        return chord.to_string();
    }
    let (pitch, rest) = parse_root(chord).expect("is_chord verified the root");
    let (quality, bass) = match rest.split_once('/') {
        Some((q, b)) => (q, Some(b)),
        None => (rest, None),
    };
    let mut out = String::new();
    out.push_str(spell(pitch + semis, flats));
    out.push_str(quality);
    if let Some(b) = bass {
        let (bp, _) = parse_root(b).expect("is_chord verified the bass");
        out.push('/');
        out.push_str(spell(bp + semis, flats));
    }
    out
}

pub fn key_uses_flats(key: &str) -> bool {
    let Some((pitch, rest)) = parse_root(key) else { return false };
    let major = if rest == "m" { pitch + 3 } else { pitch };
    matches!(major.rem_euclid(12), 1 | 3 | 5 | 6 | 8 | 10)
}

pub fn transpose_key(key: &str, semis: i32) -> String {
    let Some((pitch, rest)) = parse_root(key) else { return key.to_string() };
    if !(rest.is_empty() || rest == "m") {
        return key.to_string();
    }
    let target = pitch + semis;
    let minor = rest == "m";
    let flats = {
        let major = if minor { target + 3 } else { target };
        matches!(major.rem_euclid(12), 1 | 3 | 5 | 6 | 8 | 10)
    };
    let mut out = spell(target, flats).to_string();
    if minor {
        out.push('m');
    }
    out
}

pub const FAVOURITES_FORMAT: &str = "plumbline-hymn-favourites-v1";
pub const FAVOURITES_REL_PATH: &str = "hymnal/favourites.json";

#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
struct FavouritesDoc {
    format: String,
    #[serde(default)]
    favourites: BTreeMap<String, String>,
}

pub fn parse_favourites(bytes: &[u8]) -> BTreeMap<String, String> {
    serde_json::from_slice::<FavouritesDoc>(bytes)
        .ok()
        .filter(|d| d.format == FAVOURITES_FORMAT)
        .map(|d| d.favourites)
        .unwrap_or_default()
}

pub fn favourites_to_bytes(favourites: &BTreeMap<String, String>) -> Vec<u8> {
    let doc = FavouritesDoc { format: FAVOURITES_FORMAT.to_string(), favourites: favourites.clone() };
    (serde_json::to_string_pretty(&doc).unwrap_or_default() + "\n").into_bytes()
}

pub fn load_favourites(home: impl AsRef<Path>) -> BTreeMap<String, String> {
    std::fs::read(home.as_ref().join(FAVOURITES_REL_PATH)).map(|b| parse_favourites(&b)).unwrap_or_default()
}

pub fn set_favourite(home: impl AsRef<Path>, id: &str, on: bool, now: &str) -> Result<Option<String>, Error> {
    let home = home.as_ref();
    let mut favs = load_favourites(home);
    let before = match (favs.get(id).cloned(), on) {
        (Some(_), true) | (None, false) => return Ok(None),
        (None, true) => {
            favs.insert(id.to_string(), now.to_string());
            String::new()
        }
        (Some(old), false) => {
            favs.remove(id);
            old
        }
    };
    let path = home.join(FAVOURITES_REL_PATH);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Error::Io { path: dir.display().to_string(), source: e })?;
    }
    crate::store::write_atomic_bytes(path, &favourites_to_bytes(&favs))?;
    Ok(Some(before))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn favourites_star_unstar_and_survive_a_round_trip() {
        let home = std::env::temp_dir().join(format!("plumbline-hymnfav-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        assert!(load_favourites(&home).is_empty());
        assert_eq!(set_favourite(&home, "amazing-grace", true, "2026-11-01T10:00:00Z").unwrap(), Some(String::new()));
        assert_eq!(set_favourite(&home, "amazing-grace", true, "2026-11-01T11:00:00Z").unwrap(), None);
        assert_eq!(load_favourites(&home).get("amazing-grace").map(String::as_str), Some("2026-11-01T10:00:00Z"));
        assert_eq!(
            set_favourite(&home, "amazing-grace", false, "2026-11-02T10:00:00Z").unwrap(),
            Some("2026-11-01T10:00:00Z".to_string())
        );
        assert!(load_favourites(&home).is_empty());
        assert_eq!(set_favourite(&home, "amazing-grace", false, "2026-11-02T10:00:00Z").unwrap(), None);
        let raw = std::fs::read(home.join(FAVOURITES_REL_PATH)).unwrap();
        assert!(String::from_utf8_lossy(&raw).contains(FAVOURITES_FORMAT));
        assert!(parse_favourites(br#"{"format":"plumbline-hymn-favourites-v9","favourites":{"x":"2026"}}"#).is_empty());
        let _ = std::fs::remove_dir_all(&home);
    }

    const SAMPLE: &str = r##"{
      "format": "hymnal-v1",
      "hymns": [
        {
          "id": "amazing-grace", "number": 14, "tune": "NEW BRITAIN",
          "meter": "8.6.8.6", "key": "G",
          "texts": {
            "en": {
              "title": "Amazing Grace", "author": "John Newton", "year": 1779,
              "stanzas": ["A[G]mazing grace! how [C]sweet the [G]sound,\nThat saved a wretch like [D]me!"],
              "chorus": null
            }
          }
        },
        {
          "id": "ein-feste-burg", "number": 3, "tune": "EIN FESTE BURG",
          "meter": "8.7.8.7.6.6.6.6.7", "key": "C",
          "texts": {
            "de": {
              "title": "Ein feste Burg ist unser Gott", "author": "Martin Luther",
              "stanzas": ["[C]Ein feste [G]Burg ist [C]unser Gott"], "chorus": null
            },
            "en": {
              "title": "A Mighty Fortress Is Our God", "author": "Martin Luther",
              "translator": "Frederick H. Hedge",
              "stanzas": ["[C]A mighty [G]fortress [C]is our God"], "chorus": null
            }
          }
        }
      ]
    }"##;

    #[test]
    fn loads_and_sorts_by_number() {
        let h = from_str(SAMPLE).unwrap();
        assert_eq!(h.hymns.len(), 2);
        assert_eq!(h.hymns[0].id, "ein-feste-burg");
        assert_eq!(h.get("amazing-grace").unwrap().number, 14);
        let burg = h.get("ein-feste-burg").unwrap();
        assert_eq!(burg.texts.len(), 2);
        assert_eq!(burg.text("en").unwrap().translator.as_deref(), Some("Frederick H. Hedge"));
    }

    #[test]
    fn texts_are_read_as_a_list_in_the_order_written_and_as_the_older_keyed_object() {
        let listed = from_str(
            r##"{"format":"hymnal-v2","hymns":[{"id":"x","number":1,"tune":"T","meter":"8.6.8.6","key":"G","texts":[
              {"lang":"en","title":"English","author":"A","stanzas":["one"],"chorus":null},
              {"lang":"af","title":"Afrikaans","author":"A","stanzas":["een"],"chorus":null}]}]}"##,
        )
        .unwrap();
        let langs: Vec<&str> = listed.hymns[0].texts.iter().map(|t| t.lang.as_str()).collect();
        assert_eq!(langs, ["en", "af"]);
        assert_eq!(listed.hymns[0].text("af").unwrap().title, "Afrikaans");

        let keyed = from_str(SAMPLE).unwrap();
        let burg = keyed.get("ein-feste-burg").unwrap();
        let langs: Vec<&str> = burg.texts.iter().map(|t| t.lang.as_str()).collect();
        assert_eq!(langs, ["de", "en"]);
        assert_eq!(burg.text("de").unwrap().title, "Ein feste Burg ist unser Gott");
    }

    #[test]
    fn wrong_format_tag_refused() {
        let err = from_str(r#"{"format":"hymnal-v9","hymns":[]}"#).unwrap_err();
        assert!(err.to_string().contains("hymnal-v9"));
    }

    #[test]
    fn missing_file_is_empty_not_error() {
        assert!(load("/no/such/hymnal.json").unwrap().hymns.is_empty());
    }

    #[test]
    fn parse_line_splits_at_chords() {
        let segs = parse_line("A[G]mazing grace! how [C7]sweet the [G]sound,");
        assert_eq!(
            segs,
            vec![
                Segment { chord: None, text: "A".into() },
                Segment { chord: Some("G".into()), text: "mazing grace! how ".into() },
                Segment { chord: Some("C7".into()), text: "sweet the ".into() },
                Segment { chord: Some("G".into()), text: "sound,".into() },
            ]
        );
    }

    #[test]
    fn plain_line_is_one_chordless_segment() {
        assert_eq!(
            parse_line("Was blind, but now I see."),
            vec![Segment { chord: None, text: "Was blind, but now I see.".into() }]
        );
        assert_eq!(parse_line(""), vec![Segment { chord: None, text: "".into() }]);
    }

    #[test]
    fn non_chord_brackets_stay_literal() {
        let segs = parse_line("Sing praise [Selah] and [G]rejoice [always");
        assert_eq!(segs[0].text, "Sing praise [Selah] and ");
        assert_eq!(segs[1].chord.as_deref(), Some("G"));
        assert_eq!(segs[1].text, "rejoice [always");
    }

    #[test]
    fn back_to_back_chords_keep_both() {
        let segs = parse_line("[G][C]Go");
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0], Segment { chord: Some("G".into()), text: "".into() });
        assert_eq!(segs[1], Segment { chord: Some("C".into()), text: "Go".into() });
    }

    #[test]
    fn chord_grammar() {
        for ok in [
            "G", "F#", "Bb", "Em", "C7", "Gmaj7", "Dsus4", "Am7", "D/F#", "G7/B", "Cm7b5", "Baug7", "Fadd9", "C7sus4",
            "Emadd9",
        ] {
            assert!(is_chord(ok), "{ok} should parse");
        }
        for bad in ["", "H", "Gx", "G#b", "Selah", "G/", "G/H", "Gmaj7x", "Gm7b5x", "7"] {
            assert!(!is_chord(bad), "{bad} should not parse");
        }
    }

    #[test]
    fn transposition_moves_root_and_bass_only() {
        assert_eq!(transpose_chord("G", 2, false), "A");
        assert_eq!(transpose_chord("Em7", 3, false), "Gm7");
        assert_eq!(transpose_chord("D/F#", -2, false), "C/E");
        assert_eq!(transpose_chord("G", 1, true), "Ab");
        assert_eq!(transpose_chord("G", 1, false), "G#");
        assert_eq!(transpose_chord("Bb7", 2, false), "C7");
    }

    #[test]
    fn transposition_round_trips_every_offset() {
        for semis in -11..=11 {
            let up = transpose_chord("Gmaj7", semis, key_uses_flats(&transpose_key("G", semis)));
            let back = transpose_chord(&up, -semis, false);
            assert_eq!(back, "Gmaj7", "offset {semis} went {up} then {back}");
        }
    }

    #[test]
    fn keys_spell_by_their_own_signature() {
        assert_eq!(transpose_key("G", 3), "Bb");
        assert_eq!(transpose_key("G", -3), "E");
        assert_eq!(transpose_key("C", 6), "Gb");
        assert_eq!(transpose_key("Em", 1), "Fm");
        assert!(key_uses_flats("F"));
        assert!(key_uses_flats("Dm"));
        assert!(!key_uses_flats("Em"));
        assert!(!key_uses_flats("A"));
    }

    #[test]
    fn stanza_lines_transpose_in_place() {
        let lines = stanza_lines("A[G]mazing [C]grace\nThat [D7]saved", 2, false);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0][1].chord.as_deref(), Some("A"));
        assert_eq!(lines[0][2].chord.as_deref(), Some("D"));
        assert_eq!(lines[1][1].chord.as_deref(), Some("E7"));
        let same = stanza_lines("[F#]x", 0, true);
        assert_eq!(same[0][0].chord.as_deref(), Some("F#"));
    }
}
