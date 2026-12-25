use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::canon;
use crate::reading::ChapterWords;
use crate::reference::OT_NT_DIVIDE;
use crate::store;
use crate::Error;

pub const FORMAT: &str = "plumbline-plan-v1";

pub const CLASS_WHOLE_BIBLE: &str = "wholeBible";
pub const CLASS_NEW_TESTAMENT: &str = "newTestament";
pub const CLASS_DEVOTIONAL: &str = "devotional";

pub const ICONS: &[&str] = &[
    "flag",
    "calendar",
    "hourglass",
    "bolt",
    "cross",
    "timeline",
    "music",
    "star",
    "heart",
    "book",
    "leaf",
    "mountain",
];

pub const DEFAULT_ICON: &str = "flag";

pub const COLORS: &[&str] = &["rose", "amber", "moss", "teal", "sky", "violet"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Schedule,
    ConceptStudy,
}

pub type Span = (String, u16, u16);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "scope", rename_all = "camelCase")]
pub enum Scope {
    Canon,
    Nt,
    Books { books: Vec<String> },
    Spans { spans: Vec<Span> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Generator {
    #[serde(flatten)]
    pub scope: Scope,
    pub days: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub format: String,
    pub id: String,
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub class: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub generator: Option<Generator>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub table: Option<String>,
    pub started: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub lang: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub done: Vec<u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub done_on: BTreeMap<u32, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tag: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub swept: BTreeMap<String, Vec<u16>>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub paused: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub count_from: Option<String>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub finished: u32,
    #[serde(flatten)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub extra: Map<String, Value>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

pub const NAME_MAX: usize = 60;

pub fn set_name(plan: &mut Plan, name: Option<&str>) {
    plan.name = name.map(str::trim).filter(|s| !s.is_empty()).map(|s| s.chars().take(NAME_MAX).collect());
}

pub fn counts(plan: &Plan, last_read: Option<&str>) -> bool {
    match (last_read, plan.count_from.as_deref()) {
        (None, _) => false,
        (Some(_), None) => true,
        (Some(read), Some(from)) => read >= from,
    }
}

pub fn restart(plan: &mut Plan, now: &str, today: &str, was_finished: bool) {
    plan.done.clear();
    plan.done_on.clear();
    plan.paused = false;
    plan.started = now.to_string();
    plan.count_from = Some(today.to_string());
    if was_finished {
        plan.finished += 1;
    }
}

pub fn effective_icon(plan: &Plan) -> &'static str {
    plan.icon
        .as_deref()
        .and_then(|i| ICONS.iter().copied().find(|k| *k == i))
        .or_else(|| builtins().into_iter().find(|b| b.id == plan.id).map(|b| b.icon))
        .unwrap_or(DEFAULT_ICON)
}

pub fn set_appearance(plan: &mut Plan, icon: Option<&str>, color: Option<&str>) -> Result<(), Error> {
    let pick = |v: Option<&str>, vocab: &[&str], what: &str| -> Result<Option<String>, Error> {
        match v.map(str::trim).filter(|s| !s.is_empty()) {
            None => Ok(None),
            Some(t) if vocab.contains(&t) => Ok(Some(t.to_string())),
            Some(t) => Err(Error::Parse(format!("unknown plan {what}: {t}"))),
        }
    };
    plan.icon = pick(icon, ICONS, "icon")?;
    plan.color = pick(color, COLORS, "color")?;
    Ok(())
}

pub struct Builtin {
    pub id: &'static str,
    pub name_key: &'static str,
    pub class: &'static str,
    pub kind: Kind,
    pub generator: Option<Generator>,
    pub table: Option<&'static str>,
    pub icon: &'static str,
    pub retired: bool,
}

pub fn builtins() -> Vec<Builtin> {
    let gen = |scope: Scope, days: u32| Some(Generator { scope, days });
    vec![
        Builtin {
            id: "bible-365",
            name_key: "plans.bible365",
            class: CLASS_WHOLE_BIBLE,
            kind: Kind::Schedule,
            generator: gen(Scope::Canon, 365),
            table: None,
            icon: "calendar",
            retired: false,
        },
        Builtin {
            id: "bible-180",
            name_key: "plans.bible180",
            class: CLASS_WHOLE_BIBLE,
            kind: Kind::Schedule,
            generator: gen(Scope::Canon, 180),
            table: None,
            icon: "hourglass",
            retired: false,
        },
        Builtin {
            id: "bible-90",
            name_key: "plans.bible90",
            class: CLASS_WHOLE_BIBLE,
            kind: Kind::Schedule,
            generator: gen(Scope::Canon, 90),
            table: None,
            icon: "bolt",
            retired: false,
        },
        Builtin {
            id: "nt-90",
            name_key: "plans.nt90",
            class: CLASS_NEW_TESTAMENT,
            kind: Kind::Schedule,
            generator: gen(Scope::Nt, 90),
            table: None,
            icon: "cross",
            retired: false,
        },
        Builtin {
            id: "chronological",
            name_key: "plans.chronological",
            class: CLASS_WHOLE_BIBLE,
            kind: Kind::Schedule,
            generator: None,
            table: Some("chronological"),
            icon: "timeline",
            retired: false,
        },
        Builtin {
            id: "psalms-proverbs-daily",
            name_key: "plans.psalmsProverbs30",
            class: CLASS_DEVOTIONAL,
            kind: Kind::Schedule,
            generator: None,
            table: Some("psalms-proverbs"),
            icon: "music",
            retired: false,
        },
        Builtin {
            id: "ot-nt4-365",
            name_key: "plans.otNt4Year",
            class: CLASS_WHOLE_BIBLE,
            kind: Kind::Schedule,
            generator: None,
            table: Some("ot-nt4-365"),
            icon: "book",
            retired: false,
        },
        Builtin {
            id: "ot-nt4-180",
            name_key: "plans.otNt4Half",
            class: CLASS_WHOLE_BIBLE,
            kind: Kind::Schedule,
            generator: None,
            table: Some("ot-nt4-180"),
            icon: "mountain",
            retired: false,
        },
        Builtin {
            id: "psalms-proverbs-30",
            name_key: "plans.psalmsProverbs30",
            class: CLASS_DEVOTIONAL,
            kind: Kind::Schedule,
            generator: gen(Scope::Books { books: vec!["Ps".into(), "Prov".into()] }, 30),
            table: None,
            icon: "music",
            retired: true,
        },
    ]
}

pub const TABLE_FORMAT: &str = "plumbline-plan-table-v1";

pub struct PlanTable {
    pub days: u32,
    pub order: Vec<(String, u16)>,
    pub by_day: Option<Vec<Vec<(String, u16)>>>,
    pub tracks: Vec<Vec<(String, u16)>>,
}

pub fn table_schedule(table: &PlanTable, words: &ChapterWords) -> Vec<Vec<(String, u16)>> {
    let shipped = |(b, c): &(String, u16)| *c <= words.chapters(b);
    let walk = |order: &[(String, u16)]| {
        let order: Vec<_> = order.iter().filter(|ch| shipped(ch)).cloned().collect();
        schedule(&order, words, table.days)
    };
    match &table.by_day {
        Some(days) => days
            .iter()
            .map(|day| day.iter().filter(|ch| shipped(ch)).cloned().collect::<Vec<_>>())
            .filter(|day| !day.is_empty())
            .collect(),
        None if table.tracks.is_empty() => walk(&table.order),
        None => {
            let walks: Vec<_> = table.tracks.iter().map(|track| walk(track)).collect();
            let days = walks.iter().map(Vec::len).max().unwrap_or(0);
            (0..days).map(|d| walks.iter().filter_map(|w| w.get(d)).flatten().cloned().collect()).collect()
        }
    }
}

pub fn load_table(home: impl AsRef<Path>, id: &str) -> Option<PlanTable> {
    #[derive(Deserialize)]
    struct WireTable {
        format: String,
        days: u32,
        segments: Vec<(String, u16, u16)>,
        #[serde(default, rename = "byDay")]
        by_day: Option<Vec<Vec<(String, u16)>>>,
        #[serde(default)]
        tracks: Vec<WireTrack>,
    }
    #[derive(Deserialize)]
    struct WireTrack {
        segments: Vec<(String, u16, u16)>,
        #[serde(default)]
        times: u32,
    }
    fn expand(segments: Vec<(String, u16, u16)>) -> Option<Vec<(String, u16)>> {
        let mut order = Vec::new();
        for (book, first, last) in segments {
            if canon::book_by_id(&book).is_none() || first < 1 || last < first {
                return None;
            }
            order.extend((first..=last).map(|c| (book.clone(), c)));
        }
        Some(order)
    }
    let path = home.as_ref().join("data").join(format!("{}.json", store::slug(id, "table")));
    let s = std::fs::read_to_string(path).ok()?;
    let t: WireTable = serde_json::from_str(&s).ok()?;
    if t.format != TABLE_FORMAT || t.days == 0 || t.segments.is_empty() {
        return None;
    }
    let order = expand(t.segments)?;
    let mut tracks = Vec::new();
    for track in t.tracks {
        let once = expand(track.segments)?;
        if once.is_empty() {
            return None;
        }
        let times = track.times.max(1) as usize;
        tracks.push(once.iter().cycle().take(once.len() * times).cloned().collect());
    }
    if let Some(days) = &t.by_day {
        if days.iter().flatten().any(|(book, chapter)| canon::book_by_id(book).is_none() || *chapter < 1) {
            return None;
        }
    }
    Some(PlanTable { days: t.days, order, by_day: t.by_day, tracks })
}

pub fn readable(generator: Option<&Generator>, table: Option<&PlanTable>, has: &dyn Fn(&str) -> bool) -> bool {
    match (generator, table) {
        (Some(g), _) => match &g.scope {
            Scope::Canon => canon::BOOKS.iter().all(|b| has(b.id)),
            Scope::Nt => canon::BOOKS[OT_NT_DIVIDE..].iter().all(|b| has(b.id)),
            Scope::Books { books } => books.iter().all(|b| has(b)),
            Scope::Spans { spans } => spans.iter().all(|(b, _, _)| has(b)),
        },
        (None, Some(t)) => {
            t.order.iter().all(|(b, _)| has(b)) && t.by_day.iter().flatten().flatten().all(|(b, _)| has(b))
        }
        (None, None) => true,
    }
}

pub fn scope_chapters(scope: &Scope, words: &ChapterWords) -> Vec<(String, u16)> {
    if let Scope::Spans { spans } = scope {
        return normalize_spans(spans, words)
            .into_iter()
            .flat_map(|(b, first, last)| (first..=last).map(move |c| (b.clone(), c)))
            .collect();
    }
    let books: Vec<&str> = match scope {
        Scope::Canon => canon::BOOKS.iter().map(|b| b.id).collect(),
        Scope::Nt => canon::BOOKS[OT_NT_DIVIDE..].iter().map(|b| b.id).collect(),
        Scope::Books { books } => {
            canon::BOOKS.iter().map(|b| b.id).filter(|id| books.iter().any(|w| w == id)).collect()
        }
        Scope::Spans { .. } => unreachable!("handled above"),
    };
    let mut out = Vec::new();
    for b in books {
        for c in 1..=words.chapters(b) {
            out.push((b.to_string(), c));
        }
    }
    out
}

pub fn normalize_spans(spans: &[Span], words: &ChapterWords) -> Vec<Span> {
    let index = |b: &str| canon::BOOKS.iter().position(|x| x.id == b);
    let mut clean: Vec<(usize, u16, u16)> = spans
        .iter()
        .filter_map(|(b, first, last)| {
            let i = index(b)?;
            let n = words.chapters(b);
            let first = (*first).max(1);
            let last = (*last).min(n);
            (n > 0 && first <= last).then_some((i, first, last))
        })
        .collect();
    clean.sort_unstable();
    let mut out: Vec<(usize, u16, u16)> = Vec::new();
    for (i, first, last) in clean {
        match out.last_mut() {
            Some((pi, _, plast)) if *pi == i && first <= plast.saturating_add(1) => *plast = (*plast).max(last),
            _ => out.push((i, first, last)),
        }
    }
    out.into_iter().map(|(i, first, last)| (canon::BOOKS[i].id.to_string(), first, last)).collect()
}

pub fn describe_spans(spans: &[Span], words: &ChapterWords, lang: crate::i18n::Lang) -> String {
    let index = |b: &str| canon::BOOKS.iter().position(|x| x.id == b).unwrap_or(usize::MAX);
    let whole = |(b, first, last): &Span| *first == 1 && *last == words.chapters(b);
    let mut groups: Vec<String> = Vec::new();
    let mut run: Option<(usize, usize)> = None;
    let flush = |run: &mut Option<(usize, usize)>, groups: &mut Vec<String>| {
        if let Some((a, z)) = run.take() {
            let name = |i: usize| crate::i18n::book_name(lang, canon::BOOKS[i].id);
            groups.push(if a == z { name(a) } else { format!("{}–{}", name(a), name(z)) });
        }
    };
    for span in normalize_spans(spans, words) {
        let i = index(&span.0);
        if whole(&span) {
            match run {
                Some((a, z)) if z + 1 == i => run = Some((a, i)),
                _ => {
                    flush(&mut run, &mut groups);
                    run = Some((i, i));
                }
            }
        } else {
            flush(&mut run, &mut groups);
            let (b, first, last) = &span;
            let book = crate::i18n::book_name(lang, b);
            groups.push(if first == last {
                crate::i18n::t(lang, "ref.chapter", &[("book", &book), ("chapter", &first.to_string())])
            } else {
                format!("{book} {first}–{last}")
            });
        }
    }
    flush(&mut run, &mut groups);
    groups.join(" · ")
}

pub fn custom_name(g: &Generator, words: &ChapterWords, lang: crate::i18n::Lang) -> Option<String> {
    let Scope::Spans { spans } = &g.scope else { return None };
    let scope = describe_spans(spans, words, lang);
    Some(crate::i18n::plural(
        lang,
        "plans.customName.one",
        "plans.customName.other",
        u64::from(g.days),
        &[("scope", &scope)],
    ))
}

pub fn custom(
    spans: Vec<Span>,
    days: u32,
    words: &ChapterWords,
    now: &str,
    lang: Option<String>,
) -> Result<Plan, Error> {
    if days == 0 {
        return Err(Error::Parse("a plan needs at least one day".into()));
    }
    if scope_chapters(&Scope::Spans { spans: spans.clone() }, words).is_empty() {
        return Err(Error::Parse("a plan needs at least one chapter".into()));
    }
    Ok(Plan {
        format: FORMAT.to_string(),
        id: format!("custom-{}", store::new_id()),
        kind: Kind::Schedule,
        class: None,
        generator: Some(Generator { scope: Scope::Spans { spans }, days }),
        table: None,
        started: now.to_string(),
        lang,
        done: Vec::new(),
        done_on: Default::default(),
        tag: None,
        swept: Default::default(),
        paused: false,
        icon: None,
        color: None,
        name: None,
        count_from: None,
        finished: 0,
        extra: Map::new(),
    })
}

pub fn schedule(order: &[(String, u16)], words: &ChapterWords, days: u32) -> Vec<Vec<(String, u16)>> {
    let n = order.len();
    if n == 0 {
        return Vec::new();
    }
    let days = (days.max(1) as usize).min(n);
    let total: u64 = order.iter().map(|(b, c)| u64::from(words.words(b, *c).max(1))).sum();

    let mut out: Vec<Vec<(String, u16)>> = Vec::with_capacity(days);
    let mut cur: Vec<(String, u16)> = Vec::new();
    let mut cum: u64 = 0;
    for (i, (b, c)) in order.iter().enumerate() {
        cur.push((b.clone(), *c));
        cum += u64::from(words.words(b, *c).max(1));
        let day = out.len();
        if day + 1 < days {
            let chapters_left = n - i - 1;
            let days_left = days - day - 1;
            let boundary = total * (day as u64 + 1) / days as u64;
            if cum >= boundary || chapters_left == days_left {
                out.push(std::mem::take(&mut cur));
            }
        }
    }
    out.push(cur);
    out
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Today {
    pub day: u32,
    pub chapters: Vec<(String, u16)>,
    pub days_done: u32,
    pub days_total: u32,
}

pub fn read_after(plan: &Plan, last_read: Option<&str>, after: Option<&str>) -> bool {
    counts(plan, last_read) && after.is_none_or(|day| last_read.is_some_and(|read| read > day))
}

pub type Namings = Vec<Vec<Option<u32>>>;

pub fn earlier_namings(sched: &[Vec<(String, u16)>]) -> Namings {
    let mut last: HashMap<(&str, u16), u32> = HashMap::new();
    sched
        .iter()
        .enumerate()
        .map(|(i, chs)| {
            let day = i as u32 + 1;
            chs.iter().map(|(b, c)| last.insert((b.as_str(), *c), day).filter(|earlier| *earlier != day)).collect()
        })
        .collect()
}

pub fn names_a_chapter_again(sched: &[Vec<(String, u16)>]) -> bool {
    earlier_namings(sched).iter().flatten().any(Option::is_some)
}

pub fn day_reads(
    plan: &Plan,
    sched: &[Vec<(String, u16)>],
    earlier: &Namings,
    day: u32,
    is_read: &impl Fn(&str, u16, Option<&str>) -> bool,
) -> Vec<bool> {
    let at = day as usize - 1;
    let (Some(chs), Some(before)) = (sched.get(at), earlier.get(at)) else { return Vec::new() };
    chs.iter()
        .zip(before)
        .map(|((b, c), earlier)| match earlier {
            None => is_read(b, *c, None),
            Some(day) => plan.done_on.get(day).is_some_and(|done| is_read(b, *c, Some(done))),
        })
        .collect()
}

fn day_done(
    plan: &Plan,
    sched: &[Vec<(String, u16)>],
    earlier: &Namings,
    day: u32,
    is_read: &impl Fn(&str, u16, Option<&str>) -> bool,
) -> bool {
    if plan.done.contains(&day) {
        return true;
    }
    let reads = day_reads(plan, sched, earlier, day, is_read);
    !reads.is_empty() && reads.iter().all(|read| *read)
}

pub fn next_day(
    plan: &Plan,
    sched: &[Vec<(String, u16)>],
    is_read: impl Fn(&str, u16, Option<&str>) -> bool,
) -> Option<Today> {
    let total = sched.len() as u32;
    let earlier = earlier_namings(sched);
    let mut days_done = 0;
    let mut next: Option<u32> = None;
    for d in 1..=total {
        if day_done(plan, sched, &earlier, d, &is_read) {
            days_done += 1;
        } else if next.is_none() {
            next = Some(d);
        }
    }
    next.map(|day| Today { day, chapters: sched[day as usize - 1].clone(), days_done, days_total: total })
}

pub fn done_today(plan: &Plan, frontier: Option<u32>, today: &str) -> bool {
    plan.done_on.iter().any(|(day, date)| frontier.is_none_or(|f| *day < f) && date == today)
}

pub fn note_first_read(
    plan: &mut Plan,
    sched: &[Vec<(String, u16)>],
    book: &str,
    chapter: u16,
    is_read: impl Fn(&str, u16, Option<&str>) -> bool,
    date: &str,
) -> bool {
    let earlier = earlier_namings(sched);
    let mut changed = false;
    for (i, chs) in sched.iter().enumerate() {
        let day = i as u32 + 1;
        if plan.done.contains(&day) || !chs.iter().any(|(b, c)| b == book && *c == chapter) {
            continue;
        }
        if day_reads(plan, sched, &earlier, day, &is_read).iter().all(|read| *read) {
            changed |= mark_done(plan, day, date);
        }
    }
    changed
}

pub fn mark_done(plan: &mut Plan, day: u32, date: &str) -> bool {
    match plan.done.binary_search(&day) {
        Ok(_) => false,
        Err(at) => {
            plan.done.insert(at, day);
            plan.done_on.insert(day, date.to_string());
            true
        }
    }
}

pub fn sweep(plan: &mut Plan, book: &str, chapter: u16) -> bool {
    let chs = plan.swept.entry(book.to_string()).or_default();
    match chs.binary_search(&chapter) {
        Ok(_) => false,
        Err(at) => {
            chs.insert(at, chapter);
            true
        }
    }
}

pub fn is_swept(plan: &Plan, book: &str, chapter: u16) -> bool {
    plan.swept.get(book).is_some_and(|chs| chs.binary_search(&chapter).is_ok())
}

pub fn sweep_progress(plan: &Plan, scope_total: usize) -> (usize, usize) {
    (plan.swept.values().map(Vec::len).sum(), scope_total)
}

fn plans_dir(home: impl AsRef<Path>) -> PathBuf {
    home.as_ref().join("plans")
}

fn plan_path(home: impl AsRef<Path>, id: &str) -> PathBuf {
    plans_dir(home).join(format!("{}.json", store::slug(id, "plan")))
}

pub fn load_plans(home: impl AsRef<Path>) -> (Vec<Plan>, Vec<String>) {
    let mut plans = Vec::new();
    let mut errs = Vec::new();
    let dir = plans_dir(&home);
    let entries = match std::fs::read_dir(&dir) {
        Ok(e) => e,
        Err(_) => return (plans, errs),
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.extension().is_some_and(|x| x == "json")
                && !p.file_name().and_then(|n| n.to_str()).is_some_and(store::is_temp_name)
        })
        .collect();
    files.sort();
    for path in files {
        match std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|s| serde_json::from_str::<Plan>(&s).map_err(|e| e.to_string()))
        {
            Ok(p) if p.format == FORMAT => plans.push(p),
            Ok(p) => errs.push(format!("{}: unknown format {:?}", path.display(), p.format)),
            Err(e) => errs.push(format!("{}: {e}", path.display())),
        }
    }
    (plans, errs)
}

pub fn class_conflict<'a>(loaded: &'a [Plan], class: &str) -> Option<&'a Plan> {
    loaded.iter().find(|p| p.class.as_deref() == Some(class))
}

