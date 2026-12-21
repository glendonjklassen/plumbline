use crate::config::Church;

pub const MIRRORS: [&str; 2] = ["https://plumblinebible.org/", "https://plumblinebible.ch/"];

pub const PWA_URL: &str = MIRRORS[0];

pub fn clean_share_origin(s: &str) -> String {
    let s = s.trim();
    MIRRORS.iter().find(|m| **m == s).map(|m| m.to_string()).unwrap_or_default()
}

pub const NAME_MAX: usize = 80;
pub const URL_MAX: usize = 200;

pub const TARGET_MAX: usize = 120;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShareOpts<'a> {
    pub at: Option<&'a str>,
    pub lang: Option<&'a str>,
    pub thread: Option<&'a str>,
    pub devotional: Option<&'a str>,
}

pub fn has(c: &Church) -> bool {
    !c.name.trim().is_empty()
}

pub fn clean(c: &Church) -> Church {
    fn cut(v: &str, max: usize) -> String {
        v.trim().chars().take(max).collect()
    }
    Church { name: cut(&c.name, NAME_MAX), service: c.service.filter(|m| *m < 24 * 60), url: cut(&c.url, URL_MAX) }
}

pub fn title(c: &Church) -> String {
    title_in(crate::i18n::Lang::En, c)
}

pub fn title_in(lang: crate::i18n::Lang, c: &Church) -> String {
    let c = clean(c);
    let parts: Vec<String> = [c.name, c.service.map(|m| service_line(lang, m)).unwrap_or_default()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() {
        crate::i18n::t(lang, "shell.churchFallback", &[])
    } else {
        parts.join(": ")
    }
}

pub fn service_line(lang: crate::i18n::Lang, minutes: u16) -> String {
    crate::i18n::t(lang, "church.meets", &[("time", &clock(lang, minutes))])
}

pub fn clock(lang: crate::i18n::Lang, minutes: u16) -> String {
    let m = minutes % (24 * 60);
    let (h, min) = (m / 60, m % 60);
    if matches!(lang, crate::i18n::Lang::En) {
        let suffix = if h < 12 { "AM" } else { "PM" };
        let h12 = match h % 12 {
            0 => 12,
            other => other,
        };
        format!("{h12}:{min:02} {suffix}")
    } else {
        format!("{h:02}:{min:02}")
    }
}

pub fn safe_url(url: &str) -> Option<String> {
    let t = url.trim();
    if t.is_empty() || t.len() > URL_MAX * 4 || t.chars().any(|c| c.is_ascii_control()) {
        return None;
    }
    let full = match scheme_of(t) {
        Some(scheme) if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") => t.to_string(),
        Some(_) => return None,
        None => format!("https://{t}"),
    };
    let rest = full.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or("");
    let host = host.split(':').next().unwrap_or("");
    if host.is_empty() || !host.contains('.') || host.contains(' ') {
        return None;
    }
    Some(full)
}

fn scheme_of(t: &str) -> Option<&str> {
    let (head, rest) = t.split_once(':')?;
    if head.is_empty() || !head.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return None;
    }
    if !head.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
        return None;
    }
    if rest.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(head)
}

pub fn share_url(base: &str, church: &Church, opts: &ShareOpts) -> String {
    let c = clean(church);
    let mut pairs: Vec<(&str, &str)> = Vec::new();
    let service: String;
    if has(&c) {
        pairs.push(("church", &c.name));
        if let Some(m) = c.service {
            service = m.to_string();
            pairs.push(("churchService", &service));
        }
        if !c.url.is_empty() {
            pairs.push(("churchUrl", &c.url));
        }
    }
    let at = opts.at.map(str::trim).unwrap_or("");
    if !at.is_empty() {
        pairs.push(("at", at));
    }
    let lang = opts.lang.map(str::trim).unwrap_or("");
    if !lang.is_empty() {
        pairs.push(("lang", lang));
    }
    let thread = opts.thread.map(str::trim).unwrap_or("");
    if !thread.is_empty() {
        pairs.push(("thread", thread));
    }
    let devotional = opts.devotional.map(str::trim).unwrap_or("");
    if !devotional.is_empty() {
        pairs.push(("devotional", devotional));
    }
    set_query(base, &pairs)
}

pub fn with_at(link: &str, ref_key: &str) -> String {
    let at = ref_key.trim();
    if at.is_empty() {
        return link.to_string();
    }
    set_query(link, &[("at", at)])
}

