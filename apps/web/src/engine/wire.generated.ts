export type Activity = { id: string, standing: Standing, words: Trend, chapters: Trend, kept: Trend, prayed: Trend, };

export type AkjvTokenWire = { akjv: string, kjv: string, };

export type BookHeat = { book: string, name: string, chapters: number, words: number, read: number, reads: number, ahead: number, pct: number, standing: ReadingStanding, glow: number, days?: number, lastRead?: string, };

export type ChapterHeat = { chapter: number, words: number, reads: number, pct: number, standing: ReadingStanding, glow: number, days?: number, lastRead?: string, };

export type DayActivity = { day: string, reviews: number, };

export type Forecast = { start: string, days: number, wordsRead: number, wordsLeft: number, chaptersRead: number, chaptersLeft: number, finish: string, };

export type Grade = "again" | "hard" | "good" | "easy";

export type JsonValue = number | string | boolean | Array<JsonValue> | { [key in string]: JsonValue } | null;

export type Kind = "schedule" | "conceptStudy";

export type LogRow = { ref: string, label: string, days: Array<number>, last?: string, };

export type Mastery = "new" | "learning" | "young" | "mature";

export type MemoryWindow = { id: string, days: number, reviews: number, added: number, prevDays: number, prevReviews: number, prevAdded: number, kept: number, keptOf: number, prevKept: number, };

export type Next = { "kind": "read", words: number, today: boolean, } | { "kind": "kept", days: number, } | { "kind": "pray", days: number, } | { "kind": "keptToday" } | { "kind": "prayToday" } | { "kind": "verses", n: number, } | { "kind": "add" } | { "kind": "besides", have: string, };

export type Occurrences = { code: string, total: number, capped: boolean, verses: Array<string>, };

export type Pace = { windows: Array<PaceWindow>, recent: Array<number>, };

export type PaceWindow = { id: string, days: number, words: number, chapters: number, wordsPerDay: number, chaptersPerDay: number, prevDays: number, prevWords: number, prevChapters: number, };

export type Palette = { dark: boolean, glow: boolean, paper: string, ink: string, faded: string, added: string, divine: string, titleInk: string, gold: string, section: string, tierGod: string, tierHuman: string, tierMachine: string, tierResearch: string, mono: string, morph: string, lemma: string, rule: string, popupPaper: string, paneNavBg: string, stripBg: string, pin: string, readUnread: string, readPartial: string, readDone: string, planRose: string, planAmber: string, planMoss: string, planTeal: string, planSky: string, planViolet: string, };

export type PrayerWindow = { id: string, days: number, prayedDays: number, prevDays: number, prevPrayedDays: number, };

export type ReadingStanding = "unread" | "partial" | "read";

export type RecallScore = { accuracy: number, words: Array<WordHit>, };

export type Review = { at: string, grade: Grade, intervalDays: number, } & ({ [key in string]: number | string | boolean | Array<JsonValue> | { [key in string]: JsonValue } | null });

export type SectionCoverage = { label: string, cards: number, mature: number, reviews: number, };

export type SectionReads = { id: string, name: string, depth: number, chapters: number, reads: number, ahead: number, books: Array<string>, };

export type SharePreset = { name: string, thread?: string, devotional?: string, at?: string, lang?: string, church?: boolean, };

export type Spec = { wordsPerMinute: number, defaultWordsPerMinute: number, slowestWordsPerMinute: number, fastestWordsPerMinute: number, completeAt: number, freshDays: number, staleDays: number, graceSeconds: number, tickSeconds: number, idleSeconds: number, smallestRowPercent: number, rowPercentStep: number, defaultRowPercent: number, };

export type Spotlight = { week: string, id: string, done: boolean, count?: number, last?: string, };

export type Standing = { id: string, days: number, grew: string, ahead: number, next: Next | null, read: number, mem: number, pray: number, perYear: number, memHigh: boolean, memTier: number, prayTier: number, prayHeldDays: number, };

export type Toc = { books: Array<TocBook>, };

export type TocBook = { id: string, name: string, chapters: number, };

export type Trend = { id: string, everyDay: boolean, days: number, };

export type VerseCoverage = { ref: string, mastery: Mastery, reps: number, lapses: number, lastAt?: string, due: boolean, };

export type WireActivity = { windows: Array<Activity>, };

export type WireBackupMerge = { write: { [key in string]: string }, delete: Array<string>, };

export type WireBlock = { "kind": "section", title: string, markGlyph: string | null, markColor: string | null, } | { "kind": "para", runs: Array<WireRun>, indent: boolean, topGap: boolean, drag?: string, } | { "kind": "rule" };

export type WireBooklet = { id: string, name: string, days: number, newBeliever: boolean, translated: boolean, sections: Array<WireSection>, };

