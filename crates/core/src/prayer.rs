use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::civil::date_to_days;
use crate::Error;

pub const FORMAT: &str = "plumbline-prayer-v1";

pub const DIR: &str = "prayers";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kind {
    pub id: &'static str,
    pub answerable: bool,
    pub example: &'static str,
    pub example_to: Option<u8>,
}

pub const REQUEST: &str = "request";

pub const KINDS: [Kind; 7] = [
    Kind { id: REQUEST, answerable: true, example: "1Sam 1:11", example_to: None },
    Kind { id: "intercession", answerable: true, example: "Num 14:19", example_to: None },
    Kind { id: "question", answerable: true, example: "1Sam 23:2", example_to: None },
    Kind { id: "praise", answerable: false, example: "Ps 145:1", example_to: Some(3) },
    Kind { id: "thanks", answerable: false, example: "Ps 136:1", example_to: None },
    Kind { id: "lament", answerable: false, example: "Ps 13:1", example_to: Some(2) },
    Kind { id: "imprecation", answerable: true, example: "Ps 69:24", example_to: None },
];

pub const CONFESSION: [(&str, Option<u8>); 3] = [("Ps 51:1", Some(4)), ("Ps 103:12", None), ("Heb 8:12", None)];

pub fn kind_of(id: &str) -> &'static Kind {
    KINDS.iter().find(|k| k.id == id).unwrap_or(&KINDS[0])
}

fn kind_arg(id: &str) -> Result<String, Error> {
    let id = id.trim();
    if KINDS.iter().any(|k| k.id == id) {
        Ok(id.to_string())
    } else {
        Err(Error::Corpus(format!("not a type of prayer: {id}")))
    }
}

fn request() -> String {
    REQUEST.to_string()
}

