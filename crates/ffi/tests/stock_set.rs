use std::path::{Path, PathBuf};

use plumbline_core::canon::{book_by_id, TOKENIZATION_VERSION};
use plumbline_core::reference::VRef;

fn stock() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../stock")
}

fn json_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else { return out };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(json_files(&p));
        } else if p.extension().is_some_and(|x| x == "json") {
            out.push(p);
        }
    }
    out.sort();
    out
}

fn check_ref(key: &str, at: &Path) {
    let r = VRef::parse_ref_key(key)
        .unwrap_or_else(|| panic!("{}: `{key}` is not a refKey the core can parse", at.display()));
    assert!(
        book_by_id(&r.book).is_some(),
        "{}: `{key}` names `{}`, which is not one of the 66 OSIS book ids",
        at.display(),
        r.book,
    );
    assert!(r.chapter >= 1 && r.verse >= 1, "{}: `{key}` has a zero chapter or verse", at.display(),);
}

#[test]
fn every_stock_tag_loads() {
    let dir = stock().join("tags");
    let files = json_files(&dir);
    assert!(!files.is_empty(), "no stock tag ships in {}", dir.display());
    for f in &files {
        let bytes = std::fs::read(f).unwrap();
        let tag: plumbline_core::tag::Tag = serde_json::from_slice(&bytes)
            .unwrap_or_else(|e| panic!("{}: the core cannot load this tag: {e}", f.display()));
        assert_eq!(
            tag.tok_version,
            TOKENIZATION_VERSION,
            "{}: tokenization stamp is stale — a loader refuses a mismatch",
            f.display(),
        );
        assert!(!tag.name.trim().is_empty(), "{}: a tag with no name", f.display());
        for m in &tag.members {
            if let plumbline_core::tag::TagTarget::Verse(v) = &m.target {
                check_ref(&v.ref_key(), f);
            }
        }
    }
}

#[test]
fn every_stock_thread_loads() {
    for f in json_files(&stock().join("threads")) {
        let bytes = std::fs::read(&f).unwrap();
        let t: plumbline_core::thread::Thread = serde_json::from_slice(&bytes)
            .unwrap_or_else(|e| panic!("{}: the core cannot load this thread: {e}", f.display()));
        assert_eq!(t.tok_version, TOKENIZATION_VERSION, "{}: tokenization stamp is stale", f.display(),);
        for e in &t.entries {
            check_ref(&e.vref.ref_key(), &f);
        }
    }
}

#[test]
fn every_stock_weave_loads() {
    let files = json_files(&stock().join("weaves"));
    assert!(!files.is_empty(), "no stock weaves ship");
    for f in &files {
        let bytes = std::fs::read(f).unwrap();
        let w: plumbline_core::weave::Weave = serde_json::from_slice(&bytes)
            .unwrap_or_else(|e| panic!("{}: the core cannot load this weave: {e}", f.display()));
        assert_eq!(w.tok_version, TOKENIZATION_VERSION, "{}: tokenization stamp is stale", f.display(),);
        assert!(!w.links.is_empty(), "{}: a weave with no links", f.display());
        for l in &w.links {
            check_ref(&l.a.ref_key(), f);
            check_ref(&l.b.ref_key(), f);
        }
    }
}

#[test]
fn a_stock_file_lands_where_its_shell_will_look_for_it() {
    for f in json_files(&stock().join("tags")) {
        let bytes = std::fs::read(&f).unwrap();
        let tag: plumbline_core::tag::Tag = serde_json::from_slice(&bytes).unwrap();
        let expected = format!("{}.json", plumbline_core::store::slug(&tag.name, "tag"));
        assert_eq!(
            f.file_name().unwrap().to_str().unwrap(),
            expected,
            "{}: a tag named {:?} must be stored as {expected}",
            f.display(),
            tag.name,
        );
    }
}