export type WireBuiltin = { id: string, nameKey: string, class: string, kind: Kind, icon: string, retired?: boolean, };

export type WireCanonSegment = { label: string, first: number, last: number, };

export type WireCanonSegments = { segments: Array<WireCanonSegment>, otNtDivide: number, };

export type WireCatalog = { lang: string, strings: { [key in string]: string }, languages: Array<WireLanguage>, originals: Array<WireOriginal>, };

export type WireChordMap = { pairs: Array<WireChordPair>, max: number, otNtDivide: number, bookCount: number, };

export type WireChordPair = { a: number, b: number, count: number, };

export type WireChurch = { name: string, service?: number, url: string, };

export type WireConfigState = { studyMode: string, bodySize: number, openPanes: Array<WirePaneRef>, activePane: number, slots?: { [key in string]: WirePaneRef }, bibleReads: number, bibleReadsCredited: boolean, versePerLine: boolean, pageTurn: boolean, continuousScroll: boolean, rows?: Array<string>, greekSize?: number, romanSize?: number, hideTopBar?: boolean | null, canonStrip?: boolean | null, verseNumbersSunday: boolean, serviceDetectionOff?: boolean, glowThemes?: { [key in string]: boolean }, glowTagged?: boolean, glowNotesOff?: boolean, glowMemorizedOff?: boolean, glowStrength?: string, glowColors?: { [key in string]: string }, weaveDotsOff?: boolean, sundayService?: number, verseNumbers: boolean, addedItalics: boolean, theme: string, textFont?: string, chromeFont?: string, copyStyle: string, sideMargin: number, lineSpacing: number, history: Array<WirePaneRef>, church?: WireChurch, akjvOverlay?: boolean, memorizePerDay?: number, prayersPerDay?: number, readingWordsPerMinute?: number, language?: string, conceptStudy?: string, gospelThread?: string, shareOrigin?: string, sharePresets?: Array<SharePreset>, spotlight?: Spotlight, firstRun: boolean, };

export type WireConstellation = { lanes: Array<WireConstellationLane>, nPins: number, freeTotal: number, page: number, maxPage: number, caption: string, laneCapacity: number, };

export type WireConstellationEdge = { aX: number, aLaneFrac: number, bX: number, bLaneFrac: number, };

export type WireConstellationLane = { weaveIndex: number, name: string, pinned: boolean, nodes: Array<WireConstellationNode>, edges: Array<WireConstellationEdge>, };

export type WireConstellationNode = { x: number, laneFrac: number, size: number, refKey: string, book: string, chapter: number, verse: number, display: string, };

export type WireDayChapter = { book: string, chapter: number, display: string, read: boolean, };

export type WireDevotionalRunning = { id: string, name: string, started: string, paused: boolean, daysTotal: number, daysDone: number, today?: WireDevotionalToday, };

export type WireDevotionalToday = { day: number, available: boolean, title: string, scripture: Array<WireRef>, reflection: Array<string>, activity: string, section?: WireSection, closing?: Array<string>, };

export type WireDevotionals = { running: Array<WireDevotionalRunning>, catalogue: Array<WireBooklet>, };

export type WireDisplayList = { width: number, height: number, rtl: boolean, markScale?: number, greekScale?: number, romanScale?: number, items: Array<WireItem>, };

export type WireFavourites = { ids: Array<string>, };

export type WireHit = { verse: string, display: string, tokenIndex: number, strongs: Array<string>, row?: string, links?: Array<number>, };

export type WireHymn = { id: string, number: number, tune: string, meter: string, key: string, transpose: number, transposedKey: string, texts: Array<WireHymnText>, };

export type WireHymnLine = { parts: Array<WireHymnPart>, };

export type WireHymnPart = { chord: string | null, text: string, };

export type WireHymnStanza = { lines: Array<WireHymnLine>, };

export type WireHymnText = { lang: string, title: string, author: string, translator: string | null, year: number | null, stanzas: Array<WireHymnStanza>, chorus: WireHymnStanza | null, };

export type WireHymnal = { hymns: Array<WireHymnalEntry>, };

export type WireHymnalEntry = { id: string, number: number, texts: Array<WireHymnalText>, tune: string, meter: string, };

export type WireHymnalText = { lang: string, title: string, firstLine: string, };

export type WireItem = { x: number, y: number, w: number, h: number, text: string, kind: string, verse: string | null, verseDisplay: string | null, tokenIndex: number | null, verseNumber: number | null, flags: number, strongs: Array<string>, row?: string, links?: Array<number>, part?: string, };

export type WireKind = { id: string, answerable: boolean, example: string, exampleLabel: string, };

export type WireLanguage = { code: string, endonym: string, name: string, bible: string, rtl: boolean, script: string, corpusRole: string, preview?: boolean, menusOnly?: boolean, };

