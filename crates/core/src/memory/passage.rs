use std::collections::HashSet;

use super::*;

pub fn learned(card: &Card) -> bool {
    card.reps > 0 || card.reviews.iter().any(|r| r.grade.passed()) || card.extra.contains_key(SPLIT_FROM)
}

pub const SPLIT_FROM: &str = "splitFrom";

fn undivided(card: &Card) -> bool {
    card.through.is_some() && !card.per_verse
}

fn inherited(head: &Card, verse: VRef) -> Card {
    let mut card = Card::new(verse, &head.tok_version, &head.created);
    card.extra.insert(SPLIT_FROM.to_string(), Value::String(head.verse.ref_key()));
    Card { ease: head.ease, interval_days: head.interval_days, reps: head.reps, due: head.due.clone(), ..card }
}

fn undivided_heads(cards: &HashMap<VRef, Card>) -> Vec<&Card> {
    let mut heads: Vec<&Card> = cards.values().filter(|c| undivided(c)).collect();
    heads.sort_by_key(|c| c.verse.reading_key());
    heads
}

pub fn spread(cards: &HashMap<VRef, Card>) -> HashMap<VRef, Card> {
    let mut out = cards.clone();
    for head in undivided_heads(cards).into_iter().filter(|c| learned(c)) {
        for v in head.verses().into_iter().skip(1) {
            out.entry(v.clone()).or_insert_with(|| inherited(head, v));
        }
    }
    out
}

pub fn grade(
    home: impl AsRef<Path>,
    loaded: &HashMap<VRef, Card>,
    vref: &VRef,
    tok_version: &str,
    grade: Grade,
    now: &str,
) -> Result<Card, Error> {
    let deck = spread(loaded);
    for head in undivided_heads(loaded).into_iter().filter(|c| c.verses().contains(vref)) {
        for v in head.verses().into_iter().skip(1) {
            if let (false, Some(card)) = (loaded.contains_key(&v), deck.get(&v)) {
                write_card(&home, card)?;
            }
        }
        write_card(&home, &Card { per_verse: true, ..head.clone() })?;
    }
    let mut card = deck.get(vref).cloned().unwrap_or_else(|| Card::new(vref.clone(), tok_version, now));
    card.per_verse = card.through.is_some();
    review(&mut card, grade, now);
    write_card(&home, &card)?;
    Ok(card)
}