fn is_request(kind: &String) -> bool {
    kind == REQUEST
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Prayer {
    pub format: String,
    pub id: String,
    pub title: String,
    #[serde(default = "request", skip_serializing_if = "is_request")]
    pub kind: String,
    pub created: String,
    #[serde(default)]
    pub updated: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prayed: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub answered: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub answer: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ongoing: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoadedPrayer {
    pub file: PathBuf,
    pub prayer: Prayer,
}

fn dir(home: impl AsRef<Path>) -> PathBuf {
    home.as_ref().join(DIR)
}

pub fn prayer_file(home: impl AsRef<Path>, id: &str) -> PathBuf {
    dir(home).join(format!("{id}.json"))
}

pub fn parse(bytes: &[u8]) -> Result<Prayer, String> {
    let p: Prayer = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if p.format != FORMAT {
        return Err(format!("unknown prayer format {}", p.format));
    }
    if p.id.is_empty() {
        return Err("a prayer with no id".to_string());
    }
    Ok(p)
}

pub fn load(home: impl AsRef<Path>) -> (Vec<LoadedPrayer>, Vec<String>) {
    let mut files: Vec<PathBuf> = match std::fs::read_dir(dir(home)) {
        Ok(entries) => {
            entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect()
        }
        Err(_) => Vec::new(),
    };
    files.sort();
    let mut out = Vec::new();
    let mut errors = Vec::new();
    for path in files {
        match std::fs::read(&path) {
            Err(e) => errors.push(format!("{}: {e}", path.display())),
            Ok(bytes) => match parse(&bytes) {
                Ok(prayer) => out.push(LoadedPrayer { file: path, prayer }),
                Err(e) => errors.push(format!("{}: {e}", path.display())),
            },
        }
    }
    let mut out =
        crate::store::resolve_duplicate_ids(out, |p| Some(p.prayer.id.as_str()), |p| Some(p.prayer.updated.as_str()));
    out.sort_by(|a, b| (&a.prayer.created, &a.prayer.id).cmp(&(&b.prayer.created, &b.prayer.id)));
    (out, errors)
}

fn write(path: &Path, prayer: &Prayer) -> Result<(), Error> {
    let json = serde_json::to_string_pretty(prayer).map(|s| s + "\n").map_err(|e| Error::Parse(e.to_string()))?;
    crate::store::write_atomic(path, &json)
}

fn day(value: &str) -> Result<String, Error> {
    let v = value.trim();
    if crate::civil::date_to_days(v).is_some_and(|d| crate::civil::days_to_date(d) == v) {
        Ok(v.to_string())
    } else {
        Err(Error::Corpus(format!("not a date: {value}")))
    }
}

fn title_of(title: &str) -> Result<String, Error> {
    let t = title.trim();
    if t.is_empty() {
        return Err(Error::Corpus("a prayer needs a title".to_string()));
    }
    Ok(t.to_string())
}

pub fn add(home: impl AsRef<Path>, title: &str, kind: &str, id: &str, stamp: &str) -> Result<PathBuf, Error> {
    let prayer = Prayer {
        format: FORMAT.to_string(),
        id: id.to_string(),
        title: title_of(title)?,
        kind: kind_arg(kind)?,
        created: stamp.to_string(),
        updated: stamp.to_string(),
        prayed: Vec::new(),
        answered: None,
        answer: None,
        ongoing: false,
        pinned: false,
        extra: crate::i18n::stamped_extra(),
    };
    let path = prayer_file(&home, id);
    write(&path, &prayer)?;
    Ok(path)
}

fn change(home: impl AsRef<Path>, id: &str, f: impl FnOnce(&mut Prayer) -> Result<(), Error>) -> Result<(), Error> {
    let (all, _) = load(&home);
    let Some(lp) = all.into_iter().find(|p| p.prayer.id == id) else {
        return Err(Error::Corpus(format!("no prayer with id {id}")));
    };
    let mut prayer = lp.prayer;
    f(&mut prayer)?;
    write(&lp.file, &prayer)
}

pub fn edit(home: impl AsRef<Path>, id: &str, title: &str, kind: &str, stamp: &str) -> Result<(), Error> {
    let title = title_of(title)?;
    let kind = kind_arg(kind)?;
    change(home, id, |p| {
        if p.answered.is_some() && !kind_of(&kind).answerable {
            return Err(Error::Corpus(format!("an answered prayer cannot become {kind}")));
        }
        p.title = title;
        if kind_of(&p.kind).id != kind {
            p.kind = kind;
        }
        p.updated = stamp.to_string();
        Ok(())
    })
}

pub fn mark_prayed(home: impl AsRef<Path>, id: &str, on: &str) -> Result<(), Error> {
    let on = day(on)?;
    change(home, id, |p| {
        if !p.prayed.contains(&on) {
            p.prayed.push(on);
            p.prayed.sort();
        }
        Ok(())
    })
}

pub fn answer(home: impl AsRef<Path>, id: &str, comment: Option<&str>, on: &str, stamp: &str) -> Result<(), Error> {
    let on = day(on)?;
    let comment = comment.map(str::trim).filter(|c| !c.is_empty()).map(str::to_string);
    change(home, id, |p| {
        if !kind_of(&p.kind).answerable {
            return Err(Error::Corpus(format!("a prayer of {} is not answered", kind_of(&p.kind).id)));
        }
        p.answered = Some(on);
        p.answer = comment;
        p.updated = stamp.to_string();
        Ok(())
    })
}

pub fn set_ongoing(home: impl AsRef<Path>, id: &str, stamp: &str) -> Result<(), Error> {
    change(home, id, |p| {
        if !kind_of(&p.kind).answerable {
            return Err(Error::Corpus(format!("a prayer of {} is not ongoing", kind_of(&p.kind).id)));
        }
        if p.answered.is_some() {
            return Err(Error::Corpus("an answered prayer is not ongoing".to_string()));
        }
        p.ongoing = true;
        p.updated = stamp.to_string();
        Ok(())
    })
}

pub fn set_pinned(home: impl AsRef<Path>, id: &str, pinned: bool, stamp: &str) -> Result<(), Error> {
    change(home, id, |p| {
        if p.pinned != pinned {
            p.pinned = pinned;
            p.updated = stamp.to_string();
        }
        Ok(())
    })
}

pub fn reopen(home: impl AsRef<Path>, id: &str, stamp: &str) -> Result<(), Error> {
    change(home, id, |p| {
        p.answered = None;
        p.answer = None;
        p.updated = stamp.to_string();
        Ok(())
    })
}

pub fn delete(home: impl AsRef<Path>, id: &str) -> Result<Option<String>, Error> {
    let (all, _) = load(&home);
    let Some(lp) = all.into_iter().find(|p| p.prayer.id == id) else { return Ok(None) };
    match std::fs::remove_file(&lp.file) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(Error::Io { path: lp.file.display().to_string(), source: e }),
    }
    Ok(Some(lp.prayer.updated))
}

pub fn today<'a>(prayers: &'a [LoadedPrayer], today: &str, cap: u32) -> Vec<&'a Prayer> {
    let open = || prayers.iter().map(|p| &p.prayer).filter(|p| p.answered.is_none());
    let mut on: Vec<&Prayer> = open().filter(|p| !p.pinned).collect();
    let before = |p: &Prayer| p.prayed.iter().rev().find(|d| d.as_str() < today).cloned();
    on.sort_by_cached_key(|p| (before(p), p.created.clone(), p.id.clone()));
    if cap > 0 {
        on.truncate(cap as usize);
    }
    let mut out: Vec<&Prayer> = open().filter(|p| p.pinned).collect();
    out.append(&mut on);
    out
}

