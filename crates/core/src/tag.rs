use std::path::{Path, PathBuf};

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::reference::VRef;
use crate::Error;

const FORMAT: &str = "overlay-tag-v1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagTarget {
    Verse(VRef),
    Concept(String),
}

#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "lowercase")]
enum TargetRepr {
    Verse {
        #[serde(rename = "ref")]
        ref_key: String,
    },
    Concept {
        strongs: String,
    },
}

impl Serialize for TagTarget {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            TagTarget::Verse(v) => TargetRepr::Verse { ref_key: v.ref_key() },
            TagTarget::Concept(c) => TargetRepr::Concept { strongs: c.clone() },
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for TagTarget {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        match TargetRepr::deserialize(d)? {
            TargetRepr::Verse { ref_key } => VRef::parse_ref_key(&ref_key)
                .map(TagTarget::Verse)
                .ok_or_else(|| D::Error::custom(format!("bad target ref: {ref_key}"))),
            TargetRepr::Concept { strongs } => Ok(TagTarget::Concept(strongs)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TagMember {
    pub target: TagTarget,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub added: String,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    pub name: String,
    pub tok_version: String,
    pub created: String,
    pub id: Option<String>,
    pub updated: Option<String>,
    pub category: Option<String>,
    pub members: Vec<TagMember>,
    pub extra: Map<String, Value>,
}

#[derive(Deserialize)]
struct TagRepr {
    format: String,
    name: String,
    tokenization: String,
    created: String,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    updated: Option<String>,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    members: Vec<TagMember>,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

impl Serialize for Tag {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut m = s.serialize_map(None)?;
        m.serialize_entry("format", FORMAT)?;
        m.serialize_entry("name", &self.name)?;
        m.serialize_entry("tokenization", &self.tok_version)?;
        m.serialize_entry("created", &self.created)?;
        if let Some(id) = &self.id {
            m.serialize_entry("id", id)?;
        }
        if let Some(updated) = &self.updated {
            m.serialize_entry("updated", updated)?;
        }
        if let Some(category) = &self.category {
            m.serialize_entry("category", category)?;
        }
        m.serialize_entry("members", &self.members)?;
        for (k, v) in &self.extra {
            m.serialize_entry(k, v)?;
        }
        m.end()
    }
}

impl<'de> Deserialize<'de> for Tag {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let r = TagRepr::deserialize(d)?;
        if r.format != FORMAT {
            return Err(D::Error::custom(format!("unknown tag format: {}", r.format)));
        }
        let mut extra = r.extra;
        extra.remove("color");
        extra.remove("highlights");
        Ok(Tag {
            name: r.name,
            tok_version: r.tokenization,
            created: r.created,
            id: r.id,
            updated: r.updated,
            category: r.category.map(|c| c.trim().to_string()).filter(|c| !c.is_empty()),
            members: r.members,
            extra,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoadedTag {
    pub file: PathBuf,
    pub tag: Tag,
}

impl Tag {
    pub fn member_of(&self, target: &TagTarget) -> bool {
        self.members.iter().any(|m| &m.target == target)
    }
}

pub fn tags_with<'a>(target: &TagTarget, tags: &'a [LoadedTag]) -> Vec<&'a LoadedTag> {
    tags.iter().filter(|lt| lt.tag.member_of(target)).collect()
}

pub fn load_tags(home: impl AsRef<Path>) -> (Vec<LoadedTag>, Vec<String>) {
    let dir = home.as_ref().join("tags");
    let mut files: Vec<PathBuf> = match std::fs::read_dir(&dir) {
        Ok(entries) => {
            entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect()
        }
        Err(_) => Vec::new(),
    };
    files.sort();

    let mut loaded = Vec::new();
    let mut errors = Vec::new();
    for path in files {
        match std::fs::read(&path) {
            Err(e) => errors.push(format!("{}: {e}", path.display())),
            Ok(bytes) => match serde_json::from_slice::<Tag>(&bytes) {
                Ok(tag) => loaded.push(LoadedTag { file: path, tag }),
                Err(e) => errors.push(format!("{}: {e}", path.display())),
            },
        }
    }
    loaded.sort_by_key(|a| a.tag.name.to_lowercase());
    let loaded = crate::store::resolve_duplicate_ids(loaded, |lt| lt.tag.id.as_deref(), |lt| lt.tag.updated.as_deref());
    (loaded, errors)
}

pub fn to_json(tag: &Tag) -> Result<String, Error> {
    serde_json::to_string_pretty(tag).map(|s| s + "\n").map_err(|e| Error::Parse(e.to_string()))
}

pub fn tag_file(home: impl AsRef<Path>, name: &str) -> PathBuf {
    home.as_ref().join("tags").join(format!("{}.json", crate::store::slug(name, "tag")))
}

pub fn write_tag(path: impl AsRef<Path>, tag: &Tag, now: &str) -> Result<(), Error> {
    let mut stamped = tag.clone();
    stamped.updated = Some(now.to_string());
    if stamped.id.is_none() {
        stamped.id = Some(crate::store::new_id());
    }
    crate::store::write_atomic(path, &to_json(&stamped)?)
}

pub fn add_member(
    home: impl AsRef<Path>,
    loaded: &[LoadedTag],
    name: &str,
    tok_version: &str,
    target: TagTarget,
    note: Option<String>,
    added: &str,
) -> Result<PathBuf, Error> {
    let member = TagMember { target: target.clone(), note, added: added.to_string(), extra: Map::new() };
    let wanted = name.trim().to_lowercase();
    let path = tag_file(&home, name);
    let named = !crate::store::slug(name, "").is_empty();
    let existing = loaded
        .iter()
        .find(|lt| lt.tag.name.to_lowercase() == wanted)
        .or_else(|| loaded.iter().find(|lt| named && lt.file == path));
    if let Some(lt) = existing {
        if lt.tag.member_of(&target) {
            return Ok(lt.file.clone());
        }
        let mut tag = lt.tag.clone();
        tag.members.push(member);
        write_tag(&lt.file, &tag, added)?;
        Ok(lt.file.clone())
    } else {
        if path.exists() {
            return Err(Error::Corpus(format!(
                "{} exists but could not be read — refusing to overwrite",
                path.display()
            )));
        }
        let tag = Tag {
            name: name.trim().to_string(),
            tok_version: tok_version.to_string(),
            created: added.to_string(),
            id: None,
            updated: None,
            category: None,
            members: vec![member],
            extra: crate::i18n::stamped_extra(),
        };
        write_tag(&path, &tag, added)?;
        Ok(path)
    }
}

pub fn remove_member(lt: &LoadedTag, target: &TagTarget, now: &str) -> Result<(), Error> {
    let mut tag = lt.tag.clone();
    tag.members.retain(|m| &m.target != target);
    write_tag(&lt.file, &tag, now)
}

pub fn remove_tag(loaded: &[LoadedTag], name: &str) -> Result<bool, Error> {
    let wanted = name.trim().to_lowercase();
    let Some(lt) = loaded.iter().find(|lt| lt.tag.name.to_lowercase() == wanted) else {
        return Ok(false);
    };
    match std::fs::remove_file(&lt.file) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(Error::Io { path: lt.file.display().to_string(), source: e }),
    }
}

pub fn rename_tag(
    home: impl AsRef<Path>,
    loaded: &[LoadedTag],
    from: &str,
    to: &str,
    now: &str,
) -> Result<bool, Error> {
    let to = to.trim();
    if to.is_empty() {
        return Err(Error::Parse("a tag needs a name".into()));
    }
    let wanted = from.trim().to_lowercase();
    let Some(lt) = loaded.iter().find(|lt| lt.tag.name.to_lowercase() == wanted) else {
        return Ok(false);
    };
    if loaded.iter().any(|o| o.tag.name.to_lowercase() == to.to_lowercase() && o.file != lt.file) {
        return Err(Error::Parse(format!("a tag called “{to}” already exists")));
    }

    let mut renamed = lt.tag.clone();
    renamed.name = to.to_string();
    let dest = tag_file(&home, to);
    write_tag(&dest, &renamed, now)?;
    if dest != lt.file {
        match std::fs::remove_file(&lt.file) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(Error::Io { path: lt.file.display().to_string(), source: e }),
        }
    }
    Ok(true)
}

pub fn set_tag_category(loaded: &[LoadedTag], name: &str, category: Option<&str>, now: &str) -> Result<bool, Error> {
    let wanted = name.trim().to_lowercase();
    let Some(lt) = loaded.iter().find(|lt| lt.tag.name.to_lowercase() == wanted) else {
        return Ok(false);
    };
    let cat = category.map(str::trim).filter(|c| !c.is_empty()).map(str::to_string);
    if lt.tag.category == cat {
        return Ok(true);
    }
    let mut tag = lt.tag.clone();
    tag.category = cat;
    write_tag(&lt.file, &tag, now)?;
    Ok(true)
}

pub fn merge_tags(loaded: &[LoadedTag], from: &str, into: &str, now: &str) -> Result<usize, Error> {
    let a = from.trim().to_lowercase();
    let b = into.trim().to_lowercase();
    if a == b {
        return Err(Error::Parse("a tag cannot be merged into itself".into()));
    }
    let Some(src) = loaded.iter().find(|lt| lt.tag.name.to_lowercase() == a) else {
        return Err(Error::Parse(format!("no tag called “{}”", from.trim())));
    };
    let Some(dst) = loaded.iter().find(|lt| lt.tag.name.to_lowercase() == b) else {
        return Err(Error::Parse(format!("no tag called “{}”", into.trim())));
    };

    let mut merged = dst.tag.clone();
    let mut moved = 0;
    for m in &src.tag.members {
        if merged.members.iter().any(|have| have.target == m.target) {
            continue;
        }
        merged.members.push(m.clone());
        moved += 1;
    }
    write_tag(&dst.file, &merged, now)?;
    match std::fs::remove_file(&src.file) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(Error::Io { path: src.file.display().to_string(), source: e }),
    }
    Ok(moved)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r##"{
      "format":"overlay-tag-v1","name":"Messianic","color":"#8844aa",
      "tokenization":"kjv1769-tok2","created":"2026-07-01T00:00:00Z",
      "members":[
        {"target":{"kind":"verse","ref":"Isa 53:5"},"added":"2026-07-01T00:00:00Z"},
        {"target":{"kind":"concept","strongs":"G5547"},"note":"Christ","added":"2026-07-01T00:00:00Z"}
      ]}"##;

    #[test]
    fn parses_tag_with_both_target_kinds() {
        let t: Tag = serde_json::from_str(SAMPLE).unwrap();
        assert_eq!(t.name, "Messianic");
        assert_eq!(t.members.len(), 2);
        assert_eq!(t.members[0].target, TagTarget::Verse(VRef::new("Isa", 53, 5)));
        assert_eq!(t.members[1].target, TagTarget::Concept("G5547".into()));
    }

    #[test]
    fn membership_queries() {
        let t: Tag = serde_json::from_str(SAMPLE).unwrap();
        assert!(t.member_of(&TagTarget::Verse(VRef::new("Isa", 53, 5))));
        assert!(!t.member_of(&TagTarget::Verse(VRef::new("Isa", 53, 6))));
        let lt = LoadedTag { file: "x".into(), tag: t };
        let hits = tags_with(&TagTarget::Concept("G5547".into()), std::slice::from_ref(&lt));
        assert_eq!(hits.len(), 1);
    }

    #[test]
    fn roundtrips_through_json() {
        let t: Tag = serde_json::from_str(SAMPLE).unwrap();
        let back: Tag = serde_json::from_str(&to_json(&t).unwrap()).unwrap();
        assert_eq!(t, back);
    }

    #[test]
    fn add_dedupes_remove_and_reload() {
        let home = std::env::temp_dir().join(format!("plumbline-tag-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let isa = TagTarget::Verse(VRef::new("Isa", 53, 5));
        let concept = TagTarget::Concept("G5547".into());

        let (loaded, _) = load_tags(&home);
        add_member(&home, &loaded, "Messianic", "kjv1769-tok2", isa.clone(), None, "2026-01-01T00:00:00Z").unwrap();
        let (loaded, _) = load_tags(&home);
        add_member(&home, &loaded, "messianic", "kjv1769-tok2", isa.clone(), None, "2026-01-02T00:00:00Z").unwrap();
        let (loaded, _) = load_tags(&home);
        add_member(
            &home,
            &loaded,
            "Messianic",
            "kjv1769-tok2",
            concept.clone(),
            Some("Christ".into()),
            "2026-01-03T00:00:00Z",
        )
        .unwrap();

        let (loaded, errs) = load_tags(&home);
        assert!(errs.is_empty());
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].tag.members.len(), 2);

        remove_member(&loaded[0], &isa, "2026-07-30T00:00:00Z").unwrap();
        let (loaded, _) = load_tags(&home);
        assert_eq!(loaded[0].tag.members.len(), 1);
        assert_eq!(loaded[0].tag.members[0].target, concept);

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn adding_the_same_tag_twice_is_adding_it_once() {
        let home = std::env::temp_dir().join(format!("plumbline-tag-twice-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let john = TagTarget::Verse(VRef::new("John", 3, 16));
        let add = |name: &str, note: Option<&str>, at: &str| {
            let (loaded, _) = load_tags(&home);
            add_member(&home, &loaded, name, "kjv1769-tok2", john.clone(), note.map(str::to_string), at).unwrap()
        };
        let file = add("Faith", Some("first"), "2026-01-01T00:00:00Z");
        let before = std::fs::read(&file).unwrap();
        for name in ["Faith", " faith ", "FAITH", "faith!"] {
            assert_eq!(add(name, Some("second"), "2026-02-02T00:00:00Z"), file, "{name}");
            assert_eq!(std::fs::read(&file).unwrap(), before, "{name}");
        }
        let (loaded, errs) = load_tags(&home);
        assert!(errs.is_empty());
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].tag.members.len(), 1);
        let _ = std::fs::remove_dir_all(&home);
    }

    fn two_tags(tag: &str) -> std::path::PathBuf {
        let home = std::env::temp_dir().join(format!("plumbline-tag-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("tags")).unwrap();
        for (name, book) in [("Grace", "Eph"), ("Mercy", "Ps")] {
            let (loaded, _) = load_tags(&home);
            add_member(
                &home,
                &loaded,
                name,
                "kjv1769-tok2",
                TagTarget::Verse(VRef::new(book, 2, 8)),
                None,
                "2026-01-01T00:00:00Z",
            )
            .unwrap();
        }
        home
    }

    #[test]
    fn a_rename_keeps_the_tag_s_identity() {
        let home = two_tags("rename");
        let (loaded, _) = load_tags(&home);
        let before = loaded.iter().find(|lt| lt.tag.name == "Grace").unwrap().tag.id.clone();
        assert!(before.is_some(), "the fixture's tag has an id to keep");

        assert!(rename_tag(&home, &loaded, "grace", "Unmerited favour", "2026-08-14T00:00:00Z").unwrap());

        let (after, errs) = load_tags(&home);
        assert!(errs.is_empty(), "{errs:?}");
        assert_eq!(after.len(), 2, "a rename is not a copy — the old file is gone");
        let moved = after.iter().find(|lt| lt.tag.name == "Unmerited favour").expect("renamed");
        assert_eq!(moved.tag.id, before, "a rename keeps the identity; the name is only a label");
        assert_eq!(moved.tag.members.len(), 1, "and keeps its members");
    }

    #[test]
    fn renaming_onto_another_tag_is_refused_because_that_would_be_a_merge() {
        let home = two_tags("rename-clash");
        let (loaded, _) = load_tags(&home);
        assert!(rename_tag(&home, &loaded, "Grace", "mercy", "2026-08-14T00:00:00Z").is_err());
        let (after, _) = load_tags(&home);
        assert_eq!(after.len(), 2, "nothing was touched");
    }

    #[test]
    fn a_case_only_rename_rewrites_in_place_and_does_not_delete_itself() {
        let home = two_tags("rename-case");
        let (loaded, _) = load_tags(&home);
        assert!(rename_tag(&home, &loaded, "Grace", "GRACE", "2026-08-14T00:00:00Z").unwrap());
        let (after, errs) = load_tags(&home);
        assert!(errs.is_empty());
        assert_eq!(after.len(), 2, "the tag still exists");
        assert!(after.iter().any(|lt| lt.tag.name == "GRACE"));
    }

    #[test]
    fn a_blank_name_and_an_unknown_tag_are_both_refused() {
        let home = two_tags("rename-bad");
        let (loaded, _) = load_tags(&home);
        assert!(rename_tag(&home, &loaded, "Grace", "   ", "2026-08-14T00:00:00Z").is_err());
        assert!(!rename_tag(&home, &loaded, "Nonesuch", "Whatever", "2026-08-14T00:00:00Z").unwrap());
    }

    #[test]
    fn a_merge_moves_members_and_deletes_the_source() {
        let home = two_tags("merge");
        let (loaded, _) = load_tags(&home);
        let moved = merge_tags(&loaded, "Mercy", "Grace", "2026-08-14T00:00:00Z").unwrap();
        assert_eq!(moved, 1);

        let (after, errs) = load_tags(&home);
        assert!(errs.is_empty(), "{errs:?}");
        assert_eq!(after.len(), 1, "the source tag is gone");
        let kept = &after[0];
        assert_eq!(kept.tag.name, "Grace");
        assert_eq!(kept.tag.members.len(), 2, "both verses ended up in the survivor");
    }

    #[test]
    fn a_verse_in_both_tags_stays_one_member_and_keeps_the_survivor_s_note() {
        let home = two_tags("merge-dupe");
        let shared = TagTarget::Verse(VRef::new("John", 3, 16));
        let (loaded, _) = load_tags(&home);
        add_member(
            &home,
            &loaded,
            "Grace",
            "kjv1769-tok2",
            shared.clone(),
            Some("keep me".into()),
            "2026-02-01T00:00:00Z",
        )
        .unwrap();
        let (loaded, _) = load_tags(&home);
        add_member(
            &home,
            &loaded,
            "Mercy",
            "kjv1769-tok2",
            shared.clone(),
            Some("discard".into()),
            "2026-02-02T00:00:00Z",
        )
        .unwrap();

        let (loaded, _) = load_tags(&home);
        let moved = merge_tags(&loaded, "Mercy", "Grace", "2026-08-14T00:00:00Z").unwrap();
        assert_eq!(moved, 1, "only the verse that was NOT already there moves");

        let (after, _) = load_tags(&home);
        let kept = after.iter().find(|lt| lt.tag.name == "Grace").unwrap();
        let dupes = kept.tag.members.iter().filter(|m| m.target == shared).count();
        assert_eq!(dupes, 1, "membership is identity by target, not a list to append to");
        let note = kept.tag.members.iter().find(|m| m.target == shared).unwrap().note.clone();
        assert_eq!(note.as_deref(), Some("keep me"));
    }

    #[test]
    fn a_category_is_set_trimmed_cleared_and_survives_the_file() {
        let home = two_tags("category");
        let (loaded, _) = load_tags(&home);
        assert!(!set_tag_category(&loaded, "no such tag", Some("Doctrine"), "2026-08-18T00:00:00Z").unwrap());
        assert!(set_tag_category(&loaded, "grace", Some("  Doctrine "), "2026-08-18T00:00:00Z").unwrap());

        let (loaded, _) = load_tags(&home);
        let grace = loaded.iter().find(|lt| lt.tag.name == "Grace").unwrap();
        assert_eq!(grace.tag.category.as_deref(), Some("Doctrine"));
        assert!(std::fs::read_to_string(&grace.file).unwrap().contains("Doctrine"), "the file carries the key");
        assert!(
            loaded.iter().find(|lt| lt.tag.name == "Mercy").unwrap().tag.category.is_none(),
            "only the tag that was filed"
        );

        let before = std::fs::read(&grace.file).unwrap();
        assert!(set_tag_category(&loaded, "Grace", Some("Doctrine"), "2027-01-01T00:00:00Z").unwrap());
        assert_eq!(std::fs::read(&grace.file).unwrap(), before, "same category = no rewrite");

        assert!(set_tag_category(&loaded, "Grace", Some("   "), "2026-08-18T01:00:00Z").unwrap());
        let (loaded, _) = load_tags(&home);
        let grace = loaded.iter().find(|lt| lt.tag.name == "Grace").unwrap();
        assert_eq!(grace.tag.category, None);
        assert!(!std::fs::read_to_string(&grace.file).unwrap().contains("category"));
    }

    #[test]
    fn merging_a_tag_into_itself_is_refused_rather_than_deleting_it() {
        let home = two_tags("merge-self");
        let (loaded, _) = load_tags(&home);
        assert!(merge_tags(&loaded, "Grace", "grace", "2026-08-14T00:00:00Z").is_err());
        let (after, _) = load_tags(&home);
        assert_eq!(after.len(), 2, "both tags survive");
        assert!(after.iter().any(|lt| lt.tag.name == "Grace"));
    }

    #[test]
    fn merging_an_unknown_tag_touches_nothing() {
        let home = two_tags("merge-missing");
        let (loaded, _) = load_tags(&home);
        assert!(merge_tags(&loaded, "Nonesuch", "Grace", "2026-08-14T00:00:00Z").is_err());
        assert!(merge_tags(&loaded, "Grace", "Nonesuch", "2026-08-14T00:00:00Z").is_err());
        let (after, _) = load_tags(&home);
        assert_eq!(after.len(), 2);
    }

    #[test]
    fn remove_tag_deletes_the_file_and_misses_are_no_ops() {
        let home = std::env::temp_dir().join(format!("plumbline-tag-rm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let isa = TagTarget::Verse(VRef::new("Isa", 53, 5));

        let (loaded, _) = load_tags(&home);
        add_member(&home, &loaded, "Messianic", "kjv1769-tok2", isa, None, "2026-01-01T00:00:00Z").unwrap();

        let (loaded, _) = load_tags(&home);
        assert!(remove_tag(&loaded, "messianic").unwrap());
        let (loaded, errs) = load_tags(&home);
        assert!(errs.is_empty());
        assert!(loaded.is_empty(), "the tag file is gone");

        assert!(!remove_tag(&loaded, "Messianic").unwrap());

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_tag_file_from_before_highlights_were_removed_still_loads() {
        let old = r##"{
          "format":"overlay-tag-v1",
          "name":"Mercy",
          "color":"#f6e0a0",
          "tokenization":"kjv1769-tok2",
          "created":"2026-01-01T00:00:00Z",
          "members":[{"target":{"kind":"verse","ref":"John 3:16"},"added":"2026-01-01T00:00:00Z"}],
          "highlights":[{"startRef":"John 3:16","startTok":0,"endRef":"John 3:16","endTok":5}]
        }"##;
        let t: Tag = serde_json::from_str(old).unwrap();
        assert_eq!(t.name, "Mercy");
        assert_eq!(t.members.len(), 1, "the members are the tag; they must survive");

        let round = to_json(&t).unwrap();
        assert!(!round.contains("color"), "colour is gone: {round}");
        assert!(!round.contains("highlights"), "highlights are gone: {round}");
        let again: Tag = serde_json::from_str(&round).unwrap();
        assert_eq!(again, t);
    }

    #[test]
    fn a_tag_keeps_the_keys_of_a_later_build() {
        let home = std::env::temp_dir().join(format!("plumbline-tag-forward-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let path = tag_file(&home, "Messianic");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            r#"{
              "format":"overlay-tag-v1","name":"Messianic",
              "tokenization":"kjv1769-tok2","created":"2026-07-01T00:00:00Z",
              "members":[
                {"target":{"kind":"verse","ref":"Isa 53:5"},"added":"2026-07-01T00:00:00Z",
                 "pinned":true,"source":{"by":"reader","at":"2026-08-01"}}
              ],
              "colophon":"9f2c1d","shared":{"with":"study group"},"aliases":["Christ","Messiah"]
            }"#,
        )
        .unwrap();

        let (loaded, errs) = load_tags(&home);
        assert!(errs.is_empty(), "{errs:?}");
        add_member(
            &home,
            &loaded,
            "Messianic",
            "kjv1769-tok2",
            TagTarget::Concept("G5547".into()),
            None,
            "2026-09-01T00:00:00Z",
        )
        .unwrap();

        let back: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(back["members"].as_array().unwrap().len(), 2, "the add itself must land");
        assert_eq!(back["colophon"], "9f2c1d", "an unknown scalar was stripped");
        assert_eq!(back["shared"], serde_json::json!({"with":"study group"}), "an unknown object was stripped");
        assert_eq!(back["aliases"], serde_json::json!(["Christ", "Messiah"]), "an unknown array was stripped");
        assert_eq!(back["members"][0]["pinned"], true, "a member's unknown scalar was stripped");
        assert_eq!(
            back["members"][0]["source"],
            serde_json::json!({"by":"reader","at":"2026-08-01"}),
            "a member's unknown object was stripped"
        );
        assert_eq!(
            back["members"][1],
            serde_json::json!({"target":{"kind":"concept","strongs":"G5547"},"added":"2026-09-01T00:00:00Z"})
        );

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_tag_with_no_unknown_keys_is_written_exactly_as_before() {
        let t: Tag = serde_json::from_str(SAMPLE).unwrap();
        assert_eq!(
            to_json(&t).unwrap(),
            r#"{
  "format": "overlay-tag-v1",
  "name": "Messianic",
  "tokenization": "kjv1769-tok2",
  "created": "2026-07-01T00:00:00Z",
  "members": [
    {
      "target": {
        "kind": "verse",
        "ref": "Isa 53:5"
      },
      "added": "2026-07-01T00:00:00Z"
    },
    {
      "target": {
        "kind": "concept",
        "strongs": "G5547"
      },
      "note": "Christ",
      "added": "2026-07-01T00:00:00Z"
    }
  ]
}
"#
        );
    }

    fn id_home(tag: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("plumbline-tagid-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        home
    }

    fn read_json(path: &Path) -> Value {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    #[test]
    fn a_tag_from_before_ids_gains_one_on_first_save_and_loses_nothing() {
        let home = id_home("upgrade");
        let path = tag_file(&home, "Messianic");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, SAMPLE).unwrap();

        let (loaded, errs) = load_tags(&home);
        assert!(errs.is_empty(), "{errs:?}");
        assert_eq!(loaded[0].tag.id, None, "the file on disk has no id yet");

        add_member(
            &home,
            &loaded,
            "Messianic",
            "kjv1769-tok2",
            TagTarget::Verse(VRef::new("Rom", 1, 3)),
            None,
            "2026-08-01T09:00:00Z",
        )
        .unwrap();

        let back = read_json(&path);
        let id = back["id"].as_str().expect("no id was assigned on save");
        assert_eq!(id.len(), 32, "an id is 32 hex chars: {id}");
        assert!(id.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()), "lowercase hex only: {id}");
        assert_eq!(back["updated"], "2026-08-01T09:00:00Z", "updated is the mutation's own stamp");
        assert_eq!(back["created"], "2026-07-01T00:00:00Z");
        assert_eq!(back["members"].as_array().unwrap().len(), 3);
        assert_eq!(back["name"], "Messianic");

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_second_save_moves_updated_and_keeps_the_id() {
        let home = id_home("stable");
        let target = TagTarget::Verse(VRef::new("Isa", 53, 5));
        let (loaded, _) = load_tags(&home);
        let path =
            add_member(&home, &loaded, "Mercy", "kjv1769-tok2", target.clone(), None, "2026-08-01T00:00:00Z").unwrap();
        let first = read_json(&path);

        let (loaded, _) = load_tags(&home);
        remove_member(&loaded[0], &target, "2026-08-02T00:00:00Z").unwrap();
        let second = read_json(&path);

        assert_eq!(first["id"], second["id"], "the id changed between two saves");
        assert_eq!(first["updated"], "2026-08-01T00:00:00Z");
        assert_eq!(second["updated"], "2026-08-02T00:00:00Z", "updated did not move on a mutating save");

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn an_id_this_build_did_not_mint_is_left_alone() {
        let home = id_home("foreign");
        let path = tag_file(&home, "Mercy");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            r#"{"format":"overlay-tag-v1","name":"Mercy","tokenization":"kjv1769-tok2",
                "created":"2026-07-01T00:00:00Z","id":"NOT-32-HEX","members":[]}"#,
        )
        .unwrap();

        let (loaded, _) = load_tags(&home);
        add_member(
            &home,
            &loaded,
            "Mercy",
            "kjv1769-tok2",
            TagTarget::Concept("G26".into()),
            None,
            "2026-08-01T00:00:00Z",
        )
        .unwrap();
        assert_eq!(read_json(&path)["id"], "NOT-32-HEX");

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_tag_written_under_a_new_name_keeps_its_id() {
        let home = id_home("rename");
        let (loaded, _) = load_tags(&home);
        let old = add_member(
            &home,
            &loaded,
            "Mercy",
            "kjv1769-tok2",
            TagTarget::Verse(VRef::new("Isa", 53, 5)),
            None,
            "2026-08-01T00:00:00Z",
        )
        .unwrap();

        let (loaded, _) = load_tags(&home);
        let mut renamed = loaded[0].tag.clone();
        renamed.name = "Loving-kindness".to_string();
        let new = tag_file(&home, &renamed.name);
        assert_ne!(new, old, "the slug should change with the name");
        write_tag(&new, &renamed, "2026-08-02T00:00:00Z").unwrap();

        assert_eq!(read_json(&new)["id"], read_json(&old)["id"], "the rename lost the identity");
        assert!(old.exists(), "load-and-save must not delete the old file — that is the reader's data");

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn duplicate_ids_keep_the_newer_and_load_deletes_nothing() {
        let home = id_home("dup");
        let dir = home.join("tags");
        std::fs::create_dir_all(&dir).unwrap();
        let one = |name: &str, id: &str, updated: &str, members: &str| {
            format!(
                r#"{{"format":"overlay-tag-v1","name":"{name}","tokenization":"kjv1769-tok2",
                    "created":"2026-07-01T00:00:00Z","id":"{id}",
                    "updated":"{updated}","members":[{members}]}}"#
            )
        };
        const A: &str = "aaaaaaaaaaaaaaaabbbbbbbbbbbbbbbb";
        const B: &str = "ccccccccccccccccdddddddddddddddd";
        let member = r#"{"target":{"kind":"verse","ref":"Isa 53:5"},"added":"2026-08-02T00:00:00Z"}"#;
        let files = [
            ("alms.json", one("Alms", A, "2026-08-01T00:00:00Z", "")),
            ("zeal.json", one("Zeal", A, "2026-08-02T00:00:00Z", member)),
            ("balm.json", one("Balm", B, "2026-08-02T00:00:00Z", member)),
            ("yoke.json", one("Yoke", B, "2026-08-01T00:00:00Z", "")),
        ];
        for (file, body) in &files {
            std::fs::write(dir.join(file), body).unwrap();
        }

        let (loaded, errs) = load_tags(&home);
        assert!(errs.is_empty(), "{errs:?}");
        let names: Vec<&str> = loaded.iter().map(|lt| lt.tag.name.as_str()).collect();
        assert_eq!(names, ["Balm", "Zeal"], "each pair should present as its newer copy alone");
        for lt in &loaded {
            assert_eq!(lt.tag.members.len(), 1, "{} kept the wrong copy's members", lt.tag.name);
        }
        for (file, _) in &files {
            assert!(dir.join(file).exists(), "load deleted {file}");
        }

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn tags_without_ids_are_all_kept() {
        let home = id_home("noids");
        let dir = home.join("tags");
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["Mercy", "Messianic", "Wisdom"] {
            std::fs::write(
                dir.join(format!("{}.json", crate::store::slug(name, "tag"))),
                format!(
                    r#"{{"format":"overlay-tag-v1","name":"{name}","tokenization":"kjv1769-tok2",
                        "created":"2026-07-01T00:00:00Z","members":[]}}"#
                ),
            )
            .unwrap();
        }
        let (loaded, _) = load_tags(&home);
        assert_eq!(loaded.len(), 3);
        let _ = std::fs::remove_dir_all(&home);
    }
}