export type WireLinkPair = { a: string, aBook: string, aChapter: number, aVerse: number, b: string, bBook: string, bChapter: number, bVerse: number, resolved: boolean, };

export type WireLinkPairs = { pairs: Array<WireLinkPair>, };

export type WireMatchCounts = { exact: number, forms: number, similar: number, };

export type WireMemoryActivity = { days: Array<DayActivity>, };

export type WireMemoryCard = { ref: string, label: string, through?: string, ease: number, intervalDays: number, reps: number, lapses: number, due: string, mastery: Mastery, reviews: Array<Review>, };

export type WireMemoryCoverage = { verses: Array<VerseCoverage>, cards: Array<WireMemoryRow>, sections: Array<SectionCoverage>, log: Array<LogRow>, };

export type WireMemoryDrill = { ref: string, label: string, verses: number, passage?: string, leadIn?: WireMemoryLeadIn, text: string, firstLetters: string, blanked: string, level: number, maxLevel: number, };

export type WireMemoryDue = { refs: Array<string>, };

export type WireMemoryLeadIn = { ref: string, text: string, };

export type WireMemoryNext = { again: number, hard: number, good: number, easy: number, };

export type WireMemoryPace = { windows: Array<MemoryWindow>, recent: Array<number>, known: number, };

export type WireMemoryRow = { opening: string, ref: string, label: string, verses: number, learned: number, mastery: Mastery, reps: number, lapses: number, due: boolean, interval: number, };

export type WireMemoryRun = { ref: string, label: string, total: number, learned: number, due: Array<string>, fresh: Array<string>, all: Array<string>, };

export type WireMemoryToday = { refs: Array<string>, dueTotal: number, reviewedToday: number, cap: number, };

export type WireOriginal = { code: string, label: string, books: Array<string>, rtl: boolean, };

export type WireOutlineBlock = { kind: string, text: string, entry: number | null, };

export type WireOwnBible = { name: string, short: string, lang: string, versification: string, books: Array<string>, oldTestament: boolean, verses: number, outside: number, renumbered: number, joined: number, strongs: boolean, license: string, copyright: string, };

export type WireOwnError = { kind: string, detail: string, message: string, };

export type WirePaneRef = { book: string, chapter: number, verse?: number, lang?: string, slot?: string, day?: string, };

export type WirePanel = { blocks: Array<WireBlock>, };

export type WirePanelLink = { "verb": "go", book: string, chapter: number, verse: number | null, } | { "verb": "external", url: string, } | { "verb": "occurrences", code: string, } | { "verb": "codeStudy", code: string, word: string, } | { "verb": "wordUsage", word: string, scope: string, page: number, books: boolean, allCodes: boolean, } | { "verb": "codeUsage", code: string, word: string, scope: string, page: number, family: boolean, books: boolean, allCodes: boolean, } | { "verb": "threadEditMode", index: number, edit: boolean, } | { "verb": "thread", index: number, } | { "verb": "tag", index: number, } | { "verb": "weave", index: number, } | { "verb": "addTag", refKey: string, } | { "verb": "addThread", refKey: string, } | { "verb": "untag", tag: number, refKey: string, } | { "verb": "makeWeave", tag: number, } | { "verb": "approve", index: number, } | { "verb": "reject", index: number, } | { "verb": "deleteThread", index: number, } | { "verb": "deleteTag", index: number, } | { "verb": "deleteWeave", index: number, } | { "verb": "renameTag", index: number, } | { "verb": "editThreadNotes", index: number, } | { "verb": "editThreadOpening", index: number, } | { "verb": "editThreadClosing", index: number, } | { "verb": "editWeaveNotes", index: number, } | { "verb": "editEntryNote", thread: number, entry: number, } | { "verb": "moveEntry", thread: number, entry: number, delta: number, } | { "verb": "removeEntry", thread: number, entry: number, } | { "verb": "addNote", refKey: string, } | { "verb": "editNote", id: string, } | { "verb": "guide" } | { "verb": "about" };

export type WirePart = { id: string, name: string, books: Array<string>, };

export type WirePassage = { label: string, verses: Array<string>, };

export type WirePassageQuery = { verse: string | null, display: string, end: number | null, };

export type WirePlans = { running: Array<WireRunning>, builtins: Array<WireBuiltin>, parts: Array<WirePart>, icons: Array<string>, colors: Array<string>, };

export type WirePrayer = { id: string, title: string, kind: string, created: string, prayedDays: number, prayedToday: boolean, lastPrayed?: string, answered?: string, answer?: string, ongoing: boolean, pinned: boolean, yearsAgo?: number, };

export type WirePrayerPace = { windows: Array<PrayerWindow>, recent: Array<number>, };