pub fn from_query(search: &str) -> Option<Church> {
    let c = clean(&Church {
        name: query_get(search, "church").unwrap_or_default(),
        service: query_get(search, "churchService").and_then(|v| v.trim().parse::<u16>().ok()),
        url: query_get(search, "churchUrl").unwrap_or_default(),
    });
    has(&c).then_some(c)
}

pub fn shared_at_ref(search: &str) -> Option<String> {
    let raw = query_get(search, "at")?;
    let raw = raw.trim();
    is_ref_shaped(raw).then(|| raw.to_string())
}

pub fn shared_lang(search: &str) -> Option<&'static str> {
    let raw = query_get(search, "lang")?;
    crate::i18n::Lang::shipped(raw.trim()).map(|l| l.code())
}

pub fn shared_thread(search: &str) -> Option<String> {
    shared_target(search, "thread")
}

pub fn shared_devotional(search: &str) -> Option<String> {
    shared_target(search, "devotional")
}

fn shared_target(search: &str, key: &str) -> Option<String> {
    let raw = query_get(search, key)?;
    let t = raw.trim();
    (!t.is_empty() && t.chars().count() <= TARGET_MAX).then(|| t.to_string())
}

fn is_ref_shaped(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    if b.first().is_some_and(|c| (b'1'..=b'3').contains(c)) {
        i = 1;
    }
    let letters = b[i..].iter().take_while(|c| c.is_ascii_alphabetic()).count();
    if !(2..=6).contains(&letters) {
        return false;
    }
    i += letters;
    if b.get(i) != Some(&b' ') {
        return false;
    }
    i += 1;
    let digits = |from: usize| b[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    let ch = digits(i);
    if !(1..=3).contains(&ch) {
        return false;
    }
    i += ch;
    if b.get(i) != Some(&b':') {
        return false;
    }
    i += 1;
    let vs = digits(i);
    (1..=3).contains(&vs) && i + vs == b.len()
}

fn query_get(search: &str, key: &str) -> Option<String> {
    let q = search.strip_prefix('?').unwrap_or(search);
    let q = q.split('#').next().unwrap_or("");
    q.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        (form_decode(k) == key).then(|| form_decode(v))
    })
}

fn set_query(url: &str, pairs: &[(&str, &str)]) -> String {
    let (head, frag) = match url.find('#') {
        Some(i) => (&url[..i], &url[i..]),
        None => (url, ""),
    };
    let (path, query) = match head.find('?') {
        Some(i) => (&head[..i], &head[i + 1..]),
        None => (head, ""),
    };
    let mut out = String::with_capacity(url.len() + 64);
    out.push_str(path);
    let mut first = true;
    let mut push = |encoded: &str, out: &mut String| {
        out.push(if first { '?' } else { '&' });
        first = false;
        out.push_str(encoded);
    };
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let k = pair.split('=').next().unwrap_or("");
        if pairs.iter().any(|(key, _)| form_decode(k) == *key) {
            continue;
        }
        push(pair, &mut out);
    }
    for (k, v) in pairs {
        let mut enc = String::new();
        form_encode(k, &mut enc);
        enc.push('=');
        form_encode(v, &mut enc);
        push(&enc, &mut out);
    }
    out.push_str(frag);
    out
}

fn form_encode(s: &str, out: &mut String) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => out.push(b as char),
            b' ' => out.push('+'),
            _ => {
                out.push('%');
                out.push(HEX[(b >> 4) as usize] as char);
                out.push(HEX[(b & 0x0f) as usize] as char);
            }
        }
    }
}

