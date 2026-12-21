use std::fs;
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    let p = repo().join(rel);
    fs::read_to_string(&p).unwrap_or_else(|e| panic!("cannot read {}: {e}", p.display()))
}

fn manifest_version(toml: &str) -> &str {
    toml.lines()
        .find_map(|l| l.strip_prefix("version = \""))
        .and_then(|r| r.split('"').next())
        .expect("no `version = \"…\"` at column 0 in the root Cargo.toml")
}

fn jobs(yml: &str) -> Vec<(&str, String)> {
    let body = &yml[yml.find("\njobs:\n").expect("release.yml has no `jobs:`") + 1..];
    let mut out: Vec<(&str, String)> = Vec::new();
    for line in body.lines() {
        let key = line.starts_with("  ")
            && !line.starts_with("   ")
            && line.trim_end().ends_with(':')
            && !line.trim_start().starts_with('#');
        if key {
            out.push((line.trim().trim_end_matches(':'), String::new()));
        } else if let Some(last) = out.last_mut() {
            last.1.push_str(line);
            last.1.push('\n');
        }
    }
    out
}

fn steps(job: &str) -> Vec<&str> {
    job.split("\n      - ").collect()
}

#[test]
fn the_engine_reports_the_workspace_version() {
    let root = read("Cargo.toml");
    assert_eq!(
        manifest_version(&root),
        env!("CARGO_PKG_VERSION"),
        "the root Cargo.toml version and plumbline-ffi's disagree — `plumbline_version()` \
         is what About prints as `engine …`"
    );
    assert!(
        read("crates/ffi/Cargo.toml").contains("version.workspace = true"),
        "crates/ffi no longer inherits the workspace version, so bumping the workspace \
         no longer changes what `plumbline_version()` reports"
    );
}

#[test]
fn the_web_package_version_matches_the_engine() {
    let pkg: serde_json::Value = serde_json::from_str(&read("apps/web/package.json")).unwrap();
    let web = pkg["version"].as_str().expect("apps/web/package.json has no version");
    assert_eq!(
        web,
        env!("CARGO_PKG_VERSION"),
        "apps/web/package.json says {web} and the engine says {} — the release workflow \
         checks the two against each other, so this drift stops the next release",
        env!("CARGO_PKG_VERSION")
    );
}

#[test]
fn the_shell_displays_one_derived_version() {
    let yml = read(".github/workflows/release.yml");

    let key = "PLUMBLINE_VERSION:";
    let want = "needs.version.outputs.name";
    let uses: Vec<&str> = yml.lines().filter(|l| l.contains(key)).collect();
    assert!(!uses.is_empty(), "release.yml no longer sets {key} at all");
    for line in uses {
        assert!(
            line.contains(want),
            "release.yml feeds {key} from something other than {want}, so a future second \
             consumer can disagree about the same release again: {}",
            line.trim()
        );
    }

    let code = |l: &&str| !l.trim_start().starts_with('#');
    let strips: Vec<&str> = yml.lines().filter(code).filter(|l| l.contains("#v}")).collect();
    assert!(
        strips.is_empty(),
        "release.yml strips a tag's leading 'v' again — the version is read from \
         Cargo.toml, once, in the `version` job: {strips:?}"
    );
    let builds: Vec<&str> = yml.lines().filter(code).filter(|l| l.contains("tag=\"v$")).collect();
    assert_eq!(
        builds.len(),
        1,
        "the tag is built from the version in {} places in release.yml — build it once, \
         in the `version` job, and read `needs.version.outputs.tag`: {builds:?}",
        builds.len()
    );
    assert!(
        !yml.lines().filter(code).any(|l| l.contains("github.ref_name")),
        "release.yml reads github.ref_name, which is `main` on a release since it stopped \
         running on a tag — the tag is `needs.version.outputs.tag`"
    );

    for (name, body) in jobs(&yml) {
        if !body.contains("needs.version.outputs") {
            continue;
        }
        let needs = body
            .lines()
            .find(|l| l.trim_start().starts_with("needs:"))
            .unwrap_or_else(|| panic!("job `{name}` reads needs.version.outputs but declares no `needs:`"));
        assert!(
            needs.contains("version"),
            "job `{name}` reads needs.version.outputs without needing `version`, so the \
             expression resolves to nothing and About shows a blank version: {}",
            needs.trim()
        );
    }
}

fn version_literals(s: &str) -> Vec<String> {
    let b: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_digit() || (i > 0 && (b[i - 1].is_ascii_digit() || b[i - 1] == '.')) {
            i += 1;
            continue;
        }
        let start = i;
        let mut dots = 0;
        while i < b.len() && (b[i].is_ascii_digit() || (b[i] == '.' && dots < 2)) {
            if b[i] == '.' {
                if i + 1 >= b.len() || !b[i + 1].is_ascii_digit() {
                    break;
                }
                dots += 1;
            }
            i += 1;
        }
        if dots == 2 {
            out.push(b[start..i].iter().collect());
        }
    }
    out
}

#[test]
fn the_readme_names_no_version_but_the_one_it_ships() {
    let want = env!("CARGO_PKG_VERSION");
    let readme = read("README.md");
    for (n, line) in readme.lines().enumerate() {
        for found in version_literals(line) {
            assert_eq!(
                found,
                want,
                "README.md:{} names version {found} but this tree builds {want} — a reader \
                 following these steps downloads or hashes the wrong file. Prefer no literal \
                 at all (`releases/latest`, `plumbline-v*-android.apk`): {}",
                n + 1,
                line.trim()
            );
        }
    }
}

#[test]
fn the_release_workflow_checks_the_tag_against_the_manifests() {
    let yml = read(".github/workflows/release.yml");
    let (_, version_job) = jobs(&yml)
        .into_iter()
        .find(|(n, _)| *n == "version")
        .expect("release.yml has no `version` job to derive the one displayed version");
    let guard = steps(&version_job)
        .into_iter()
        .find(|s| s.contains("id: v"))
        .expect("the `version` job no longer has the `id: v` derivation step")
        .to_string();

    for want in ["Cargo.toml", "apps/web/package.json", "exit 1"] {
        assert!(
            guard.contains(want),
            "the `version` job no longer mentions {want}: nothing stops a tag from shipping \
             a version the engine does not report"
        );
    }
}
