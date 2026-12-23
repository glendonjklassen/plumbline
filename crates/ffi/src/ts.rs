use std::collections::BTreeMap;
use ts_rs::{Config, TypeVisitor, TS};

struct Declarations<'a> {
    cfg: &'a Config,
    out: BTreeMap<String, String>,
}

impl TypeVisitor for Declarations<'_> {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        if T::output_path().is_none() {
            return;
        }
        let name = T::ident(self.cfg);
        let decl = T::decl(self.cfg);
        if let Some(known) = self.out.get(&name) {
            assert!(*known == decl, "two wire types are both named {name}");
            return;
        }
        self.out.insert(name, decl);
        T::visit_dependencies(self);
    }
}

pub fn declarations() -> String {
    let cfg = Config::new().with_large_int("number");
    let mut seen = Declarations { cfg: &cfg, out: BTreeMap::new() };
    seen.visit::<crate::activity::WireActivity>();
    seen.visit::<crate::backup::WireBackupMerge>();
    seen.visit::<crate::devotionals::WireDevotionals>();
    seen.visit::<crate::devotionals::WireBooklet>();
    seen.visit::<crate::devotionals::WireSection>();
    seen.visit::<crate::devotionals::WireDevotionalRunning>();
    seen.visit::<crate::devotionals::WireDevotionalToday>();
    seen.visit::<crate::devotionals::WireRef>();
    seen.visit::<crate::hymn_favourites::WireFavourites>();
    seen.visit::<crate::memory_today::WireMemoryRun>();
    seen.visit::<crate::memory_today::WireMemoryNext>();
    seen.visit::<crate::memory_today::WireMemoryToday>();
    seen.visit::<crate::memory_today::WireMemoryPace>();
    seen.visit::<crate::own::WireOwnBible>();
    seen.visit::<crate::own::WireOwnError>();
    seen.visit::<crate::plans::WirePlans>();
    seen.visit::<crate::plans::WirePart>();
    seen.visit::<crate::plans::WireRunning>();
    seen.visit::<crate::plans::WireToday>();
    seen.visit::<crate::plans::WireDayChapter>();
    seen.visit::<crate::plans::WireBuiltin>();
    seen.visit::<crate::prayers::WirePrayer>();
    seen.visit::<crate::prayers::WireKind>();
    seen.visit::<crate::prayers::WirePassage>();
    seen.visit::<crate::prayers::WirePrayers>();
    seen.visit::<crate::prayers::WirePrayerPace>();
    seen.visit::<crate::prayers::WirePrayersToday>();
    seen.visit::<crate::share::WireShareLang>();
    seen.visit::<crate::share::WireShareOption>();
    seen.visit::<crate::share::WireShareCaptions>();
    seen.visit::<crate::share::WireShareOptions>();
    seen.visit::<crate::wire::Toc>();
    seen.visit::<crate::wire::TocBook>();
    seen.visit::<crate::wire::WireToken>();
    seen.visit::<crate::wire::WireVerse>();
    seen.visit::<crate::wire::WireDisplayList>();
    seen.visit::<crate::wire::WireItem>();
    seen.visit::<crate::wire::WireHit>();
    seen.visit::<crate::wire::WireStrongs>();
    seen.visit::<crate::wire::Occurrences>();
    seen.visit::<crate::wire::WireWordCode>();
    seen.visit::<crate::wire::WireWordCodes>();
    seen.visit::<crate::wire::WireSearch>();
    seen.visit::<crate::wire::WireMatchCounts>();
    seen.visit::<crate::wire::WireSearchPanel>();
    seen.visit::<crate::wire::WireSearchHit>();
    seen.visit::<crate::wire::WireThreads>();
    seen.visit::<crate::wire::WireThread>();
    seen.visit::<crate::wire::WireOutlineBlock>();
    seen.visit::<crate::wire::WireThreadEntry>();
    seen.visit::<crate::wire::WireTags>();
    seen.visit::<crate::wire::WireTag>();
    seen.visit::<crate::wire::WireTagMember>();
    seen.visit::<crate::wire::WireXrefs>();
    seen.visit::<crate::wire::WireXrefPartner>();
    seen.visit::<crate::wire::WireSuggestedWeaves>();
    seen.visit::<crate::wire::WireSuggestedWeave>();
    seen.visit::<crate::wire::WireSuggestedLink>();
    seen.visit::<crate::wire::WireVerseNotes>();
    seen.visit::<crate::wire::WireWeaves>();
    seen.visit::<crate::wire::WireWeave>();
    seen.visit::<crate::wire::WireWeaveLink>();
    seen.visit::<crate::wire::WireLinkPairs>();
    seen.visit::<crate::wire::WireLinkPair>();
    seen.visit::<crate::wire::WireCanonSegments>();
    seen.visit::<crate::wire::WireCanonSegment>();
    seen.visit::<crate::wire::WireChordMap>();
    seen.visit::<crate::wire::WireChordPair>();
    seen.visit::<crate::wire::WireConstellation>();
    seen.visit::<crate::wire::WireConstellationLane>();
    seen.visit::<crate::wire::WireConstellationNode>();
    seen.visit::<crate::wire::WireConstellationEdge>();
    seen.visit::<crate::wire::WirePanel>();
    seen.visit::<crate::wire::WireBlock>();
    seen.visit::<crate::wire::WireRun>();
    seen.visit::<crate::wire::WirePanelLink>();
    seen.visit::<crate::wire::WireConfigState>();
    seen.visit::<crate::wire::WirePaneRef>();
    seen.visit::<crate::wire::WireChurch>();
    seen.visit::<crate::wire::WireShare>();
    seen.visit::<crate::wire::WireUserNote>();
    seen.visit::<crate::wire::WireUserNotes>();
    seen.visit::<crate::wire::WireMemoryCard>();
    seen.visit::<crate::wire::WireMemoryDue>();
    seen.visit::<crate::wire::WireReadingBooks>();
    seen.visit::<crate::wire::WireReadingChapters>();
    seen.visit::<crate::wire::WireReadingRecorded>();
    seen.visit::<crate::wire::WireMemoryCoverage>();
    seen.visit::<crate::wire::WireMemoryRow>();
    seen.visit::<crate::wire::WireMemoryActivity>();
    seen.visit::<crate::wire::WireMemoryDrill>();
    seen.visit::<crate::wire::WireMemoryLeadIn>();
    seen.visit::<crate::wire::AkjvTokenWire>();
    seen.visit::<crate::wire::WireHymnal>();
    seen.visit::<crate::wire::WireHymnalEntry>();
    seen.visit::<crate::wire::WireHymn>();
    seen.visit::<crate::wire::WireHymnText>();
    seen.visit::<crate::wire::WireHymnStanza>();
    seen.visit::<crate::wire::WireHymnLine>();
    seen.visit::<crate::wire::WireHymnPart>();
    seen.visit::<crate::wire::WireCatalog>();
    seen.visit::<crate::wire::WireLanguage>();
    seen.visit::<crate::wire::WirePassageQuery>();
    seen.visit::<plumbline_core::memory::RecallScore>();
    seen.visit::<plumbline_core::theme::Palette>();
    seen.visit::<plumbline_core::reading::Spec>();
    let mut text = String::new();
    for decl in seen.out.values() {
        text.push_str("export ");
        text.push_str(decl);
        text.push_str("\n\n");
    }
    text.truncate(text.trim_end().len());
    text.push('\n');
    text
}