pub fn answered_years_ago(p: &Prayer, today: &str) -> Option<u32> {
    if p.ongoing {
        return None;
    }
    let (ay, am, ad) = crate::civil::civil_from_days(date_to_days(p.answered.as_deref()?)?);
    let (ty, tm, td) = crate::civil::civil_from_days(date_to_days(today)?);
    let leap = |y: i64| (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let ad = if (am, ad) == (2, 29) && !leap(ty) { 28 } else { ad };
    ((tm, td) == (am, ad) && ty > ay).then(|| (ty - ay) as u32)
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PrayerWindow {
    pub id: &'static str,
    pub days: i64,
    pub prayed_days: u32,
    pub prev_days: i64,
    pub prev_prayed_days: u32,
}

pub fn pace(prayers: &[LoadedPrayer], today: &str, since: Option<&str>) -> Option<Vec<PrayerWindow>> {
    let today = date_to_days(today)?;
    let prayed = prayed_days(prayers);
    let first = prayers.iter().filter_map(|p| date_to_days(&p.prayer.created)).chain(prayed.first().copied()).min()?;
    let first = crate::reading::all_time_from(first, since);
    let window = |id: &'static str, days: i64| {
        let from = today - days + 1;
        let prev = crate::reading::baseline(id, days, today, first);
        PrayerWindow {
            id,
            days,
            prayed_days: prayed.range(from..).count() as u32,
            prev_days: prev.map_or(0, |(a, b)| b - a + 1),
            prev_prayed_days: prev.map_or(0, |(a, b)| prayed.range(a..=b).count() as u32),
        }
    };
    Some(vec![
        window("day", 1),
        window("week", 7),
        window("month", 30),
        window("year", crate::reading::YEAR_DAYS),
        window("all", (today - first).max(0) + 1),
    ])
}

fn prayed_days(prayers: &[LoadedPrayer]) -> std::collections::BTreeSet<i64> {
    prayers.iter().flat_map(|p| &p.prayer.prayed).filter_map(|d| date_to_days(d)).collect()
}

pub fn recent(prayers: &[LoadedPrayer], today: &str) -> Option<Vec<u8>> {
    let today = date_to_days(today)?;
    if prayers.is_empty() {
        return None;
    }
    let prayed = prayed_days(prayers);
    Some(crate::reading::recent(today, |d| u8::from(prayed.contains(&d))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("plumbline-prayer-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        p
    }

    const ID_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const ID_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn one(home: &Path, id: &str) -> Prayer {
        load(home).0.into_iter().find(|p| p.prayer.id == id).unwrap().prayer
    }

    #[test]
    fn the_stock_prayer_is_psalm_119_18_kept_as_ongoing() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../stock/prayers");
        let Ok(entries) = std::fs::read_dir(&dir) else {
            eprintln!("no stock/prayers beside the crate — skipping");
            return;
        };
        let files: Vec<_> = entries.map(|e| e.unwrap().path()).collect();
        assert_eq!(files.len(), 1, "the stock set ships one prayer");
        let p = parse(&std::fs::read(&files[0]).unwrap()).expect("the stock prayer reads");
        assert_eq!(files[0].file_name().unwrap(), format!("{}.json", p.id).as_str());
        assert!(p.title.ends_with("(Psalm 119:18)"), "{}", p.title);
        assert_eq!(p.kind, REQUEST);
        assert!(p.ongoing && !p.pinned && p.answered.is_none() && p.prayed.is_empty());
        assert_eq!(
            (p.created.as_str(), p.updated.as_str()),
            ("{now}", "{now}"),
            "the shell stamps it when it is seeded"
        );
    }

    #[test]
    fn a_new_prayer_is_written_exactly_so() {
        let home = scratch("golden");
        let path = add(&home, "  Anna's surgery ", REQUEST, ID_A, "2026-11-21T10:00:00Z").unwrap();
        assert_eq!(path.file_name().unwrap(), format!("{ID_A}.json").as_str());
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            format!(
                r#"{{
  "format": "plumbline-prayer-v1",
  "id": "{ID_A}",
  "title": "Anna's surgery",
  "created": "2026-11-21T10:00:00Z",
  "updated": "2026-11-21T10:00:00Z",
  "lang": "en"
}}
"#
            )
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_prayer_is_prayed_for_answered_reopened_and_deleted() {
        let home = scratch("life");
        assert!(load(&home).0.is_empty());
        add(&home, "Anna's surgery", REQUEST, ID_A, "2026-11-01T00:00:00Z").unwrap();
        add(&home, "A new job", REQUEST, ID_B, "2026-11-02T00:00:00Z").unwrap();
        assert_eq!(load(&home).0.iter().map(|p| p.prayer.id.as_str()).collect::<Vec<_>>(), [ID_A, ID_B]);

        mark_prayed(&home, ID_A, "2026-11-05").unwrap();
        mark_prayed(&home, ID_A, "2026-11-03").unwrap();
        mark_prayed(&home, ID_A, "2026-11-05").unwrap();
        let a = one(&home, ID_A);
        assert_eq!(a.prayed, ["2026-11-03", "2026-11-05"]);
        assert_eq!(a.updated, "2026-11-01T00:00:00Z");

        answer(&home, ID_A, Some("  went well "), "2026-11-10", "2026-11-10T08:00:00Z").unwrap();
        let a = one(&home, ID_A);
        assert_eq!(a.answered.as_deref(), Some("2026-11-10"));
        assert_eq!(a.answer.as_deref(), Some("went well"));
        assert_eq!(a.updated, "2026-11-10T08:00:00Z");
        assert_eq!(a.prayed.len(), 2, "answering lost the days prayed");
        answer(&home, ID_B, Some("  "), "2026-11-11", "2026-11-11T08:00:00Z").unwrap();
        assert_eq!(one(&home, ID_B).answer, None);

        reopen(&home, ID_A, "2026-11-12T08:00:00Z").unwrap();
        let a = one(&home, ID_A);
        assert_eq!((a.answered, a.answer), (None, None));

        assert!(!a.ongoing);
        assert!(!std::fs::read_to_string(prayer_file(&home, ID_A)).unwrap().contains("ongoing"));
        set_ongoing(&home, ID_A, "2026-11-13T08:00:00Z").unwrap();
        let a = one(&home, ID_A);
        assert_eq!((a.ongoing, a.answered.clone(), a.updated.as_str()), (true, None, "2026-11-13T08:00:00Z"));
        assert!(std::fs::read_to_string(prayer_file(&home, ID_A)).unwrap().contains("\"ongoing\": true"));
        assert_eq!(today(&load(&home).0, "2026-11-14", 0).iter().filter(|p| p.id == ID_A).count(), 1);
        answer(&home, ID_A, None, "2026-11-14", "2026-11-14T08:00:00Z").unwrap();
        let a = one(&home, ID_A);
        assert_eq!((a.ongoing, a.answered.as_deref()), (true, Some("2026-11-14")));
        assert!(set_ongoing(&home, ID_B, "2026-11-14T09:00:00Z").is_err(), "an answered prayer was marked ongoing");
        reopen(&home, ID_A, "2026-11-15T08:00:00Z").unwrap();
        let a = one(&home, ID_A);
        assert_eq!((a.ongoing, a.answered, a.updated.as_str()), (true, None, "2026-11-15T08:00:00Z"));
        reopen(&home, ID_A, "2026-11-12T08:00:00Z").unwrap();

        assert_eq!(delete(&home, ID_A).unwrap().as_deref(), Some("2026-11-12T08:00:00Z"));
        assert_eq!(delete(&home, ID_A).unwrap(), None, "deleting nothing is not an error");
        assert_eq!(load(&home).0.len(), 1);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn an_edit_changes_the_title_and_keeps_unknown_keys() {
        let home = scratch("edit");
        std::fs::create_dir_all(home.join(DIR)).unwrap();
        std::fs::write(
            prayer_file(&home, ID_A),
            format!(
                r#"{{"format":"plumbline-prayer-v1","id":"{ID_A}","title":"old","created":"2026-11-01T00:00:00Z","updated":"2026-11-01T00:00:00Z","colour":"gold"}}"#
            ),
        )
        .unwrap();
        edit(&home, ID_A, "new", REQUEST, "2026-11-02T00:00:00Z").unwrap();
        let back: Value = serde_json::from_str(&std::fs::read_to_string(prayer_file(&home, ID_A)).unwrap()).unwrap();
        assert_eq!(back["title"], "new");
        assert_eq!(back["created"], "2026-11-01T00:00:00Z");
        assert_eq!(back["updated"], "2026-11-02T00:00:00Z");
        assert_eq!(back["colour"], "gold", "an unknown key was stripped");
        assert!(back.get("lang").is_none(), "a re-save invented a provenance the file never had");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn empty_titles_bad_days_and_unknown_ids_are_refused() {
        let home = scratch("refuse");
        assert!(add(&home, "   ", REQUEST, ID_A, "t").is_err());
        assert!(load(&home).0.is_empty(), "a refused prayer was written");
        add(&home, "x", REQUEST, ID_A, "t").unwrap();
        assert!(edit(&home, ID_A, " ", REQUEST, "t2").is_err());
        assert!(edit(&home, ID_A, "x", "vow", "t2").is_err());
        assert!(add(&home, "x", "vow", ID_B, "t").is_err());
        assert!(add(&home, "x", "confession", ID_B, "t").is_err(), "a confession was put on the list");
        assert!(mark_prayed(&home, ID_A, "today").is_err());
        assert!(mark_prayed(&home, ID_A, "2026-13-40").is_err());
        assert!(mark_prayed(&home, ID_B, "2026-11-01").is_err());
        assert!(answer(&home, ID_B, None, "2026-11-01", "t2").is_err());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_prayer_has_a_type_and_praise_and_thanks_are_never_answered() {
        let home = scratch("kind");
        add(&home, "Anna's surgery", REQUEST, ID_A, "2026-11-01T00:00:00Z").unwrap();
        assert_eq!(one(&home, ID_A).kind, REQUEST);
        assert!(!std::fs::read_to_string(prayer_file(&home, ID_A)).unwrap().contains("kind"));

        add(&home, "A good harvest", "thanks", ID_B, "2026-11-02T00:00:00Z").unwrap();
        assert!(std::fs::read_to_string(prayer_file(&home, ID_B)).unwrap().contains(r#""kind": "thanks""#));
        assert!(answer(&home, ID_B, None, "2026-11-03", "2026-11-03T00:00:00Z").is_err());
        assert_eq!(one(&home, ID_B).answered, None, "thanks was answered");

        edit(&home, ID_A, "Anna's surgery", "intercession", "2026-11-04T00:00:00Z").unwrap();
        answer(&home, ID_A, None, "2026-11-05", "2026-11-05T00:00:00Z").unwrap();
        assert!(edit(&home, ID_A, "Anna's surgery", "praise", "2026-11-06T00:00:00Z").is_err());
        assert_eq!(one(&home, ID_A).kind, "intercession");
        reopen(&home, ID_A, "2026-11-07T00:00:00Z").unwrap();
        edit(&home, ID_A, "Anna's surgery", "praise", "2026-11-08T00:00:00Z").unwrap();
        assert_eq!(one(&home, ID_A).kind, "praise");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn an_unknown_type_acts_as_a_request_and_survives_an_edit() {
        let home = scratch("later-kind");
        std::fs::create_dir_all(home.join(DIR)).unwrap();
        std::fs::write(
            prayer_file(&home, ID_A),
            format!(
                r#"{{"format":"plumbline-prayer-v1","id":"{ID_A}","title":"old","kind":"vow","created":"t","updated":"t"}}"#
            ),
        )
        .unwrap();
        assert_eq!(kind_of(&one(&home, ID_A).kind).id, REQUEST);
        edit(&home, ID_A, "new", REQUEST, "t2").unwrap();
        assert_eq!(one(&home, ID_A).kind, "vow");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn every_type_has_an_example_verse_that_parses() {
        let passages = KINDS.iter().map(|k| (k.example, k.example_to)).chain(CONFESSION);
        for (first, to) in passages {
            let r = crate::VRef::parse_ref_key(first).unwrap_or_else(|| panic!("{first}"));
            assert!(to.is_none_or(|to| u16::from(to) > r.verse), "{first}: the passage ends before it starts");
        }
        assert_eq!(KINDS[0].id, REQUEST, "kind_of falls back to the first type");
    }

    #[test]
    fn pace_counts_each_day_prayed_once_over_five_windows() {
        let home = scratch("pace");
        assert!(pace(&load(&home).0, "2026-11-25", None).is_none(), "no prayers, no windows");
        add(&home, "a", REQUEST, ID_A, "2026-11-01T00:00:00Z").unwrap();
        add(&home, "b", "praise", ID_B, "2026-11-10T00:00:00Z").unwrap();
        let days = |today: &str| -> Vec<(i64, u32)> {
            pace(&load(&home).0, today, None).unwrap().iter().map(|w| (w.days, w.prayed_days)).collect()
        };
        assert_eq!(days("2026-11-25"), [(1, 0), (7, 0), (30, 0), (365, 0), (25, 0)]);
        for (id, on) in [(ID_A, "2026-11-25"), (ID_B, "2026-11-25"), (ID_A, "2026-11-20"), (ID_B, "2026-11-02")] {
            mark_prayed(&home, id, on).unwrap();
        }
        assert_eq!(days("2026-11-25"), [(1, 1), (7, 2), (30, 3), (365, 3), (25, 3)]);
        assert_eq!(days("2026-11-26"), [(1, 0), (7, 2), (30, 3), (365, 3), (26, 3)]);
        let all = |since: &str| pace(&load(&home).0, "2026-11-25", Some(since)).unwrap()[4].clone();
        assert_eq!((all("2026-08-18").days, all("2026-08-18").prayed_days), (100, 3));
        assert_eq!(all("2026-11-20").days, 25);
        assert_eq!(all("not a date").days, 25);
        let prev = |since: Option<&str>| -> Vec<(i64, u32)> {
            pace(&load(&home).0, "2026-11-25", since)
                .unwrap()
                .iter()
                .map(|w| (w.prev_days, w.prev_prayed_days))
                .collect()
        };
        assert_eq!(prev(Some("2026-08-18")), [(7, 1), (7, 0), (30, 0), (0, 0), (0, 0)]);
        assert_eq!(prev(None), [(7, 1), (7, 0), (0, 0), (0, 0), (0, 0)]);
        assert_eq!(recent(&load(&home).0, "2026-11-25").unwrap(), [0, 1, 0, 0, 0, 0, 1]);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_daily_cap_shows_the_least_recently_prayed_and_holds_through_the_day() {
        let home = scratch("today");
        const ID_C: &str = "cccccccccccccccccccccccccccccccc";
        const ID_D: &str = "dddddddddddddddddddddddddddddddd";
        for (title, id, at) in [("a", ID_A, "01"), ("b", ID_B, "02"), ("c", ID_C, "03"), ("d", ID_D, "04")] {
            add(&home, title, REQUEST, id, &format!("2026-11-{at}T00:00:00Z")).unwrap();
        }
        let titles = |today: &str, cap: u32| -> String {
            super::today(&load(&home).0, today, cap).iter().map(|p| p.title.as_str()).collect()
        };
        assert_eq!(titles("2026-11-10", 2), "ab");
        assert_eq!(titles("2026-11-10", 0), "abcd");
        mark_prayed(&home, ID_A, "2026-11-10").unwrap();
        mark_prayed(&home, ID_B, "2026-11-10").unwrap();
        assert_eq!(titles("2026-11-10", 2), "ab");
        assert_eq!(titles("2026-11-11", 2), "cd");
        mark_prayed(&home, ID_D, "2026-11-11").unwrap();
        mark_prayed(&home, ID_C, "2026-11-12").unwrap();
        assert_eq!(titles("2026-11-13", 3), "abd");
        answer(&home, ID_A, None, "2026-11-13", "2026-11-13T09:00:00Z").unwrap();
        assert_eq!(titles("2026-11-13", 3), "bdc");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_pinned_prayer_is_shown_every_day_beside_the_daily_cap() {
        let home = scratch("pinned");
        const ID_C: &str = "cccccccccccccccccccccccccccccccc";
        const ID_D: &str = "dddddddddddddddddddddddddddddddd";
        for (title, id, at) in [("a", ID_A, "01"), ("b", ID_B, "02"), ("c", ID_C, "03"), ("d", ID_D, "04")] {
            add(&home, title, REQUEST, id, &format!("2026-11-{at}T00:00:00Z")).unwrap();
        }
        let titles = |today: &str, cap: u32| -> String {
            super::today(&load(&home).0, today, cap).iter().map(|p| p.title.as_str()).collect()
        };
        assert!(!std::fs::read_to_string(prayer_file(&home, ID_D)).unwrap().contains("pinned"));
        set_pinned(&home, ID_D, true, "2026-11-05T00:00:00Z").unwrap();
        let d = one(&home, ID_D);
        assert_eq!((d.pinned, d.updated.as_str()), (true, "2026-11-05T00:00:00Z"));
        set_pinned(&home, ID_D, true, "2026-11-06T00:00:00Z").unwrap();
        assert_eq!(one(&home, ID_D).updated, "2026-11-05T00:00:00Z", "pinning a pinned prayer was an edit");
        assert_eq!(titles("2026-11-10", 2), "dab", "the pinned prayer took a place under the cap");
        assert_eq!(titles("2026-11-10", 0), "dabc");
        for id in [ID_A, ID_B, ID_D] {
            mark_prayed(&home, id, "2026-11-10").unwrap();
        }
        assert_eq!(titles("2026-11-11", 2), "dca", "the pinned prayer was not shown the next day");
        set_pinned(&home, ID_C, true, "2026-11-11T00:00:00Z").unwrap();
        assert_eq!(titles("2026-11-11", 2), "cdab");
        answer(&home, ID_C, None, "2026-11-11", "2026-11-11T09:00:00Z").unwrap();
        assert_eq!(titles("2026-11-11", 2), "dab", "an answered prayer stayed on the day's list");
        set_pinned(&home, ID_D, false, "2026-11-12T00:00:00Z").unwrap();
        assert!(!std::fs::read_to_string(prayer_file(&home, ID_D)).unwrap().contains("pinned"));
        assert_eq!(titles("2026-11-11", 2), "ab");
        assert!(set_pinned(&home, "nobody", true, "t").is_err());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn an_answered_prayer_is_remembered_on_its_date_in_later_years() {
        let p = |answered: Option<&str>, ongoing: bool| Prayer {
            format: FORMAT.to_string(),
            id: ID_A.to_string(),
            title: "t".to_string(),
            kind: "request".to_string(),
            created: "2024-01-01T00:00:00Z".to_string(),
            updated: String::new(),
            prayed: Vec::new(),
            answered: answered.map(str::to_string),
            answer: None,
            ongoing,
            pinned: false,
            extra: Map::new(),
        };
        let a = p(Some("2025-12-20"), false);
        assert_eq!(answered_years_ago(&a, "2026-12-20"), Some(1));
        assert_eq!(answered_years_ago(&a, "2028-12-20"), Some(3));
        assert_eq!(answered_years_ago(&a, "2025-12-20"), None, "the day itself");
        assert_eq!(answered_years_ago(&a, "2026-12-19"), None);
        assert_eq!(answered_years_ago(&a, "2026-12-21"), None);
        assert_eq!(answered_years_ago(&a, "2026-11-20"), None);
        assert_eq!(answered_years_ago(&p(None, false), "2026-12-20"), None, "not answered");
        assert_eq!(answered_years_ago(&p(Some("2025-12-20"), true), "2026-12-20"), None, "archived");
        let leap = p(Some("2024-02-29"), false);
        assert_eq!(answered_years_ago(&leap, "2025-02-28"), Some(1));
        assert_eq!(answered_years_ago(&leap, "2025-03-01"), None);
        assert_eq!(answered_years_ago(&leap, "2028-02-29"), Some(4));
        assert_eq!(answered_years_ago(&leap, "2028-02-28"), None, "a leap year has the day itself");
    }

    #[test]
    fn unreadable_and_foreign_prayers_are_reported_rather_than_dropped() {
        let home = scratch("malformed");
        let d = home.join(DIR);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("truncated.json"), r#"{"format":"plumbline-prayer-v1","id":"x","title":"ha"#).unwrap();
        std::fs::write(d.join("later.json"), r#"{"format":"plumbline-prayer-v2","id":"x","title":"x","created":"t"}"#)
            .unwrap();
        add(&home, "x", REQUEST, ID_A, "t").unwrap();
        let (prayers, errs) = load(&home);
        assert_eq!(prayers.len(), 1);
        assert_eq!(errs.len(), 2, "{errs:?}");
        assert!(errs.join(" | ").contains("unknown prayer format plumbline-prayer-v2"));
        let _ = std::fs::remove_dir_all(&home);
    }
}
