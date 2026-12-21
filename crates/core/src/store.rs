use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::Error;

pub fn write_atomic(path: impl AsRef<Path>, contents: &str) -> Result<(), Error> {
    write_atomic_bytes(path, contents.as_bytes())
}

pub fn write_atomic_bytes(path: impl AsRef<Path>, bytes: &[u8]) -> Result<(), Error> {
    let path = path.as_ref();
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| io_err(parent, e))?;
        }
    }

    let tmp = temp_sibling(path);
    {
        let mut f = File::create(&tmp).map_err(|e| io_err(&tmp, e))?;
        f.write_all(bytes).map_err(|e| io_err(&tmp, e))?;
        f.sync_all().map_err(|e| io_err(&tmp, e))?;
    }
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        io_err(path, e)
    })
}

fn temp_sibling(path: &Path) -> PathBuf {
    let name = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "out".to_string());
    let tmp_name = format!(".{name}.{}.tmp", temp_discriminator());
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.join(tmp_name),
        _ => PathBuf::from(tmp_name),
    }
}

pub fn is_temp_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix('.') else { return false };
    let Some(rest) = rest.strip_suffix(".tmp") else { return false };
    let Some((stem, disc)) = rest.rsplit_once('.') else { return false };
    !stem.is_empty() && !disc.is_empty() && disc.bytes().all(|b| b.is_ascii_digit())
}

#[cfg(not(target_arch = "wasm32"))]
fn temp_discriminator() -> u64 {
    std::process::id() as u64
}

#[cfg(target_arch = "wasm32")]
fn temp_discriminator() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

pub fn slug(name: &str, fallback: &str) -> String {
    let cleaned: String =
        name.trim().to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    let s = cleaned.split_whitespace().collect::<Vec<_>>().join("-");
    if s.is_empty() {
        fallback.to_string()
    } else {
        s
    }
}

pub fn new_id() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut out = String::with_capacity(32);
    for _ in 0..2 {
        let mut h = RandomState::new().build_hasher();
        h.write(b"plumbline-id");
        out.push_str(&format!("{:016x}", h.finish()));
    }
    out
}

pub(crate) fn resolve_duplicate_ids<T>(
    items: Vec<T>,
    id_of: impl Fn(&T) -> Option<&str>,
    updated_of: impl Fn(&T) -> Option<&str>,
) -> Vec<T> {
    use std::collections::HashMap;
    let mut best: HashMap<&str, usize> = HashMap::new();
    for (i, it) in items.iter().enumerate() {
        let Some(id) = id_of(it) else { continue };
        match best.get(id) {
            Some(&j) if updated_of(&items[j]).unwrap_or("") >= updated_of(it).unwrap_or("") => {}
            _ => {
                best.insert(id, i);
            }
        }
    }
    let keep: std::collections::HashSet<usize> = best.into_values().collect();
    items.into_iter().enumerate().filter(|(i, it)| id_of(it).is_none() || keep.contains(i)).map(|(_, it)| it).collect()
}

pub fn move_damaged_aside(path: &Path, bytes: &[u8]) {
    if bytes.trim_ascii().is_empty() {
        return;
    }
    let mut name = match path.file_name() {
        Some(n) => n.to_os_string(),
        None => return,
    };
    name.push(".bad");
    let bad = path.with_file_name(name);
    if bad.exists() {
        return;
    }
    let _ = std::fs::rename(path, &bad);
}