pub fn add(
    home: impl AsRef<Path>,
    loaded: &HashMap<VRef, Card>,
    start: &VRef,
    through: &VRef,
    tok_version: &str,
    now: &str,
) -> Result<(), Error> {
    match loaded.get(start) {
        Some(card) if card.through.is_some() || !Card::spans(start, through) => Ok(()),
        Some(card) => write_card(&home, &Card { through: Some(through.clone()), per_verse: true, ..card.clone() }),
        None => write_card(&home, &Card::new_passage(start.clone(), through, tok_version, now)),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Removal {
    pub delete: Vec<VRef>,
    pub rewrite: Option<Card>,
}

pub fn removal(cards: &HashMap<VRef, Card>, vref: &VRef) -> Removal {
    let Some(card) = cards.get(vref).filter(|c| c.through.is_some()) else {
        return Removal { delete: vec![vref.clone()], rewrite: None };
    };
    let kept: HashSet<VRef> =
        cards.values().filter(|c| c.through.is_some() && c.verse != *vref).flat_map(Card::verses).collect();
    let delete = card.verses().into_iter().filter(|v| cards.contains_key(v) && !kept.contains(v)).collect();
    let rewrite = kept.contains(vref).then(|| Card { through: None, per_verse: false, ..card.clone() });
    Removal { delete, rewrite }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub head: VRef,
    pub label: String,
    pub verses: Vec<VRef>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub head: VRef,
    pub label: String,
    pub verses: Vec<VRef>,
    pub learned: u32,
    pub due: Vec<VRef>,
    pub fresh: Vec<VRef>,
    pub worked_today: bool,
    earliest_due: Option<i64>,
}

impl Run {
    pub fn actionable(&self) -> bool {
        !self.due.is_empty() || (!self.fresh.is_empty() && !self.worked_today)
    }
}

pub struct Deck {
    cards: HashMap<VRef, Card>,
    slots: Vec<Slot>,
    covered: HashSet<VRef>,
}

impl Deck {
    pub fn new(cards: &HashMap<VRef, Card>) -> Deck {
        let cards = spread(cards);
        let covered: HashSet<VRef> = cards.values().filter(|c| c.through.is_some()).flat_map(Card::verses).collect();
        let mut slots: Vec<Slot> = cards
            .values()
            .filter(|c| c.through.is_some() || !covered.contains(&c.verse))
            .map(|c| Slot { head: c.verse.clone(), label: c.label(), verses: c.verses() })
            .collect();
        slots.sort_by_key(|s| s.head.reading_key());
        Deck { cards, slots, covered }
    }

    pub fn slots(&self) -> &[Slot] {
        &self.slots
    }

    pub fn run(&self, head: &VRef, now: &str) -> Option<Run> {
        if let Some(slot) = self.slots.iter().find(|s| s.head == *head) {
            return Some(self.run_of(slot, now));
        }
        let card = self.cards.get(head)?;
        Some(self.run_of(&Slot { head: head.clone(), label: card.verse.ref_key(), verses: vec![head.clone()] }, now))
    }

    fn run_of(&self, slot: &Slot, now: &str) -> Run {
        let today = date_to_days(now);
        let mut run = Run {
            head: slot.head.clone(),
            label: slot.label.clone(),
            verses: slot.verses.clone(),
            learned: 0,
            due: Vec::new(),
            fresh: Vec::new(),
            worked_today: false,
            earliest_due: None,
        };
        for v in &slot.verses {
            let card = self.cards.get(v);
            run.worked_today |=
                card.is_some_and(|c| c.reviews.iter().any(|r| today.is_some() && date_to_days(&r.at) == today));
            let mut waiting_since = |card: &Card| {
                let day = date_to_days(&card.due).unwrap_or(i64::MIN);
                run.earliest_due = Some(run.earliest_due.map_or(day, |d| d.min(day)));
            };
            let Some(card) = card.filter(|c| learned(c)) else {
                if let (true, Some(card)) = (run.fresh.is_empty(), card) {
                    waiting_since(card);
                }
                run.fresh.push(v.clone());
                continue;
            };
            run.learned += 1;
            if is_due(card, now) {
                waiting_since(card);
                run.due.push(v.clone());
            }
        }
        run
    }

    fn runs(&self, now: &str) -> Vec<Run> {
        self.slots.iter().map(|s| self.run_of(s, now)).collect()
    }

    pub fn queue(&self, now: &str) -> Vec<VRef> {
        self.runs(now).into_iter().filter(Run::actionable).map(|r| r.head).collect()
    }

    pub fn today(&self, now: &str, cap: u32) -> TodayQueue {
        let today = date_to_days(now).unwrap_or(i64::MAX);
        let runs = self.runs(now);
        let reviewed_today = runs.iter().filter(|r| r.worked_today).count();
        let mut due: Vec<&Run> = runs.iter().filter(|r| r.actionable()).collect();
        due.sort_by_key(|r| (r.earliest_due.unwrap_or(today).min(today), r.head.reading_key()));
        let mut room = if cap == 0 { usize::MAX } else { (cap as usize).saturating_sub(reviewed_today) };
        let refs = due
            .iter()
            .filter(|r| {
                let take = r.worked_today || room > 0;
                if take && !r.worked_today {
                    room -= 1;
                }
                take
            })
            .map(|r| r.head.clone())
            .collect();
        TodayQueue { refs, due_total: due.len(), reviewed_today, cap }
    }

    pub fn list(&self, now: &str) -> Vec<CardSummary> {
        self.runs(now)
            .into_iter()
            .map(|run| {
                let cards: Vec<&Card> = run.verses.iter().filter_map(|v| self.cards.get(v)).collect();
                let lowest = cards
                    .iter()
                    .filter(|c| learned(c))
                    .map(|c| mastery(c))
                    .min_by_key(|m| m.rank())
                    .unwrap_or(Mastery::New);
                CardSummary {
                    ref_key: run.head.ref_key(),
                    due: run.actionable(),
                    label: run.label,
                    verses: run.verses.len() as u32,
                    learned: run.learned,
                    mastery: lowest,
                    reps: cards.iter().map(|c| c.reps).sum(),
                    lapses: cards.iter().map(|c| c.lapses).sum(),
                    interval: cards.iter().filter(|c| learned(c)).map(|c| c.interval_days).min().unwrap_or(0),
                }
            })
            .collect()
    }

    pub fn log(&self, now: &str) -> Vec<LogRow> {
        let Some(today) = date_to_days(now) else { return Vec::new() };
        let from = today - LOG_DAYS + 1;
        let mut rows: Vec<(Option<i64>, LogRow)> = self
            .slots
            .iter()
            .map(|slot| {
                let mut days = vec![LOG_NONE; LOG_DAYS as usize];
                let mut last = None;
                for r in slot.verses.iter().filter_map(|v| self.cards.get(v)).flat_map(|c| &c.reviews) {
                    let Some(d) = date_to_days(&r.at) else { continue };
                    last = last.max(Some(d));
                    if let Some(cell) = usize::try_from(d - from).ok().and_then(|i| days.get_mut(i)) {
                        if !r.grade.passed() {
                            *cell = LOG_FORGOT;
                        } else if *cell == LOG_NONE {
                            *cell = LOG_PASSED;
                        }
                    }
                }
                let row = LogRow {
                    ref_key: slot.head.ref_key(),
                    label: slot.label.clone(),
                    days,
                    last: last.map(days_to_date),
                };
                (last, row)
            })
            .collect();
        rows.sort_by_key(|(last, _)| std::cmp::Reverse(*last));
        rows.into_iter().map(|(_, row)| row).collect()
    }

    pub fn verses(&self) -> Vec<(VRef, Option<&Card>)> {
        let mut all: Vec<&VRef> = self.slots.iter().flat_map(|s| &s.verses).collect();
        all.sort_by_key(|v| v.reading_key());
        all.dedup();
        all.into_iter().map(|v| (v.clone(), self.cards.get(v))).collect()
    }

    pub fn coverage(&self, now: &str) -> Vec<VerseCoverage> {
        self.verses()
            .into_iter()
            .map(|(verse, card)| VerseCoverage {
                ref_key: verse.ref_key(),
                mastery: card.map_or(Mastery::New, mastery),
                reps: card.map_or(0, |c| c.reps),
                lapses: card.map_or(0, |c| c.lapses),
                last_at: card.and_then(|c| c.reviews.last()).map(|r| r.at.clone()),
                due: card.is_some_and(|c| is_due(c, now)),
            })
            .collect()
    }

    pub fn added_by(&self, card: &Card) -> u32 {
        match &card.through {
            Some(_) => card.verses().len() as u32,
            None if self.covered.contains(&card.verse) => 0,
            None => 1,
        }
    }
}

#[cfg(test)]
mod tests;
