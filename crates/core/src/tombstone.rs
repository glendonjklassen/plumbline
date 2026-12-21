use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Error;

pub const FORMAT: &str = "plumbline-tombstones-v1";

pub const REL_PATH: &str = "deleted/tombstones.json";

#[derive(Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
struct File {
    format: String,
    #[serde(default)]
    deleted: BTreeMap<String, String>,
}

pub fn path(home: impl AsRef<Path>) -> PathBuf {
    home.as_ref().join(REL_PATH)
}

pub fn parse(bytes: &[u8]) -> BTreeMap<String, String> {
    match serde_json::from_slice::<File>(bytes) {
        Ok(f) if f.format == FORMAT => f.deleted,
        _ => BTreeMap::new(),
    }
}

pub fn to_bytes(records: &BTreeMap<String, String>) -> Vec<u8> {
    let f = File { format: FORMAT.to_string(), deleted: records.clone() };
    (serde_json::to_string_pretty(&f).unwrap_or_default() + "\n").into_bytes()
}

pub fn load(home: impl AsRef<Path>) -> BTreeMap<String, String> {
    std::fs::read(path(home)).map(|b| parse(&b)).unwrap_or_default()
}

pub fn record(home: impl AsRef<Path>, keys: &[String], stamp: &str) -> Result<(), Error> {
    if keys.is_empty() {
        return Ok(());
    }
    let mut all = load(&home);
    for k in keys {
        let e = all.entry(k.clone()).or_default();
        if stamp > e.as_str() {
            *e = stamp.to_string();
        }
    }
    let text = String::from_utf8(to_bytes(&all)).map_err(|e| Error::Parse(e.to_string()))?;
    crate::store::write_atomic(path(home), &text)
}

pub fn union(a: &BTreeMap<String, String>, b: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut out = a.clone();
    for (k, v) in b {
        let e = out.entry(k.clone()).or_default();
        if v > e {
            *e = v.clone();
        }
    }
    out
}

pub fn kills(records: &BTreeMap<String, String>, key: &str, stamp: &str) -> bool {
    records.get(key).is_some_and(|d| d.as_str() > stamp)
}

pub fn stamp_after(item: &str, now: &str) -> String {
    if now > item {
        return now.to_string();
    }
    match epoch_secs(item) {
        Some(secs) => crate::civil::stamp_from_epoch_secs(secs + 1),
        None => now.to_string(),
    }
}

fn epoch_secs(stamp: &str) -> Option<i64> {
    let (date, time) = stamp.strip_suffix('Z')?.split_once('T')?;
    let days = crate::civil::date_to_days(date)?;
    let mut hms = time.split(':').map(|x| x.parse::<i64>().ok());
    let (h, m, s) = (hms.next()??, hms.next()??, hms.next()??);
    Some(days * 86_400 + h * 3_600 + m * 60 + s)
}

pub fn identity(id: Option<&str>, name: &str) -> String {
    match id {
        Some(id) if !id.is_empty() => id.to_string(),
        _ => format!("name:{}", name.trim().to_lowercase()),
    }
}

pub fn note(id: &str) -> String {
    format!("note:{id}")
}
pub fn tag(identity: &str) -> String {
    format!("tag:{identity}")
}
pub fn tag_member(tag_identity: &str, target: &str) -> String {
    format!("tagmember:{tag_identity}|{target}")
}
pub fn thread(identity: &str) -> String {
    format!("thread:{identity}")
}
pub fn weave(identity: &str) -> String {
    format!("weave:{identity}")
}
pub fn suggested(file_name: &str) -> String {
    format!("suggested:{file_name}")
}
pub fn card(file_name: &str) -> String {
    format!("card:{file_name}")
}
pub fn plan(id: &str) -> String {
    format!("plan:{id}")
}
pub fn devotional(id: &str) -> String {
    format!("devotional:{id}")
}
pub fn reading(book: &str, chapter: u16) -> String {
    format!("reading:{}|{chapter}", book.to_lowercase())
}
pub fn prayer(id: &str) -> String {
    format!("prayer:{id}")
}
pub fn hymn_favourite(id: &str) -> String {
    format!("hymnfav:{id}")
}