export type WirePrayers = { praying: Array<WirePrayer>, answered: Array<WirePrayer>, kinds: Array<WireKind>, confession: Array<WirePassage>, };

export type WirePrayersToday = { ids: Array<string>, total: number, cap: number, };

export type WireReadingBooks = { books: Array<BookHeat>, since: string, spec: Spec, forecast?: Forecast, sections: Array<SectionReads>, pace?: Pace, };

export type WireReadingChapters = { book: string, chapters: Array<ChapterHeat>, since: string, spec: Spec, };

export type WireReadingRecorded = { book: string, chapter: number, pct: number, completed: boolean, lastRead?: string, };

export type WireRef = { book: string, chapter: number, verse: number, end?: number, };

export type WireRun = { text: string, size: number, color: string, bold: boolean, italic: boolean, uri?: string, end?: boolean, };

export type WireRunning = { id: string, kind: Kind, class?: string, started: string, name?: string, named: boolean, timesFinished: number, paused: boolean, icon: string, color?: string, tag?: string, held?: boolean, doneToday?: boolean, today?: WireToday, scheduleProgress?: [number, number], sweepProgress?: [number, number], swept?: { [key in string]: Array<number> }, };

export type WireSearch = { "kind": "goto", book: string, chapter: number, verse: number | null, display: string, } | { "kind": "hits", how: string, total: number, capped: boolean, hits: Array<WireSearchHit>, counts: WireMatchCounts, };

export type WireSearchHit = { verse: string, display: string, note: boolean, why: string, };

export type WireSearchPanel = { blocks: Array<WireBlock>, counts?: WireMatchCounts, };

export type WireSection = { from: number, to: number, title: string, };

export type WireShare = { url: string, base: string, church: WireChurch, hasChurch: boolean, title: string, siteUrl: string | null, };

export type WireShareCaptions = { scanApp: string, scanTarget: string, };

export type WireShareLang = { code: string, endonym: string, exonym: string, rtl: boolean, };

export type WireShareOption = { id: string, label: string, targetLabel: string, available: boolean, gospel: boolean, };

export type WireShareOptions = { lang: string, uiLang: string, languages: Array<WireShareLang>, threads: Array<WireShareOption>, devotionals: Array<WireShareOption>, gospelDefault: string, captions: WireShareCaptions, };

export type WireStrongs = { code: string, lemma: string | null, xlit: string | null, pron: string | null, deriv: string | null, def: string | null, kjv: string | null, };

export type WireSuggestedLink = { a: string, aDisplay: string, b: string, bDisplay: string, label: string, };

export type WireSuggestedWeave = { index: number, name: string, kind: string, notes: string, links: Array<WireSuggestedLink>, };

export type WireSuggestedWeaves = { suggested: Array<WireSuggestedWeave>, };

export type WireTag = { name: string, created: string, category: string | null, members: Array<WireTagMember>, };

export type WireTagMember = { kind: string, verse: string | null, display: string | null, strongs: string | null, note: string | null, added: string, };

export type WireTags = { tags: Array<WireTag>, };

export type WireThread = { name: string, notes: string, opening: string, closing: string, created: string, entries: Array<WireThreadEntry>, lang: string | null, gospelDefault: boolean, outline: Array<WireOutlineBlock>, };

export type WireThreadEntry = { verse: string, display: string, span: [number, number], text: Array<string>, note: string | null, added: string, end: number | null, };

export type WireThreads = { threads: Array<WireThread>, };

export type WireToday = { day: number, chapters: Array<WireDayChapter>, };

export type WireToken = { pre: string, word: string, post: string, render: string, flags: number, strongs: Array<string>, };

export type WireUserNote = { id: string, verse: string, display: string, text: string, created: string, updated: string, };

export type WireUserNotes = { notes: Array<WireUserNote>, };

export type WireVerse = { reference: string, display: string, body: string, title: string, tokens: Array<WireToken>, };

export type WireVerseNotes = { verse: string, notes: Array<string>, };

export type WireWeave = { index: number, name: string, kind: string, kindLabel: string, notes: string, notesSource: string, created: string, approved: boolean, suggested: boolean, links: Array<WireWeaveLink>, };

export type WireWeaveLink = { a: string, aDisplay: string, b: string, bDisplay: string, label: string, approved: boolean, spanA: [number, number] | null, spanB: [number, number] | null, resolved: boolean, };

export type WireWeaves = { weaves: Array<WireWeave>, };

export type WireWordCode = { code: string, count: number, };

export type WireWordCodes = { word: string, codes: Array<WireWordCode>, };

export type WireXrefPartner = { verse: string, display: string, weave: string, };

export type WireXrefs = { verse: string, partners: Array<WireXrefPartner>, };

export type WordHit = { word: string, ok: boolean, };
