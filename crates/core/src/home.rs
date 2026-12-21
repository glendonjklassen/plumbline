use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeKind {
    Env,
    Tree,
    ExeDir,
    DataDir,
}

impl HomeKind {
    pub fn label(self) -> &'static str {
        match self {
            HomeKind::Env => "environment override",
            HomeKind::Tree => "working tree",
            HomeKind::ExeDir => "app data (next to the executable)",
            HomeKind::DataDir => "user data directory",
        }
    }
}

pub fn corpus_marker(home: impl AsRef<Path>) -> PathBuf {
    home.as_ref().join("data").join("kjv.jsonl")
}

pub fn looks_like_home(path: impl AsRef<Path>) -> bool {
    corpus_marker(path).is_file()
}

pub fn data_dir() -> Option<PathBuf> {
    let app = "plumbline";
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA").map(|b| Path::new(&b).join(app))
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|h| Path::new(&h).join("Library").join("Application Support").join(app))
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|s| !s.is_empty()) {
            Some(Path::new(&xdg).join(app))
        } else {
            std::env::var_os("HOME").map(|h| Path::new(&h).join(".local").join("share").join(app))
        }
    }
}

fn exe_dir_homes() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            out.push(dir.to_path_buf());
            if let Some(up) = dir.parent() {
                out.push(up.to_path_buf());
            }
        }
    }
    out
}

pub fn resolve_home() -> Option<(PathBuf, HomeKind)> {
    for var in ["PLUMBLINE_HOME", "OVERLAY_HOME"] {
        if let Some(v) = std::env::var_os(var).filter(|s| !s.is_empty()) {
            return Some((PathBuf::from(v), HomeKind::Env));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        if looks_like_home(&cwd) {
            return Some((cwd, HomeKind::Tree));
        }
    }
    for cand in exe_dir_homes() {
        if looks_like_home(&cand) {
            return Some((cand, HomeKind::ExeDir));
        }
    }
    if let Some(d) = data_dir() {
        if looks_like_home(&d) {
            return Some((d, HomeKind::DataDir));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_a_home_by_its_corpus_marker() {
        let home = std::env::temp_dir().join(format!("plumbline-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        assert!(!looks_like_home(&home));
        std::fs::create_dir_all(home.join("data")).unwrap();
        std::fs::write(corpus_marker(&home), "{}").unwrap();
        assert!(looks_like_home(&home));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn data_dir_is_named_for_the_app() {
        if let Some(d) = data_dir() {
            assert!(d.ends_with("plumbline"));
        }
    }
}