pub fn write_plan(home: impl AsRef<Path>, plan: &Plan) -> Result<(), Error> {
    let dir = plans_dir(&home);
    std::fs::create_dir_all(&dir).map_err(|e| Error::Io { path: dir.display().to_string(), source: e })?;
    let json = serde_json::to_string(plan).map_err(|e| Error::Parse(e.to_string()))?;
    store::write_atomic(plan_path(&home, &plan.id), &json)
}

pub fn remove_plan(home: impl AsRef<Path>, id: &str) -> Result<bool, Error> {
    let path = plan_path(&home, id);
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(Error::Io { path: path.display().to_string(), source: e }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus;
    use std::path::PathBuf;

    #[test]
    fn a_plan_is_readable_only_in_a_bible_holding_every_book_it_names() {
        let new_testament = |b: &str| canon::BOOKS[OT_NT_DIVIDE..].iter().any(|k| k.id == b);
        let whole = |_: &str| true;
        let generator = |scope| Generator { scope, days: 30 };
        let canon_wide = generator(Scope::Canon);
        let nt = generator(Scope::Nt);
        let psalms = generator(Scope::Books { books: vec!["Ps".to_string()] });
        let mark = generator(Scope::Spans { spans: vec![("Mark".to_string(), 1, 16)] });
        assert!(readable(Some(&canon_wide), None, &whole));
        assert!(!readable(Some(&canon_wide), None, &new_testament));
        assert!(readable(Some(&nt), None, &new_testament));
        assert!(!readable(Some(&psalms), None, &new_testament));
        assert!(readable(Some(&mark), None, &new_testament));
        assert!(readable(None, None, &new_testament));
    }

    fn toy() -> corpus::Corpus {
        fn verse(b: &str, c: u16, v: u16, words: usize) -> String {
            let toks: Vec<String> = (0..words).map(|i| format!(r#"["","w{i}","",[],0]"#)).collect();
            format!(r#"{{"b":"{b}","c":{c},"v":{v},"t":[{}]}}"#, toks.join(","))
        }
        let mut lines = vec![serde_json::to_string(&corpus::corpus_header(canon::TOKENIZATION_VERSION, 8)).unwrap()];
        for v in 1..=5 {
            lines.push(verse("Gen", 1, v, 2));
        }
        for v in 1..=2 {
            lines.push(verse("Gen", 2, v, 10));
        }
        lines.push(verse("Gen", 3, 1, 5));
        corpus::from_str(&lines.join("\n")).unwrap()
    }

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("plumbline-plan-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn plan(id: &str, class: Option<&str>) -> Plan {
        Plan {
            format: FORMAT.into(),
            id: id.into(),
            kind: Kind::Schedule,
            class: class.map(Into::into),
            generator: Some(Generator { scope: Scope::Canon, days: 3 }),
            table: None,
            started: "2026-08-08T12:00:00Z".into(),
            lang: Some("en".into()),
            done: Vec::new(),
            done_on: BTreeMap::new(),
            tag: None,
            swept: BTreeMap::new(),
            paused: false,
            icon: None,
            color: None,
            name: None,
            count_from: None,
            finished: 0,
            extra: Map::new(),
        }
    }

    #[test]
    fn a_plan_file_keeps_a_key_this_build_does_not_know() {
        let home = scratch("unknown-key");
        let dir = home.join("plans");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("p1.json"),
            r#"{"format":"plumbline-plan-v1","id":"p1","kind":"schedule","generator":{"scope":"canon","days":3},
                "started":"2026-08-08T12:00:00Z","done":[1],"doneOn":{"1":"2026-08-08"},"aLaterBuildsKey":{"n":7}}"#,
        )
        .unwrap();
        let (plans, skipped) = load_plans(&home);
        assert!(skipped.is_empty(), "{skipped:?}");
        assert_eq!(plans[0].done_on.get(&1).map(String::as_str), Some("2026-08-08"));
        let mut plan = plans[0].clone();
        plan.paused = true;
        write_plan(&home, &plan).unwrap();
        let back: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("p1.json")).unwrap()).unwrap();
        assert_eq!(back["aLaterBuildsKey"]["n"], 7);
        assert_eq!(back["paused"], true);
        assert_eq!(back["doneOn"]["1"], "2026-08-08");
    }

    #[test]
    fn every_builtin_wears_its_own_icon_from_the_vocabulary() {
        let all = builtins();
        for b in &all {
            assert!(ICONS.contains(&b.icon), "{}: icon {:?} is not in ICONS", b.id, b.icon);
            if b.retired {
                continue;
            }
            let offered = all.iter().filter(|x| !x.retired && x.icon == b.icon).count();
            assert_eq!(offered, 1, "{}: icon {:?} is shared", b.id, b.icon);
        }
        assert!(ICONS.contains(&DEFAULT_ICON));
    }

    #[test]
    fn appearance_is_validated_stored_and_read_back_with_defaults() {
        let mut p = plan("nt-90", Some(CLASS_NEW_TESTAMENT));
        assert_eq!(effective_icon(&p), "cross");
        assert_eq!(p.color, None);
        assert!(!serde_json::to_string(&p).unwrap().contains("icon"), "absent fields stay off the disk");
        set_appearance(&mut p, Some("star"), Some("rose")).unwrap();
        let back: Plan = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!((effective_icon(&back), back.color.as_deref()), ("star", Some("rose")));
        set_appearance(&mut p, Some(""), None).unwrap();
        assert_eq!((effective_icon(&p), p.color.as_deref()), ("cross", None));
        assert!(set_appearance(&mut p, Some("dragon"), None).is_err());
        assert!(set_appearance(&mut p, None, Some("#ff0000")).is_err());
        p.icon = Some("telescope".into());
        assert_eq!(effective_icon(&p), "cross");
        let c = plan("custom-abc", None);
        assert_eq!(effective_icon(&c), DEFAULT_ICON);
    }

    #[test]
    fn a_schedule_covers_every_chapter_once_with_no_empty_day() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let order = scope_chapters(&Scope::Canon, &w);
        assert_eq!(order.len(), 3, "the toy corpus has three chapters");
        for days in 1..=5u32 {
            let s = schedule(&order, &w, days);
            assert_eq!(s.len(), days.min(3) as usize, "days clamp to the chapter count");
            assert!(s.iter().all(|d| !d.is_empty()), "no day may be empty at days={days}");
            let flat: Vec<_> = s.iter().flatten().cloned().collect();
            assert_eq!(flat, order, "every chapter exactly once, in order (days={days})");
        }
    }

    #[test]
    fn the_walk_balances_by_words_not_chapters() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let s = schedule(&scope_chapters(&Scope::Canon, &w), &w, 2);
        assert_eq!(s[0].len(), 2, "day 1 runs to the word boundary");
        assert_eq!(s[1], vec![("Gen".to_string(), 3)]);
    }

    #[test]
    fn a_books_scope_reads_in_canon_order_whatever_order_it_was_written() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let order = scope_chapters(&Scope::Books { books: vec!["Rev".into(), "Gen".into()] }, &w);
        assert_eq!(order.len(), 3);
        assert!(order.iter().all(|(b, _)| b == "Gen"));
    }

    #[test]
    fn spans_normalize_to_a_canon_ordered_walk_with_no_chapter_twice() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let spans: Vec<Span> =
            vec![("Gen".into(), 2, 9), ("Rev".into(), 1, 22), ("Gen".into(), 1, 1), ("Gen".into(), 3, 2)];
        assert_eq!(normalize_spans(&spans, &w), vec![("Gen".to_string(), 1, 3)]);
        let order = scope_chapters(&Scope::Spans { spans: spans.clone() }, &w);
        assert_eq!(order, vec![("Gen".to_string(), 1), ("Gen".to_string(), 2), ("Gen".to_string(), 3)]);
        let two: Vec<Span> = vec![("Gen".into(), 1, 1), ("Gen".into(), 3, 3)];
        assert_eq!(normalize_spans(&two, &w), vec![("Gen".to_string(), 1, 1), ("Gen".to_string(), 3, 3)]);
        let g = Generator { scope: Scope::Spans { spans: two }, days: 2 };
        assert_eq!(
            serde_json::to_string(&g).unwrap(),
            r#"{"scope":"spans","spans":[["Gen",1,1],["Gen",3,3]],"days":2}"#
        );
    }

    #[test]
    fn a_custom_plan_is_named_from_its_spans_and_refuses_an_empty_one() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let en = crate::i18n::Lang::En;
        assert_eq!(describe_spans(&[("Gen".into(), 1, 3)], &w, en), "Genesis");
        assert_eq!(describe_spans(&[("Gen".into(), 1, 2)], &w, en), "Genesis 1–2");
        assert_eq!(describe_spans(&[("Gen".into(), 3, 3)], &w, en), "Genesis 3");
        let p = custom(vec![("Gen".into(), 1, 2)], 2, &w, "2026-11-01T12:00:00Z", None).unwrap();
        assert!(p.id.starts_with("custom-"));
        assert_eq!(p.class, None, "no class: custom plans do not compete");
        assert_eq!(custom_name(p.generator.as_ref().unwrap(), &w, en).unwrap(), "Genesis 1–2 · 2 days");
        let one = custom(vec![("Gen".into(), 1, 2)], 1, &w, "2026-11-01T12:00:00Z", None).unwrap();
        assert_eq!(custom_name(one.generator.as_ref().unwrap(), &w, en).unwrap(), "Genesis 1–2 · 1 day");
        assert_eq!(custom_name(&Generator { scope: Scope::Nt, days: 90 }, &w, en), None);
        assert!(custom(vec![("Rev".into(), 1, 22)], 10, &w, "2026-11-01T12:00:00Z", None).is_err());
        assert!(custom(vec![("Gen".into(), 1, 2)], 0, &w, "2026-11-01T12:00:00Z", None).is_err());
    }

    #[test]
    fn next_day_derives_from_the_reader_not_the_calendar() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let sched = schedule(&scope_chapters(&Scope::Canon, &w), &w, 3);
        let p = plan("bible-3", Some(CLASS_WHOLE_BIBLE));

        let t = next_day(&p, &sched, |_, _, _| false).unwrap();
        assert_eq!((t.day, t.days_done, t.days_total), (1, 0, 3));

        let t = next_day(&p, &sched, |b, ch, _| (b, ch) == ("Gen", 1)).unwrap();
        assert_eq!((t.day, t.days_done), (2, 1));

        let t = next_day(&p, &sched, |b, ch, _| (b, ch) == ("Gen", 1) || (b, ch) == ("Gen", 3)).unwrap();
        assert_eq!((t.day, t.days_done), (2, 2));

        assert!(next_day(&p, &sched, |_, _, _| true).is_none());
    }

    #[test]
    fn done_today_retires_the_day_a_days_worth_was_read() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let sched = schedule(&scope_chapters(&Scope::Canon, &w), &w, 2);
        assert_eq!(sched[0].len(), 2, "day 1 must span two chapters for the leftover case");
        let mut p = plan("bible-2", Some(CLASS_WHOLE_BIBLE));
        let read = |gen1: bool, gen2: bool| {
            move |b: &str, ch: u16, _: Option<&str>| b == "Gen" && ((ch == 1 && gen1) || (ch == 2 && gen2))
        };

        assert!(!done_today(&p, Some(1), "2026-08-12"));
        assert!(!note_first_read(&mut p, &sched, "Gen", 1, read(true, false), "2026-08-11"));
        assert!(p.done_on.is_empty());
        assert!(!done_today(&p, Some(1), "2026-08-11"));
        assert!(note_first_read(&mut p, &sched, "Gen", 2, read(true, true), "2026-08-12"));
        assert_eq!(p.done_on[&1], "2026-08-12");
        assert_eq!(p.done, vec![1], "the cache is kept in step");
        assert!(done_today(&p, Some(2), "2026-08-12"));
        assert!(!done_today(&p, Some(2), "2026-08-13"));
    }

    #[test]
    fn a_chapter_read_for_another_plan_does_not_retire_this_ones_chip() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let sched = schedule(&scope_chapters(&Scope::Canon, &w), &w, 3);
        assert_eq!(sched.iter().map(Vec::len).collect::<Vec<_>>(), vec![1, 1, 1], "one chapter a day");
        let mut p = plan("bible-3", Some(CLASS_WHOLE_BIBLE));
        let today = "2026-09-23";

        let gen3 = |b: &str, ch: u16, _: Option<&str>| b == "Gen" && ch == 3;
        assert!(note_first_read(&mut p, &sched, "Gen", 3, gen3, today));
        assert_eq!(p.done_on[&3], today);
        assert!(!done_today(&p, Some(1), today), "a day ahead of the frontier is not today's");

        let gen1_3 = |b: &str, ch: u16, _: Option<&str>| b == "Gen" && (ch == 1 || ch == 3);
        assert!(note_first_read(&mut p, &sched, "Gen", 1, gen1_3, today));
        assert!(done_today(&p, Some(2), today));

        assert!(!note_first_read(&mut p, &sched, "Gen", 1, gen1_3, "2026-09-24"));
        assert_eq!(p.done_on[&1], today);
        assert!(!done_today(&p, Some(2), "2026-09-24"), "yesterday's day, re-read today, is not today's");

        let all = |b: &str, _: u16, _: Option<&str>| b == "Gen";
        assert!(note_first_read(&mut p, &sched, "Gen", 2, all, "2026-09-25"));
        assert!(done_today(&p, None, "2026-09-25"));
    }

    #[test]
    fn a_cached_done_day_survives_its_reading_record_being_cleared() {
        let c = toy();
        let w = ChapterWords::build(&c);
        let sched = schedule(&scope_chapters(&Scope::Canon, &w), &w, 3);
        let mut p = plan("bible-3", Some(CLASS_WHOLE_BIBLE));
        assert!(mark_done(&mut p, 1, "2026-08-12"));
        assert!(!mark_done(&mut p, 1, "2026-08-13"), "recording twice is a no-op");
        assert_eq!(p.done_on[&1], "2026-08-12", "and keeps the first date");
        let t = next_day(&p, &sched, |_, _, _| false).unwrap();
        assert_eq!((t.day, t.days_done), (2, 1));
    }

    #[test]
    fn sweep_records_once_and_progress_counts_the_scope() {
        let mut p = plan("run-grace", None);
        p.kind = Kind::ConceptStudy;
        p.tag = Some("grace".into());
        assert!(sweep(&mut p, "Gen", 2));
        assert!(!sweep(&mut p, "Gen", 2), "sweeping twice is a no-op");
        assert!(sweep(&mut p, "Gen", 1));
        assert!(is_swept(&p, "Gen", 1) && !is_swept(&p, "Gen", 3));
        assert_eq!(sweep_progress(&p, 3), (2, 3));
        assert_eq!(p.swept["Gen"], vec![1, 2], "chapters stay sorted");
    }

    #[test]
    fn the_store_round_trips_and_reports_damage_without_destroying_it() {
        let home = scratch("store");
        let mut p = plan("bible-365", Some(CLASS_WHOLE_BIBLE));
        mark_done(&mut p, 4, "2026-08-12");
        write_plan(&home, &p).unwrap();

        let mut run = plan("run-grace", None);
        run.kind = Kind::ConceptStudy;
        run.tag = Some("grace".into());
        write_plan(&home, &run).unwrap();

        std::fs::write(plans_dir(&home).join("broken.json"), "{not json").unwrap();

        let (plans, errs) = load_plans(&home);
        assert_eq!(plans.len(), 2);
        assert_eq!(errs.len(), 1, "the damaged file is one report: {errs:?}");
        assert!(std::fs::read_to_string(plans_dir(&home).join("broken.json")).is_ok(), "never overwritten");
        assert_eq!(plans.iter().find(|q| q.id == "bible-365").unwrap(), &p, "round-trips whole");

        assert_eq!(class_conflict(&plans, CLASS_WHOLE_BIBLE).unwrap().id, "bible-365");
        assert!(class_conflict(&plans, CLASS_DEVOTIONAL).is_none());

        assert!(remove_plan(&home, "bible-365").unwrap());
        assert!(!remove_plan(&home, "bible-365").unwrap());
        let (plans, _) = load_plans(&home);
        assert_eq!(plans.len(), 1);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_file_from_a_future_version_is_read_past_not_lost() {
        let home = scratch("future");
        std::fs::create_dir_all(plans_dir(&home)).unwrap();
        std::fs::write(
            plan_path(&home, "bible-365"),
            r#"{"format":"plumbline-plan-v1","id":"bible-365","kind":"schedule","class":"wholeBible",
                "generator":{"scope":"canon","days":365},"started":"2026-08-08T12:00:00Z",
                "done":[1],"futureField":{"x":1}}"#,
        )
        .unwrap();
        std::fs::write(
            plan_path(&home, "vNext"),
            r#"{"format":"plumbline-plan-v9","id":"vNext","kind":"schedule","started":"s"}"#,
        )
        .unwrap();
        let (plans, errs) = load_plans(&home);
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].done, vec![1]);
        assert_eq!(errs.len(), 1);
        assert!(errs[0].contains("plumbline-plan-v9"), "{errs:?}");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn builtins_are_wired_for_what_the_picker_needs() {
        let all = builtins();
        for b in &all {
            assert!(b.generator.is_some() != b.table.is_some(), "{}: generator XOR table", b.id);
        }
        let whole: Vec<_> = all.iter().filter(|b| b.class == CLASS_WHOLE_BIBLE).map(|b| b.id).collect();
        assert_eq!(whole, vec!["bible-365", "bible-180", "bible-90", "chronological", "ot-nt4-365", "ot-nt4-180"]);
        let chrono = all.iter().find(|b| b.id == "chronological").unwrap();
        assert_eq!(chrono.table, Some("chronological"));
        assert!(all.iter().any(|b| b.class == CLASS_NEW_TESTAMENT));
        assert!(all.iter().any(|b| b.class == CLASS_DEVOTIONAL));
    }

    fn shipped_home() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn psalter() -> ChapterWords {
        let mut per_book: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        per_book.insert("Ps".into(), vec![100; 150]);
        per_book.insert("Prov".into(), vec![100; 31]);
        ChapterWords::from_counts(per_book)
    }

    #[test]
    fn psalms_and_proverbs_are_each_read_once_five_psalms_and_a_proverb_a_day() {
        let table = load_table(shipped_home(), "psalms-proverbs").expect("the shipped table loads");
        let sched = table_schedule(&table, &psalter());
        assert_eq!(sched.len(), 30);
        for (i, day) in sched.iter().enumerate() {
            let n = i as u16 + 1;
            let mut want: Vec<(String, u16)> = (0..5).map(|k| ("Ps".to_string(), n + 30 * k)).collect();
            want.push(("Prov".into(), n));
            if n == 30 {
                want.push(("Prov".into(), 31));
            }
            assert_eq!(day, &want, "day {n}");
        }
        let mut all: Vec<(String, u16)> = sched.into_iter().flatten().collect();
        all.sort();
        let mut every: Vec<(String, u16)> = (1..=31).map(|c| ("Prov".to_string(), c)).collect();
        every.extend((1..=150).map(|c| ("Ps".to_string(), c)));
        assert_eq!(all, every, "every psalm and every proverb exactly once");
    }

    fn even_canon(table: &PlanTable) -> ChapterWords {
        let mut per_book: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        for (book, chapter) in &table.order {
            let slot = per_book.entry(book.clone()).or_default();
            slot.resize(slot.len().max(*chapter as usize), 100);
        }
        ChapterWords::from_counts(per_book)
    }

    #[test]
    fn the_old_testament_is_read_once_beside_four_readings_of_the_new() {
        let old = |b: &str| canon::BOOKS[..OT_NT_DIVIDE].iter().any(|k| k.id == b);
        for (id, days) in [("ot-nt4-365", 365), ("ot-nt4-180", 180)] {
            let table = load_table(shipped_home(), id).expect("the shipped table loads");
            let words = even_canon(&table);
            let sched = table_schedule(&table, &words);
            assert_eq!(sched.len(), days, "{id}");
            let mut named: BTreeMap<(String, u16), u32> = BTreeMap::new();
            for (i, day) in sched.iter().enumerate() {
                assert!(day.iter().any(|(b, _)| old(b)), "{id}: day {} reads the Old Testament", i + 1);
                assert!(day.iter().any(|(b, _)| !old(b)), "{id}: day {} reads the New Testament", i + 1);
                let mut once = day.clone();
                once.sort();
                once.dedup();
                assert_eq!(once.len(), day.len(), "{id}: day {} names no chapter twice", i + 1);
                for ch in day {
                    *named.entry(ch.clone()).or_default() += 1;
                }
            }
            assert_eq!(named.len(), table.order.len(), "{id}: every chapter of the canon is named");
            for ((book, chapter), times) in &named {
                assert_eq!(*times, if old(book) { 1 } else { 4 }, "{id}: {book} {chapter}");
            }
            assert_eq!(sched[0][0], ("Gen".to_string(), 1));
            assert!(sched[0].contains(&("Matt".to_string(), 1)));
            let last = sched.last().unwrap();
            assert!(last.contains(&("Mal".to_string(), 4)), "{id}: the Old Testament ends on the last day");
            assert_eq!(last.last(), Some(&("Rev".to_string(), 22)), "{id}: and so does the fourth New Testament");
            assert!(names_a_chapter_again(&sched));
            assert!(readable(None, Some(&table), &|_| true));
            assert!(!readable(None, Some(&table), &|b| !old(b)), "{id}: not offered without the Old Testament");
        }
    }

    fn read_on<'a>(
        plan: &'a Plan,
        reads: &'a [(&'a str, u16, &'a str)],
    ) -> impl Fn(&str, u16, Option<&str>) -> bool + 'a {
        move |book, chapter, after| {
            let last = reads.iter().rev().find(|(b, c, _)| *b == book && *c == chapter).map(|(_, _, day)| *day);
            read_after(plan, last, after)
        }
    }

    #[test]
    fn a_chapter_named_again_is_read_only_by_a_later_reading() {
        let ch = |b: &str, c: u16| (b.to_string(), c);
        let sched = vec![vec![ch("Gen", 1), ch("Matt", 1)], vec![ch("Gen", 2), ch("Matt", 1)]];
        assert_eq!(earlier_namings(&sched), vec![vec![None, None], vec![None, Some(1)]]);
        let mut p = plan("ot-nt4-365", Some(CLASS_WHOLE_BIBLE));
        p.count_from = Some("2026-03-01".into());

        let first = [("Gen", 1, "2026-03-01"), ("Matt", 1, "2026-03-01")];
        let counted = p.clone();
        assert!(note_first_read(&mut p, &sched, "Matt", 1, read_on(&counted, &first), "2026-03-01"));
        assert_eq!(p.done, vec![1], "the one reading closes the first naming only");

        let second = [("Gen", 1, "2026-03-01"), ("Matt", 1, "2026-03-01"), ("Gen", 2, "2026-03-02")];
        let counted = p.clone();
        assert!(!note_first_read(&mut p, &sched, "Gen", 2, read_on(&counted, &second), "2026-03-02"));
        let t = next_day(&p, &sched, read_on(&p, &second)).unwrap();
        assert_eq!((t.day, t.days_done), (2, 1));
        let earlier = earlier_namings(&sched);
        assert_eq!(day_reads(&p, &sched, &earlier, 2, &read_on(&p, &second)), vec![true, false]);

        let third = [("Gen", 1, "2026-03-01"), ("Gen", 2, "2026-03-02"), ("Matt", 1, "2026-03-02")];
        let counted = p.clone();
        assert!(note_first_read(&mut p, &sched, "Matt", 1, read_on(&counted, &third), "2026-03-02"));
        assert_eq!(p.done, vec![1, 2]);
        assert!(next_day(&p, &sched, read_on(&p, &third)).is_none());
    }

    #[test]
    fn one_reading_does_not_close_two_namings_of_a_chapter() {
        let ch = |b: &str, c: u16| (b.to_string(), c);
        let sched = vec![vec![ch("Matt", 1)], vec![ch("Matt", 1)]];
        let mut p = plan("ot-nt4-365", Some(CLASS_WHOLE_BIBLE));
        let reads = [("Matt", 1, "2026-03-01")];
        let counted = p.clone();
        assert!(note_first_read(&mut p, &sched, "Matt", 1, read_on(&counted, &reads), "2026-03-01"));
        assert_eq!(p.done, vec![1]);
        assert_eq!(next_day(&p, &sched, read_on(&p, &reads)).unwrap().day, 2);
    }

    #[test]
    fn a_table_of_tracks_reads_each_track_across_the_same_days() {
        let home = scratch("tracks");
        std::fs::create_dir_all(home.join("data")).unwrap();
        let write = |json: &str| std::fs::write(home.join("data").join("paired.json"), json).unwrap();
        write(
            r#"{"format":"plumbline-plan-table-v1","days":3,"segments":[["Gen",1,3]],"tracks":[{"segments":[["Gen",1,3]]},{"segments":[["Gen",2,2]],"times":3}]}"#,
        );
        let t = load_table(&home, "paired").unwrap();
        let ch = |c: u16| ("Gen".to_string(), c);
        assert_eq!(t.tracks, vec![vec![ch(1), ch(2), ch(3)], vec![ch(2), ch(2), ch(2)]]);
        let sched = table_schedule(&t, &ChapterWords::build(&toy()));
        assert_eq!(sched, vec![vec![ch(1), ch(2)], vec![ch(2), ch(2)], vec![ch(3), ch(2)]]);
        assert_eq!(
            earlier_namings(&sched),
            vec![vec![None, None], vec![Some(1), None], vec![None, Some(2)]],
            "a chapter named twice in one day is asked for once"
        );
        write(r#"{"format":"plumbline-plan-table-v1","days":3,"segments":[["Gen",1,3]],"tracks":[{"segments":[]}]}"#);
        assert!(load_table(&home, "paired").is_none());
        write(
            r#"{"format":"plumbline-plan-table-v1","days":3,"segments":[["Gen",1,3]],"tracks":[{"segments":[["Nope",1,1]]}]}"#,
        );
        assert!(load_table(&home, "paired").is_none());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn the_retired_month_plan_is_not_offered_and_keeps_its_own_schedule() {
        let all = builtins();
        let old = all.iter().find(|b| b.id == "psalms-proverbs-30").expect("its row stays for plans under way");
        assert!(old.retired);
        let g = old.generator.clone().expect("it keeps its generator");
        let sched = schedule(&scope_chapters(&g.scope, &psalter()), &psalter(), g.days);
        assert_eq!(sched[0][0], ("Ps".to_string(), 1));
        assert_eq!(sched[0][1], ("Ps".to_string(), 2), "the old plan still walks the psalms in order");
        let offered: Vec<_> = all.iter().filter(|b| !b.retired && b.class == CLASS_DEVOTIONAL).map(|b| b.id).collect();
        assert_eq!(offered, vec!["psalms-proverbs-daily"]);
    }

    #[test]
    fn a_curated_table_loads_expands_and_refuses_damage() {
        let home = std::env::temp_dir().join(format!("plumbline-plan-table-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("data")).unwrap();
        let write = |json: &str| std::fs::write(home.join("data").join("chronological.json"), json).unwrap();

        assert!(load_table(&home, "chronological").is_none());

        write(
            r#"{"format":"plumbline-plan-table-v1","id":"chronological","days":3,"segments":[["Gen",1,2],["Job",1,1],["Gen",3,3]]}"#,
        );
        let t = load_table(&home, "chronological").unwrap();
        assert_eq!(t.days, 3);
        assert_eq!(t.order, vec![("Gen".into(), 1), ("Gen".into(), 2), ("Job".into(), 1), ("Gen".into(), 3)]);

        write(r#"{"format":"plumbline-plan-table-v9","days":3,"segments":[["Gen",1,2]]}"#);
        assert!(load_table(&home, "chronological").is_none());
        write(r#"{"format":"plumbline-plan-table-v1","days":3,"segments":[["Genesis",1,2]]}"#);
        assert!(load_table(&home, "chronological").is_none());
        write(r#"{"format":"plumbline-plan-table-v1","days":3,"segments":[["Gen",5,2]]}"#);
        assert!(load_table(&home, "chronological").is_none());
        write(r#"{"format":"plumbline-plan-table-v1","days":3,"segments":[]}"#);
        assert!(load_table(&home, "chronological").is_none());

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_plan_started_again_counts_only_reading_from_that_day() {
        let mut p =
            custom(vec![("Gen".into(), 1, 3)], 3, &ChapterWords::build(&toy()), "2026-03-01T08:00:00Z", None).unwrap();
        assert!(counts(&p, Some("2026-03-02")), "a first run counts any read");
        assert!(!counts(&p, None));
        mark_done(&mut p, 1, "2026-03-02");
        p.paused = true;
        set_name(&mut p, Some("  Genesis opening  "));
        restart(&mut p, "2026-06-01T08:00:00Z", "2026-06-01", true);
        assert_eq!((p.done.len(), p.done_on.len(), p.paused, p.finished), (0, 0, false, 1));
        assert_eq!(p.name.as_deref(), Some("Genesis opening"), "the name stays, trimmed");
        assert!(!counts(&p, Some("2026-03-02")), "read before the run began");
        assert!(counts(&p, Some("2026-06-01")), "read the day it began");
        restart(&mut p, "2026-06-02T08:00:00Z", "2026-06-02", false);
        assert_eq!(p.finished, 1, "leaving an unfinished run is not a finish");
        set_name(&mut p, Some("   "));
        assert_eq!(p.name, None, "a blank name clears it");
    }

    #[test]
    fn a_plan_file_without_the_new_fields_writes_none_of_them() {
        let p =
            custom(vec![("Gen".into(), 1, 3)], 3, &ChapterWords::build(&toy()), "2026-03-01T08:00:00Z", None).unwrap();
        let json = serde_json::to_string(&p).unwrap();
        for key in ["name", "countFrom", "finished"] {
            assert!(!json.contains(key), "{key} in {json}");
        }
    }
}