fn form_decode(s: &str) -> String {
    let b = s.as_bytes();
    let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let mut bytes = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => {
                bytes.push(b' ');
                i += 1;
            }
            b'%' => match (b.get(i + 1).copied().and_then(hex), b.get(i + 2).copied().and_then(hex)) {
                (Some(hi), Some(lo)) => {
                    bytes.push(hi << 4 | lo);
                    i += 3;
                }
                _ => {
                    bytes.push(b'%');
                    i += 1;
                }
            },
            c => {
                bytes.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn church(name: &str, service: Option<u16>, url: &str) -> Church {
        Church { name: name.into(), service, url: url.into() }
    }

    #[test]
    fn matches_the_shared_vector_table() {
        let rows: Vec<Value> = serde_json::from_str(include_str!("church_vectors.json")).expect("vector table");
        assert!(rows.len() >= 8, "the table is the parity contract; it should not shrink");
        for row in rows {
            let name = row["name"].as_str().unwrap();
            let c = church(
                row["church"]["name"].as_str().unwrap_or(""),
                row["church"]["service"].as_u64().map(|m| m as u16),
                row["church"]["url"].as_str().unwrap_or(""),
            );
            let opts = ShareOpts {
                at: row["at"].as_str(),
                lang: row["lang"].as_str(),
                thread: row["thread"].as_str(),
                devotional: row["devotional"].as_str(),
            };
            let cleaned = clean(&c);
            assert_eq!(cleaned.name, row["cleaned"]["name"].as_str().unwrap(), "cleaned name [{name}]");
            assert_eq!(cleaned.service.map(u64::from), row["cleaned"]["service"].as_u64(), "cleaned service [{name}]");
            assert_eq!(cleaned.url, row["cleaned"]["url"].as_str().unwrap(), "cleaned url [{name}]");
            assert_eq!(share_url(PWA_URL, &c, &opts), row["url"].as_str().unwrap(), "url [{name}]");
            assert_eq!(title(&c), row["title"].as_str().unwrap(), "title [{name}]");
            assert_eq!(safe_url(&cleaned.url), row["safeUrl"].as_str().map(str::to_string), "safeUrl [{name}]");
        }
    }

    #[test]
    fn clean_trims_and_caps() {
        let c = clean(&church(&"n".repeat(200), Some(600), &"u".repeat(400)));
        assert_eq!(c.name.chars().count(), NAME_MAX);
        assert_eq!(c.service, Some(600));
        assert_eq!(c.url.chars().count(), URL_MAX);
    }

    #[test]
    fn clean_never_splits_a_character() {
        let c = clean(&church(&"😀".repeat(NAME_MAX + 10), None, ""));
        assert_eq!(c.name.chars().count(), NAME_MAX);
        assert!(c.name.chars().all(|ch| ch == '😀'), "a character was cut in half");
    }

    #[test]
    fn share_url_is_plain_when_no_church_is_set() {
        assert_eq!(share_url(PWA_URL, &Church::default(), &ShareOpts::default()), PWA_URL);
        assert!(!has(&church("   ", Some(600), "y")), "a name of spaces is not a name");
        assert_eq!(share_url(PWA_URL, &church("   ", Some(600), "y"), &ShareOpts::default()), PWA_URL);
    }

    #[test]
    fn a_literal_plus_survives_the_round_trip() {
        let c = church("Faith + Hope Chapel", None, "");
        let url = share_url(PWA_URL, &c, &ShareOpts::default());
        assert!(url.contains("church=Faith+%2B+Hope+Chapel"), "{url}");
        let q = url.split_once('?').unwrap().1;
        assert_eq!(from_query(q).unwrap().name, "Faith + Hope Chapel");
    }

    #[test]
    fn everything_the_link_carries_comes_back_out() {
        let c = church("Iglesia Bíblica", Some(600), "https://ejemplo.org/a?b=c");
        let url = share_url(PWA_URL, &c, &ShareOpts { at: Some("Ps 23:1"), ..Default::default() });
        let q = url.split_once('?').unwrap().1;
        assert_eq!(from_query(q), Some(c));
        assert_eq!(shared_at_ref(q).as_deref(), Some("Ps 23:1"));

        let long = from_query(&format!("?church=%20%20{}", "n".repeat(200))).expect("a name is a church");
        assert_eq!(long.name, "n".repeat(NAME_MAX));
    }

    #[test]
    fn the_palette_parameters_round_trip() {
        let c = church("Grace", None, "");
        let url = share_url(
            PWA_URL,
            &c,
            &ShareOpts {
                lang: Some("pa"),
                thread: Some("Romans Road"),
                devotional: Some("new-believer-30"),
                ..Default::default()
            },
        );
        let q = url.split_once('?').unwrap().1;
        assert_eq!(shared_lang(q), Some("pa"));
        assert_eq!(shared_thread(q).as_deref(), Some("Romans Road"));
        assert_eq!(shared_devotional(q).as_deref(), Some("new-believer-30"));
        assert!(url.contains("thread=Romans+Road"), "{url}");
    }

    #[test]
    fn a_strangers_palette_parameters_are_refused() {
        assert_eq!(shared_lang("?lang=xx"), None);
        assert_eq!(shared_lang("?lang="), None);
        assert_eq!(shared_lang("?church=Grace"), None);
        assert_eq!(shared_lang("?lang=PA"), Some("pa"));
        assert_eq!(shared_lang("?lang=pa-IN"), Some("pa"));
        assert_eq!(shared_lang("?lang=de-AT"), Some("de"));

        assert_eq!(shared_thread("?thread=%20%20"), None);
        assert_eq!(shared_thread(&format!("?thread={}", "t".repeat(TARGET_MAX + 1))), None);
        assert_eq!(shared_thread(&format!("?thread={}", "t".repeat(TARGET_MAX))).map(|t| t.len()), Some(TARGET_MAX));
        assert_eq!(shared_devotional("?devotional="), None);
    }

    #[test]
    fn share_url_replaces_rather_than_duplicates() {
        let once = share_url(PWA_URL, &church("A", None, ""), &ShareOpts::default());
        let twice = share_url(&once, &church("B", None, ""), &ShareOpts::default());
        assert_eq!(twice, "https://plumblinebible.org/?church=B");
        assert_eq!(
            share_url("https://x/?keep=1", &church("A", None, ""), &ShareOpts::default()),
            "https://x/?keep=1&church=A",
        );
    }

    #[test]
    fn with_at_leaves_the_rest_of_the_link_alone() {
        let link = share_url(PWA_URL, &church("Grace", None, ""), &ShareOpts { at: None, ..Default::default() });
        assert_eq!(with_at(&link, "1John 4:8"), format!("{link}&at=1John+4%3A8"));
        assert_eq!(with_at(&link, "  "), link, "no verse, no change");
        assert_eq!(with_at(&with_at(&link, "Ps 1:1"), "Ps 2:2"), format!("{link}&at=Ps+2%3A2"));
    }

    #[test]
    fn a_fragment_stays_at_the_end() {
        let out = share_url("https://x/#/John/3", &church("Grace", None, ""), &ShareOpts::default());
        assert_eq!(out, "https://x/?church=Grace#/John/3");
    }

    #[test]
    fn only_http_urls_are_offered_as_links() {
        assert_eq!(safe_url("https://gracebible.org"), Some("https://gracebible.org".to_string()));
        assert_eq!(safe_url("  http://gracebible.org/x?y#z  "), Some("http://gracebible.org/x?y#z".to_string()));
        assert_eq!(safe_url("HTTPS://GRACE.ORG"), Some("HTTPS://GRACE.ORG".to_string()));

        for (typed, want) in [
            ("gracebible.org", "https://gracebible.org"),
            ("www.gracebible.org", "https://www.gracebible.org"),
            ("  gracebible.org/welcome  ", "https://gracebible.org/welcome"),
            ("grace.org:8080/x", "https://grace.org:8080/x"),
        ] {
            assert_eq!(safe_url(typed), Some(want.to_string()), "{typed:?}");
        }

        for bad in [
            "javascript:alert(1)",
            "JavaScript:alert(1)",
            "javascript://grace.org/%0aalert(1)",
            "JAVASCRIPT://grace.org/\u{000a}alert(1)",
            "data:text/html,<script>",
            "ftp://files.grace.org",
            "mailto:pastor@grace.org",
            "https://",
            "https://@",
            "",
            "   ",
            "https://grace.org\njavascript:alert(1)",
            "Grace Bible Church",
            "gracebible",
            "javascript:void(0)",
        ] {
            assert_eq!(safe_url(bad), None, "{bad:?} must not be offered as a link");
        }
    }

    #[test]
    fn a_strangers_at_parameter_has_to_look_like_a_ref() {
        for good in ["Ps 23:1", "1John 4:8", "Gen 1:1", "Song 1:1"] {
            assert_eq!(shared_at_ref(&format!("?at={good}")).as_deref(), Some(good));
        }
        for bad in ["", "Ps23:1", "Ps 23", "Ps 1234:1", "1 Jn 4:8", "../../etc", "Ps 23:1x"] {
            let q = format!("?at={}", bad.replace(' ', "%20"));
            assert_eq!(shared_at_ref(&q), None, "{bad:?} must not be accepted");
        }
    }

    #[test]
    fn share_origin_is_one_of_the_mirrors_or_nothing() {
        for m in MIRRORS {
            assert_eq!(clean_share_origin(m), m);
            assert_eq!(clean_share_origin(&format!("  {m}\n")), m);
        }
        for bad in ["", "https://plumblinebible.org", "https://example.org/", "plumblinebible.ch"] {
            assert_eq!(clean_share_origin(bad), "", "{bad:?} must not be accepted");
        }
    }

    #[test]
    fn title_falls_back_to_something_a_reader_can_read() {
        assert_eq!(title(&Church::default()), "Your church");
        assert_eq!(title(&church("Grace", None, "")), "Grace");
        assert_eq!(title(&church("Grace", Some(600), "")), "Grace: Meets Sundays at 10:00 AM");
        assert_eq!(
            title_in(crate::i18n::Lang::De, &church("Grace", Some(600), "")),
            "Grace: Gottesdienst sonntags um 10:00"
        );
    }
}
