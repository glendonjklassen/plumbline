use std::path::{Path, PathBuf};
use std::process::ExitCode;

use plumbline_core::canon::TOKENIZATION_VERSION;
use plumbline_core::i18n::Lang;
use plumbline_core::{akjv, corpus, home, notes, strongs};

const CORE_FILES: &[(&str, bool)] = &[("data/strongs.json", true), ("data/kjv-notes.jsonl", false)];

fn language_files() -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for lang in Lang::ALL {
        let required = lang == Lang::En;
        let spec = lang.spec();
        if let Some(c) = &spec.corpus {
            out.push((format!("data/{}", c.file), required));
        }
        if let Some(m) = spec.modernization {
            out.push((format!("data/{m}"), false));
            out.push((format!("data/{}", akjv::akjvb_path(Path::new(m)).display()), false));
        }
    }
    out
}
const STUDY_FILES: &[&str] =
    &["data/derivation-families.json", "data/sword-canons.json", "data/versification-maps.json"];
const USER_DIRS: &[&str] = &["weaves", "suggested", "threads", "tags"];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("check");
    let flag = |name: &str| -> Option<PathBuf> {
        args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(PathBuf::from)
    };

    match cmd {
        "check" => {
            let home = flag("--home").unwrap_or_else(resolve_home);
            check(&home)
        }
        "copy" => {
            let Some(from) = flag("--from") else {
                eprintln!("copy needs --from <dir> (a home holding data/…)");
                return ExitCode::from(2);
            };
            let to = flag("--to").or_else(|| flag("--home")).unwrap_or_else(resolve_home);
            match copy(&from, &to) {
                Ok(()) => check(&to),
                Err(e) => {
                    eprintln!("hydrate copy failed: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "languages" => {
            println!("{}", plumbline_core::i18n::registry_json());
            ExitCode::SUCCESS
        }
        "web-cache" => {
            let Some(data) = flag("--data") else {
                eprintln!("web-cache needs --data <kjv.jsonl> [--out <file>]");
                return ExitCode::from(2);
            };
            let out = flag("--out").unwrap_or_else(|| {
                let mut s = data.as_os_str().to_os_string();
                s.push(".idxcache");
                PathBuf::from(s)
            });
            match corpus::build_cache_stamped(&data, &out, 0) {
                Ok(()) => {
                    println!("wrote {} (web-stamped idxcache)", out.display());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("web-cache failed: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "akjvb" => {
            let Some(from) = flag("--from") else {
                eprintln!("akjvb needs --from <akjv.jsonl> [--out <file>]");
                return ExitCode::from(2);
            };
            let out = flag("--out").unwrap_or_else(|| akjv::akjvb_path(&from));
            let text = match std::fs::read_to_string(&from) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("akjvb: cannot read {}: {e}", from.display());
                    return ExitCode::FAILURE;
                }
            };
            let Some(bytes) = akjv::encode_akjv_bin(TOKENIZATION_VERSION, &text) else {
                eprintln!("akjvb: {} is stale or too large to pack", from.display());
                return ExitCode::FAILURE;
            };
            if let Err(e) = std::fs::write(&out, &bytes) {
                eprintln!("akjvb: cannot write {}: {e}", out.display());
                return ExitCode::FAILURE;
            }
            match akjv::parse_akjv_bin(TOKENIZATION_VERSION, &bytes) {
                Some(a) => {
                    println!(
                        "wrote {} — {} verses ({} → {} bytes)",
                        out.display(),
                        a.verse_count(),
                        text.len(),
                        bytes.len()
                    );
                    ExitCode::SUCCESS
                }
                None => {
                    eprintln!("akjvb: wrote {} but it does not load back", out.display());
                    ExitCode::FAILURE
                }
            }
        }
        "help" | "-h" | "--help" => {
            print!("{}", HELP);
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("unknown command '{other}'. Try: check | copy | web-cache | akjvb | help");
            ExitCode::from(2)
        }
    }
}

const HELP: &str = "\
plumbline-hydrate — assemble + verify the Plumbline data pack

  plumbline-hydrate check [--home <dir>]
      Inspect a home and report which tiers will light up.

  plumbline-hydrate copy --from <dir> [--to <dir>]
      Copy the pack from <dir>/data into <dir-to>/data, seed the authored
      dirs (weaves/threads/tags/suggested) without overwriting any
      existing files there, then verify.
      --to defaults to the resolved home (env / working tree / user data dir).

  plumbline-hydrate web-cache --data <kjv.jsonl> [--out <file>]
      Parse the corpus and write its idxcache stamped for the web shell
      (mtime 0 — what the browser WASI shim reports), so the PWA's first
      boot skips the ~19 MB re-parse. Run by scripts/build-web-pack.mjs.

  plumbline-hydrate akjvb --from <akjv.jsonl> [--out <file>]
      Pack the plain-English overlay (the AKJV delta) into interned
      fixed-width spans. The JSONL stays valid — a home without the packed
      sibling still works. Run by scripts/build-web-pack.mjs.

The data files are produced offline (see data-prep/README.md); this tool
places and checks them, it does not train or generate.
";

fn resolve_home() -> PathBuf {
    match home::resolve_home() {
        Some((p, _)) => p,
        None => PathBuf::from("."),
    }
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to.join("data"))?;
    if let (Ok(f), Ok(t)) = (from.canonicalize(), to.canonicalize()) {
        if f == t {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!(
                    "--from {} and --to {} are the same directory; refusing to copy a home onto itself",
                    from.display(),
                    to.display()
                ),
            ));
        }
    }
    let langs = language_files();
    let all: Vec<&str> = CORE_FILES
        .iter()
        .map(|(r, _)| *r)
        .chain(langs.iter().map(|(r, _)| r.as_str()))
        .chain(STUDY_FILES.iter().copied())
        .collect();
    let mut copied = 0usize;
    for rel in all {
        let src = from.join(rel);
        if src.is_file() {
            let dst = to.join(rel);
            if let Some(parent) = dst.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let bytes = copy_atomic(&src, &dst)?;
            println!("  copied {rel} ({})", human(bytes));
            copied += 1;
        }
    }
    for dir in USER_DIRS {
        let src = from.join(dir);
        if src.is_dir() {
            let (n, kept) = seed_dir_all(&src, &to.join(dir), dir)?;
            if n > 0 {
                println!("  copied {dir}/ ({n} file(s))");
                copied += n;
            }
            if kept > 0 {
                println!("  kept {kept} existing file(s) in {dir}/ (yours; not overwritten)");
            }
        }
    }
    println!("copied {copied} file(s) from {} → {}\n", from.display(), to.display());
    Ok(())
}

