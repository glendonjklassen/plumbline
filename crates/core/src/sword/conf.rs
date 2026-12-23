use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Conf {
    pub name: String,
    keys: BTreeMap<String, String>,
}

impl Conf {
    pub fn parse(raw: &[u8]) -> Conf {
        let text = match std::str::from_utf8(raw) {
            Ok(s) => s.to_string(),
            Err(_) => raw.iter().map(|&b| b as char).collect(),
        };
        let mut conf = Conf::default();
        let mut carry: Option<(String, String)> = None;
        for line in text.lines() {
            let line = line.trim_end_matches('\r');
            if let Some((key, mut value)) = carry.take() {
                let more = line.trim();
                let (piece, goes_on) = match more.strip_suffix('\\') {
                    Some(p) => (p, true),
                    None => (more, false),
                };
                value.push(' ');
                value.push_str(piece.trim());
                if goes_on {
                    carry = Some((key, value));
                } else {
                    conf.put(key, value);
                }
                continue;
            }
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some(name) = trimmed.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
                if conf.name.is_empty() {
                    conf.name = name.trim().to_string();
                }
                continue;
            }
            let Some((key, value)) = trimmed.split_once('=') else { continue };
            let key = key.trim().to_string();
            match value.trim().strip_suffix('\\') {
                Some(first) => carry = Some((key, first.trim().to_string())),
                None => conf.put(key, value.trim().to_string()),
            }
        }
        if let Some((key, value)) = carry {
            conf.put(key, value);
        }
        conf
    }

    fn put(&mut self, key: String, value: String) {
        self.keys.entry(key.to_ascii_lowercase()).or_insert(value);
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.keys.get(&key.to_ascii_lowercase()).map(String::as_str)
    }

    pub fn has(&self, key: &str) -> bool {
        self.keys.contains_key(&key.to_ascii_lowercase())
    }

    pub fn token(&self, key: &str) -> String {
        self.get(key).unwrap_or("").trim().to_ascii_lowercase()
    }

    pub fn title(&self) -> String {
        let pick = |k: &str| self.get(k).map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
        pick("Description").or_else(|| pick("Abbreviation")).unwrap_or_else(|| self.name.clone())
    }

    pub fn short(&self) -> String {
        self.get("Abbreviation").map(str::trim).filter(|v| !v.is_empty()).unwrap_or(&self.name).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_read_whatever_their_case_and_continued_lines_are_joined() {
        let c = Conf::parse(
            b"[RusSynodal]\r\nDataPath=./modules/texts/ztext/russynodal/\r\nModDrv=zText\nversification=Synodal\nAbout=First line\\\n second line\\\n third\nLang=ru\n",
        );
        assert_eq!(c.name, "RusSynodal");
        assert_eq!(c.get("moddrv"), Some("zText"));
        assert_eq!(c.token("ModDrv"), "ztext");
        assert_eq!(c.get("Versification"), Some("Synodal"));
        assert_eq!(c.get("About"), Some("First line second line third"));
        assert_eq!(c.get("Lang"), Some("ru"));
        assert!(!c.has("CipherKey"));
    }

    #[test]
    fn a_cipher_key_is_seen_even_when_it_is_empty() {
        let c = Conf::parse(b"[Locked]\nCipherKey=\n");
        assert!(c.has("CipherKey"));
    }

    #[test]
    fn the_title_prefers_the_description() {
        assert_eq!(Conf::parse(b"[A]\nDescription=Bible Segond 1910\nAbbreviation=LSG\n").title(), "Bible Segond 1910");
        assert_eq!(Conf::parse(b"[A]\nAbbreviation=LSG\n").title(), "LSG");
        assert_eq!(Conf::parse(b"[A]\n").title(), "A");
        assert_eq!(Conf::parse(b"[A]\nAbbreviation=LSG\n").short(), "LSG");
    }
}