pub fn member_target(t: &crate::tag::TagTarget) -> String {
    match t {
        crate::tag::TagTarget::Verse(v) => format!("verse:{}", v.ref_key()),
        crate::tag::TagTarget::Concept(c) => format!("concept:{c}"),
    }
}

pub fn member_target_json(target: &Value) -> Option<String> {
    match target.get("kind")?.as_str()? {
        "verse" => Some(format!("verse:{}", target.get("ref")?.as_str()?)),
        "concept" => Some(format!("concept:{}", target.get("strongs")?.as_str()?)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_keep_the_later_stamp_and_survive_a_round_trip() {
        let home = std::env::temp_dir().join(format!("plumbline-tomb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        assert!(load(&home).is_empty());
        record(&home, &[note("a")], "2026-02-01T00:00:00Z").unwrap();
        record(&home, &[note("a"), tag("t")], "2026-01-01T00:00:00Z").unwrap();
        let all = load(&home);
        assert_eq!(all[&note("a")], "2026-02-01T00:00:00Z", "an earlier stamp must not overwrite a later one");
        assert_eq!(all[&tag("t")], "2026-01-01T00:00:00Z");
        assert_eq!(parse(&to_bytes(&all)), all);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn union_is_order_free_and_idempotent() {
        let a = BTreeMap::from([("x".to_string(), "2".to_string()), ("y".to_string(), "1".to_string())]);
        let b = BTreeMap::from([("x".to_string(), "3".to_string()), ("z".to_string(), "1".to_string())]);
        assert_eq!(union(&a, &b), union(&b, &a));
        assert_eq!(union(&union(&a, &b), &b), union(&a, &b));
        assert_eq!(union(&a, &b)["x"], "3");
    }

    #[test]
    fn a_record_kills_what_it_is_newer_than_and_spares_what_came_after() {
        let r = BTreeMap::from([(note("a"), "2026-02-01T00:00:00Z".to_string())]);
        assert!(kills(&r, &note("a"), "2026-01-01T00:00:00Z"));
        assert!(!kills(&r, &note("a"), "2026-02-01T00:00:00Z"), "a tie is a re-add within the second, and survives");
        assert!(!kills(&r, &note("a"), "2026-03-01T00:00:00Z"), "re-created after the deletion");
        assert!(!kills(&r, &note("b"), ""), "no record, nothing killed");
    }

    #[test]
    fn a_deletion_is_stamped_after_what_it_deletes() {
        let edit = "2026-02-01T10:00:00Z";
        let rec = stamp_after(edit, edit);
        assert_eq!(rec, "2026-02-01T10:00:01Z");
        let r = BTreeMap::from([(note("a"), rec)]);
        assert!(kills(&r, &note("a"), edit));
        assert_eq!(stamp_after(edit, "2026-02-01T10:00:05Z"), "2026-02-01T10:00:05Z");
        assert_eq!(stamp_after("2026-02-01T23:59:59Z", "2026-02-01T23:59:59Z"), "2026-02-02T00:00:00Z");
        assert_eq!(stamp_after("", "2026-02-01T10:00:00Z"), "2026-02-01T10:00:00Z");
    }

    #[test]
    fn a_damaged_file_is_no_records() {
        assert!(parse(b"{not json").is_empty());
        assert!(parse(br#"{"format":"something-else","deleted":{"a":"b"}}"#).is_empty());
    }

    #[test]
    fn identity_prefers_the_id_and_falls_back_to_the_name() {
        assert_eq!(identity(Some("abc"), "Grace"), "abc");
        assert_eq!(identity(None, " Grace "), "name:grace");
        assert_eq!(identity(Some(""), "Grace"), "name:grace");
    }
}