fn copy_atomic(src: &Path, dst: &Path) -> std::io::Result<u64> {
    let name = dst.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "out".to_string());
    let tmp = dst.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let result = (|| {
        let mut reader = std::fs::File::open(src)?;
        let bytes = {
            let mut writer = std::fs::File::create(&tmp)?;
            let n = std::io::copy(&mut reader, &mut writer)?;
            writer.sync_all()?;
            n
        };
        std::fs::rename(&tmp, dst)?;
        Ok(bytes)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

fn seed_dir_all(src: &Path, dst: &Path, rel: &str) -> std::io::Result<(usize, usize)> {
    std::fs::create_dir_all(dst)?;
    let (mut copied, mut skipped) = (0, 0);
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ft = entry.file_type()?;
        let (s, d) = (entry.path(), dst.join(entry.file_name()));
        let r = format!("{rel}/{}", entry.file_name().to_string_lossy());
        if ft.is_dir() {
            let (c, k) = seed_dir_all(&s, &d, &r)?;
            copied += c;
            skipped += k;
        } else if ft.is_file() {
            if d.exists() {
                println!("  kept   {r} (already exists; not overwritten)");
                skipped += 1;
            } else {
                copy_atomic(&s, &d)?;
                copied += 1;
            }
        }
    }
    Ok((copied, skipped))
}

fn check(home: &Path) -> ExitCode {
    println!("home: {}", home.display());
    println!("tokenization: {TOKENIZATION_VERSION}\n");
    let data = home.join("data");
    let mut core_ok = true;

    println!("Reader (core):");
    for lang in Lang::ALL {
        let file = lang.corpus().file;
        if !lang.has_own_corpus() && lang != Lang::En {
            continue;
        }
        let path = data.join(file);
        match (corpus::load_corpus(&path), lang == Lang::En) {
            (Ok(c), _) => println!("  ✓ {file} — {} verses ({})", c.len(), lang.exonym()),
            (Err(e), true) => {
                println!("  ✗ {file} — {e}");
                core_ok = false;
            }
            (Err(_), false) if !path.exists() => {
                println!("  – {file} — absent ({} readers get the KJV)", lang.exonym())
            }
            (Err(e), false) => println!("  ! {file} — {e}"),
        }
    }
    match strongs::load_strongs(data.join("strongs.json")) {
        Ok(d) => println!("  ✓ strongs.json — {} entries", d.len()),
        Err(e) => {
            println!("  ✗ strongs.json — {e}");
            core_ok = false;
        }
    }
    match notes::load_notes(data.join("kjv-notes.jsonl")) {
        Ok(n) if !n.is_empty() => println!("  ✓ kjv-notes.jsonl — {} verses with notes", n.len()),
        _ => println!("  · kjv-notes.jsonl — absent (margin notes off)"),
    }

    println!();
    if core_ok {
        println!("Reader is hydrated. ✓");
        ExitCode::SUCCESS
    } else {
        println!("Reader is NOT hydrated — supply the core files (see data-prep/README.md).");
        ExitCode::FAILURE
    }
}

fn human(bytes: u64) -> String {
    const U: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.1} {}", U[i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn scratch(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("plumbline-hydrate-{}-{tag}", std::process::id()))
    }

    #[test]
    fn rejects_copy_onto_self() {
        let dir = scratch("selfcopy");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let err = copy(&dir, &dir).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);

        let err = copy(&dir.join("."), &dir).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn seeding_never_overwrites_user_files() {
        let root = scratch("seed");
        let _ = fs::remove_dir_all(&root);
        let (from, to) = (root.join("from"), root.join("to"));

        fs::create_dir_all(from.join("data")).unwrap();
        fs::write(from.join("data").join("kjv.jsonl"), "new pack").unwrap();
        fs::create_dir_all(to.join("data")).unwrap();
        fs::write(to.join("data").join("kjv.jsonl"), "old pack").unwrap();

        fs::create_dir_all(from.join("weaves")).unwrap();
        fs::write(from.join("weaves").join("a.json"), "seeded").unwrap();
        fs::write(from.join("weaves").join("b.json"), "fresh").unwrap();
        fs::create_dir_all(to.join("weaves")).unwrap();
        fs::write(to.join("weaves").join("a.json"), "mine").unwrap();

        copy(&from, &to).unwrap();

        assert_eq!(fs::read_to_string(to.join("data").join("kjv.jsonl")).unwrap(), "new pack");
        assert_eq!(fs::read_to_string(to.join("weaves").join("a.json")).unwrap(), "mine");
        assert_eq!(fs::read_to_string(to.join("weaves").join("b.json")).unwrap(), "fresh");

        let leftovers: Vec<_> = fs::read_dir(to.join("data"))
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "temp files should be gone");

        let _ = fs::remove_dir_all(&root);
    }
}