fn io_err(path: &Path, source: std::io::Error) -> Error {
    Error::Io { path: path.display().to_string(), source }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("plumbline-store-{}-{tag}", std::process::id()))
    }

    #[test]
    fn writes_creating_dirs_then_replaces() {
        let dir = scratch("atomic");
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("sub").join("thing.json");

        write_atomic(&path, "first").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "first");

        write_atomic(&path, "second").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "second");
        let leftovers: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "temp files should be gone");

        let _ = fs::remove_dir_all(&dir);
    }

    fn thread_json(name: &str) -> String {
        format!(
            r#"{{"format":"overlay-thread-v1","name":"{name}","tokenization":"kjv1769-tok2","notes":"","entries":[],"created":"2026-07-29T00:00:00Z"}}"#
        )
    }

    #[test]
    fn every_name_the_writer_mints_is_recognised() {
        for target in [
            "threads/romans-road.json",
            "notes/Gen.1.7.json",
            ".config/plumbline/config.json",
            "data/kjv.jsonl.idxcache",
            "out",
        ] {
            let tmp = temp_sibling(Path::new(target));
            let name = tmp.file_name().unwrap().to_string_lossy().into_owned();
            assert!(
                is_temp_name(&name),
                "temp_sibling minted {name}, which the rule does not recognise — \
                 a stranded one would ride into every backup"
            );
        }
    }

    #[test]
    fn nothing_the_reader_owns_looks_like_a_temp() {
        for kept in [
            "romans-road.json",
            "config.json",
            ".config",
            "config.json.bad",
            ".mine.json",
            "notes.tmp",
            ".summer.tmp",
            ".summer.json.tmp",
            ".summer.json.v2.tmp",
            ".tmp",
            ".1.tmp",
            "romans-road.json.4242.tmp",
        ] {
            assert!(!is_temp_name(kept), "{kept} is the reader's, and the rule would drop it");
        }

        for dropped in [".romans-road.json.4242.tmp", ".config.json.0.tmp", ".out.9.tmp"] {
            assert!(is_temp_name(dropped), "{dropped} is a stranded temp and must be dropped");
        }
    }

    #[test]
    fn a_stranded_temp_is_not_enumerated() {
        let home = scratch("stranded");
        let _ = fs::remove_dir_all(&home);
        let threads = home.join("threads");
        write_atomic(threads.join("romans-road.json"), &thread_json("Romans Road")).unwrap();
        write_atomic(threads.join(".romans-road.json.4242.tmp"), &thread_json("Stranded copy")).unwrap();
        write_atomic(threads.join(".mine.json"), &thread_json("Mine")).unwrap();

        let (loaded, errors) = crate::thread::load_threads(&home);
        let names: Vec<&str> = loaded.iter().map(|lt| lt.thread.name.as_str()).collect();
        assert_eq!(names, ["Mine", "Romans Road"], "a stranded temp was enumerated as a thread");
        assert!(errors.is_empty(), "the temp must not even be read: {errors:?}");

        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn a_stranded_temp_does_not_reach_a_backup() {
        let home = scratch("backup");
        let _ = fs::remove_dir_all(&home);
        for (rel, body) in [
            ("threads/romans-road.json", thread_json("Romans Road")),
            ("threads/.romans-road.json.4242.tmp", thread_json("Stranded copy")),
            ("threads/.mine.json", thread_json("Mine")),
            ("threads/summer.tmp", "not ours to judge".to_string()),
            (".config/plumbline/config.json", "{}".to_string()),
            (".config/plumbline/config.json.bad", "{ not json".to_string()),
        ] {
            write_atomic(home.join(rel), &body).unwrap();
        }

        let mut shipped = walk_for_backup(&home, &home);
        shipped.sort();
        assert_eq!(
            shipped,
            [
                ".config/plumbline/config.json",
                ".config/plumbline/config.json.bad",
                "threads/.mine.json",
                "threads/romans-road.json",
                "threads/summer.tmp",
            ],
            "the backup shipped the wrong set — a temp got in, or the reader's own went missing"
        );

        let _ = fs::remove_dir_all(&home);
    }

    fn walk_for_backup(root: &Path, dir: &Path) -> Vec<String> {
        let mut out = Vec::new();
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                out.extend(walk_for_backup(root, &path));
            } else if !is_temp_name(&entry.file_name().to_string_lossy()) {
                let rel = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                out.push(rel);
            }
        }
        out
    }

    #[test]
    fn slugging() {
        assert_eq!(slug("Romans Road", "thread"), "romans-road");
        assert_eq!(slug("  A Priest, after the Order! ", "thread"), "a-priest-after-the-order");
        assert_eq!(slug("", "tag"), "tag");
        assert_eq!(slug("!!!", "tag"), "tag");
    }

    #[test]
    fn every_id_is_thirty_two_lowercase_hex_and_distinct() {
        let mut seen = std::collections::HashSet::new();
        for _ in 0..20_000 {
            let id = new_id();
            assert_eq!(id.len(), 32, "not 32 chars: {id}");
            assert!(id.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)), "not lowercase hex: {id}");
            assert!(seen.insert(id.clone()), "minted {id} twice");
        }
    }

    #[test]
    fn a_tie_on_updated_keeps_the_earlier_item() {
        let items = vec![
            ("first", Some("x"), Some("2026-08-01T00:00:00Z")),
            ("second", Some("x"), Some("2026-08-01T00:00:00Z")),
        ];
        let kept = resolve_duplicate_ids(items, |i| i.1, |i| i.2);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].0, "first");
    }

    #[test]
    fn a_missing_updated_sorts_oldest() {
        for (order, want) in [(0, "stamped"), (1, "stamped")] {
            let stamped = ("stamped", Some("x"), Some("2026-08-01T00:00:00Z"));
            let bare = ("bare", Some("x"), None);
            let items = if order == 0 { vec![stamped, bare] } else { vec![bare, stamped] };
            let kept = resolve_duplicate_ids(items, |i| i.1, |i| i.2);
            assert_eq!(kept.len(), 1);
            assert_eq!(kept[0].0, want, "order {order}");
        }
    }

    #[test]
    fn a_concurrent_reader_never_sees_a_partial_file() {
        let dir = scratch("atomicity");
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("notes").join("john-3-16.json");
        let a = format!("{{\"a\":\"{}\"}}", "a".repeat(200_000));
        let b = format!("{{\"b\":\"{}\"}}", "b".repeat(300_000));
        write_atomic(&path, &a).unwrap();

        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let reader = {
            let (path, stop, a, b) = (path.clone(), stop.clone(), a.clone(), b.clone());
            std::thread::spawn(move || {
                let mut reads = 0u32;
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    if let Ok(got) = fs::read_to_string(&path) {
                        assert!(
                            got == a || got == b,
                            "a reader saw {} bytes — neither body is that long, so it caught a write in progress",
                            got.len()
                        );
                        reads += 1;
                    }
                }
                reads
            })
        };

        for i in 0..60 {
            write_atomic(&path, if i % 2 == 0 { &b } else { &a }).unwrap();
        }
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        let reads = reader.join().expect("the reader saw a partial file");
        assert!(reads > 0, "the reader never managed a read, so this proved nothing");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_interrupted_write_leaves_the_previous_file_whole() {
        let dir = scratch("interrupted");
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("threads").join("romans-road.json");
        write_atomic(&path, &thread_json("Romans Road")).unwrap();

        let tmp = temp_sibling(&path);
        fs::write(&tmp, "{\"format\":\"overlay-thread-v1\",\"name\":\"half written").unwrap();

        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            thread_json("Romans Road"),
            "the interrupted write damaged the file it was replacing"
        );
        assert!(
            is_temp_name(&tmp.file_name().unwrap().to_string_lossy()),
            "the leftover is not recognised as a temp, so it would ride into every backup"
        );

        write_atomic(&path, &thread_json("Romans Road again")).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), thread_json("Romans Road again"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn damaged_bytes_are_set_aside_once() {
        let dir = scratch("aside");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        let bad = dir.join("config.json.bad");

        fs::write(&path, "{ not json").unwrap();
        move_damaged_aside(&path, b"{ not json");
        assert_eq!(fs::read_to_string(&bad).unwrap(), "{ not json");

        fs::write(&path, "also not json").unwrap();
        move_damaged_aside(&path, b"also not json");
        assert_eq!(fs::read_to_string(&bad).unwrap(), "{ not json", "the first rescue was overwritten");

        let empty_dir = scratch("aside-empty");
        let _ = fs::remove_dir_all(&empty_dir);
        fs::create_dir_all(&empty_dir).unwrap();
        let empty = empty_dir.join("config.json");
        fs::write(&empty, "   ").unwrap();
        move_damaged_aside(&empty, b"   ");
        assert!(!empty_dir.join("config.json.bad").exists(), "an empty file spent the rescue slot");

        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&empty_dir);
    }
}
