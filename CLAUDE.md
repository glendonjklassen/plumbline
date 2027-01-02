# Plumbline: working rules

Plumbline is a free, offline Bible reader and study tool: a Rust core compiled
to wasm, under one shell, the PWA in `apps/web`. This file is the only place
guidance lives.

## Rules for writing code

- **Source carries no comments.** There are no line, block or doc comments in
  any language, in any tracked file. Names, types and tests carry the meaning; anything a
  reader of the code must know that the code cannot say goes here. CI enforces
  it (`apps/web/scripts/no-comments.mjs`; `--fix` strips). Allowed: tool
  directives (`svelte-ignore`, `i18n-ignore`, `@ts-`, `eslint-`,
  `/// <reference>`, shebangs, `#cloud-config`), and the inline script in
  `apps/web/index.html`, whose bytes are pinned by hash in the hosts'
  Content-Security-Policy.
- **Add no new Markdown files.** The same check holds the list of the ones that
  exist. Do not write planning, decision or analysis documents.
- **Every sentence in Markdown has a verb.** A label followed by a clipped
  phrase is rewritten as a whole sentence. `apps/web/scripts/prose.mjs` checks
  it and holds the list of exact sentences allowed through.
- **No source file runs past 3,000 lines.** The same check counts.
- **A rule belongs to the core.** Thresholds, levels, schedules, what counts
  as read or done, and every figure shown are worked out in `crates/core` and
  crossed over the ABI. The shell words the answer, draws it, and owns only
  what the core cannot know: the clock, the window, input, storage, network.
- **The core is pure.** It has no clock, no randomness and no network. The shell
  supplies every timestamp, the reader's day, the UTC offset and entropy, so
  everything is deterministic under test.
- **Use a table instead of a branch.** When a second variant of anything appears
  (a language, a theme, a plan), it is a row in a table that code reads, never
  an `if` on its name.
- **Every user-visible string is in the catalogue**, `crates/core/src/i18n/`,
  in every language. `en` is the source; a missing key falls back to English.
  `scripts/check-i18n.mjs` fails the build on a literal in markup, in a
  user-facing attribute, or in a label property. Only the `boot.*` keys are
  bundled into the shell, since the splash paints before the engine exists.
- **The reader's words are not the code's.** On screen a tag is a topic, a
  thread is a passage list, a weave is linked passages, a concept study is a
  topic study, glow is highlight and a tag's members are its entries. The
  code, the files, the wire and the format tags keep the old names, and this
  file uses them.
- **Shipped copy is plain, standard app copy.** Short imperative labels and
  flat sentences: "Choose a tag to rename". Use no metaphors, rhetorical questions or asides. Number first, name real things: reading, memorization, prayer,
  never "practice". Would the string look normal in a mainstream app's
  settings screen?
- **These contracts are frozen.** The on-disk formats (below), the `kjv1769-tok2`
  tokenization stamp, `refKey` (`"Gen 1:7"`) and the camelCase wire JSON
  evolve additively only. Format tags keep their old names (`overlay-weave-v2`,
  `overlay-memory-v1`, `pure-note-v1`): they sit inside backup files. Every
  record type carries unknown keys back out on save, so an older build never
  strips a newer build's field.
- **Stable ids, no host-local assumptions, exportable single-file JSON** for
  everything the reader authors.
- **A delete records a tombstone.** Every ABI endpoint that deletes writes
  `deleted/tombstones.json` (`core::tombstone`), or a restore brings the thing
  back.
- `../overlay` (Haskell) is the read-only reference implementation. Port from
  it; never modify it.

## Product rules

### What the product is

- There is one shell, the PWA. The C ABI stays so that a native shell can be built
  later. No app store, no account, no first-run screen, no personas: the
  reader is the first screen, and a shared link opens its destination at once.
- The reader this is for is one committed believer reading the text
  seriously. Judge a feature by whether it helps that person read, memorize
  and pray. Growth and adoption are not goals.
- There are no analysis tiers and no settings gate for study content.
- **A word is studied by its verses, never by a definition.** The card for a
  word names the original word (lemma, transliteration, pronunciation) and
  links to every verse with the same native-language word, the same original
  word, and its same-root family. No Strong's definition, derivation prose,
  list of renderings, gloss or commentary is shown anywhere, and the wire's
  `def`, `deriv` and `kjv` keys are always empty. One dictionary file,
  `strongs.json`, serves every language. Same-root families are a reviewed
  data file, never parsed from prose.
- **A weave shows its passages, not commentary.** Generated notes are never
  shown and the stock set ships none; a note the reader wrote
  (`notesSource: "hand"`) is.
- The plain-English overlay (AKJV) is not shipped. No language's row names one
  (`LangSpec.modernization`), so the pack holds no overlay file and the switch,
  the tip and the Guide's section are not shown. A stored `akjvOverlay` is
  kept and does nothing. The code stays: the overlay is a delta over the KJV's
  tokens, a reading aid only, and it never reaches a memory card, Present, or
  copied text.
- A language is a preview (`i18n::Lang::is_preview`) when it lacks the stock
  gospel thread in its own language, or when its Bible carries no Strong's
  numbers (`LangSpec.tagged`, held to the shipped text by a test). Its picker
  row ends "· Preview", and one line under the list says what that means.
- A language with no Bible of its own is menus only
  (`i18n::Lang::is_menus_only`, a row with no corpus): its picker row ends
  "· Menus only" instead. Choosing it asks the reader to add their own Bible,
  with the steps in that language, and offers the King James Bible as the
  other way on. It is never offered as a pane's Bible or as the language of a
  shared link, and it asks for no pack of its own.

### The Greek and the Hebrew

- The reader can show the original language with each verse: the Greek in the
  New Testament and the Hebrew in the Old
  (`config.rows`, Settings › Reading, off until the reader turns it on). The
  rows are the pane's Bible, the original and the original in Latin letters
  (`rows::RowSet`). The Bible is always shown and has no switch; the original and
  the Latin letters each have one, and one switch serves both languages. The
  stored tokens stay `greek` and `roman`. An absent or Bible-only `rows` is the plain
  page, and a stored `rows` without the Bible reads as with it.
- Each original text is a row of `original::ORIGINALS`, which names its books,
  its direction and the function that spells it in Latin letters. Every book of
  the canon has exactly one. The shell opens the text for the book on screen
  and no other, so a reader of the New Testament never downloads the Hebrew.
- The Hebrew is the Westminster Leningrad Codex with the lemma numbers of the
  Open Scriptures Hebrew Bible (CC BY 4.0, credited in the Guide and in the
  file's header). It is shown with its vowel points and without its
  cantillation marks. A word written one way and read another is shown as it is
  read. Nehemiah 7:68 is not in the codex and shows its Bible alone.
- The Hebrew runs from right to left (`RowsConfig::original_rtl`). Each line
  starts at the right edge, and each word's Latin letters sit under it, so the
  Latin letters' words also run from right to left. The Bible paragraph keeps
  its own direction.
- The Hebrew's Latin letters give the sound of Hebrew as it is spoken in Israel
  today (`hebrew::romanise`), with the same English spellings as the Greek: ee,
  oo, kh, ts. Alef and ayin are silent, and an apostrophe parts two vowels they
  stand between. The name of God is spelled as the King James spells it,
  yehovah, and is never replaced by another word.
- The Hebrew's hand alignment covers the books aligned so far, and a release
  ships the ones that are finished. Every other book is matched by Strong's
  number alone. A Hebrew prefix has no number, so there the Bible's "and",
  "the" and "in" are often unmatched. In an aligned verse the English of a
  word's prefixes and suffixes is in that word's group, and the object marker
  is in the group of the word it marks.
- The Hebrew is drawn in Frank Ruhl Libre, a bundled face that every reading
  face falls back to.
- The Greek is Scrivener's 1894 Textus Receptus, as printed: its own words,
  accents and word order. No critical text and no other edition is shipped.
  Nothing in either text is reordered to match the other.
- Each verse is a block (`layout::rows`): the Greek, each word's Latin
  letters directly under it, then the Bible as its own paragraph. A chapter
  the Greek does not hold is the plain page, and a verse it does not hold
  shows its Bible alone.
- The Latin letters give the sound of Greek as it is spoken today
  (`greek::romanise`), never the Erasmian sound a seminary teaches. They are
  spelled the way English spells those sounds, so a reader of English says
  them as written: ee for η, ι, υ and their pairs, oo for ου, th for both δ
  and θ, kh for χ, g for γ. A word
  card keeps the spelling its dictionary entry has, and the two may differ.
- Words are matched by Strong's number when the page is laid out
  (`rows::pair`), so any tagged Bible is matched, the reader's own included.
  A form's own number and its lemma's number are treated as one
  (`rows::FORMS`). A Bible without Strong's numbers shows the rows with no
  matching.
- A verse with a hand alignment is matched by it instead
  (`alignment::Alignment`). The alignment is machine generated, and the Guide and the
  readme say so. An alignment is a list of groups, each one or more
  Greek words with the Bible words that render them. A group lights whole from
  a tap on any word in it, so an article lights with its noun and a helper
  word with the word it helps. A Greek word the Bible leaves out is a group
  with no Bible word. The alignment belongs to one Greek text and one Bible by
  their tokenization stamps (`original::AlignmentSpec`), so the reader's own
  Bible and every other language are matched by number. A verse the file does
  not hold, or whose groups do not fit the text's words, is matched by number
  too. The numbers on a marked verse stay one to a Greek word.
- In a verse with a hand alignment a lit word shows its part (`rows::Part`).
  The Bible words a group names in `h` are lit strongly and its other words
  softly. The Greek article and the Hebrew object marker (`rows::MARKERS`) are
  lit softly beside the word they are grouped with. A word with nothing
  opposite it, in either text, has a dashed outline. A verse matched by number
  is lit one way throughout. The Guide says what the three mean.
- The Greek and its Latin letters each have a size (`config.greekSize`,
  `config.romanSize`), a percentage of the Bible's size from 50 to 100
  (`rows::row_percent`). Absent is 75. Each slider is shown only while
  its row is on.
- The match is shown only when asked for. A tap on a word marks it and its
  partners; a second tap on that word opens its card. A word with no partner
  is outlined alone, and its card also waits for the second tap. A tap on a verse number numbers
  that verse's Greek words, and each Bible word carries its partner's number.
  No colour or line is drawn until then. The first two matches after each
  open of the app say "Tap again for word study" in a toast
  (`reader/tapAgainHint.ts`). The count is not stored.
- The Guide gains a section on the Greek alphabet and one on the Hebrew while
  the rows are on, and Settings says so beside the switches. Those sections are
  English in every language (`i18n::ENGLISH_ONLY`).
- Reading time counts the words of the pane's Bible, with or without the
  rows.
- In the Old Testament the menu's row is Copy Hebrew, under the same rules as
  Copy Greek.
- While the Greek is shown, a verse's menu offers Copy and Copy Greek. Copy
  takes the Bible as it does on the plain page, and Copy Greek takes the
  Greek alone, in the same copy style with the same reference. The Latin
  letters are a reading help and are never copied. Copy Greek is not offered
  for a verse the Greek does not hold. Copy passage and Copy chapter take the
  Bible.
- Each original is its own corpus file in the pack, role `corpus:grc` or
  `corpus:hbo` (`original::ORIGINALS`), opened as an engine of its own beside
  the pane's.

### The reader's own Bible

- A reader can import one SWORD module, as the zip it is distributed in. It is
  a custom language: the setting is `own:<interface language>`
  (`i18n::choose`), the reader picks the interface language first, and the
  steps are then shown in that language. It is always a preview.
- The import is refused unless the module is an unlocked Bible in a known
  versification, holds the New Testament and holds no book beyond the 66
  (`sword::ImportError`). The Old Testament may be absent or partial.
- The KJV's verse addresses stay canonical. `sword::Maps` places each verse of
  the module on a KJV address, and a verse numbered differently, joined to a
  neighbour or absent says so on its card (`OwnBible::note`). Strong's numbers
  are kept when the module has them.
- The reader's own Bible reaches everything the shipped text does: memory
  cards, Present and copied text.
- A book the Bible lacks has no chapters in the table of contents, and the
  shell hides it. A plan that names such a book is not offered, and one under
  way is kept and held (`WireRunning.held`) until a Bible with those books is
  open.
- The text is stored on the device outside the reader's folders and is never
  in a backup. A backup holds only what the reader entered or did. A device
  whose setting names an own Bible it does not hold opens the interface
  language's Bible and says so under Settings › Language.
- The import runs in its own worker with its own engine, so the engine thread
  is never held by it.
- The numbering tables are data files in the pack, `data/sword-canons.json`
  and `data/versification-maps.json`, built by
  `data-prep/versification/build-versification.py`. They are never compiled
  into the engine, and nothing from the SWORD source goes in the CC BY-SA
  file.
- An own Bible in a script the bundled faces lack is drawn in the device's
  fonts.

### Time

- A stamp is a UTC instant; a day is the reader's own. Every day the core
  works out goes through `civil::date_to_days`, which moves an instant to the
  reader's clock by the offset the shell sets
  (`plumbline_set_utc_offset_minutes`). A bare `YYYY-MM-DD` is already a day
  and is never moved. Never take a stamp's first ten characters as its day.
- "The newer edit wins" compares UTC stamps as strings.
- All time is the reader's time with the app: the all-time window opens on
  the day in `reading/_since.json` (`reading::all_time_from`), or at a
  column's first entry when that is earlier, for reading, memorization and
  prayer alike.

### Reading

- **Reading time goes to the verses on screen.** The shell reports, once a
  second, the first and last verse with a whole word on screen. The core
  (`reading::DwellTracker`, `reading::record_spans`) spends each second on
  those verses in order, each up to the time its words take at the reading
  rate; time beside verses already read is credited to nothing. A pass
  completes at 85% of the chapter's words with its last verse reached.
- The reading rate is 300 words a minute (`reading::DEFAULT_WORDS_PER_MINUTE`)
  unless `config.readingWordsPerMinute` sets another; absent or 0 is the
  default, and `reading::words_per_minute` holds it to its bounds. The core
  reads the setting and the shell only shows the field. On file, `dwell` stays
  in seconds at 700 words a minute (`reading::FILE_WORDS_PER_MINUTE`) and
  `perVerse` in thousandths, so a change of rate rewrites no record and an
  older build reads the same coverage.
- One completed pass per visit: after a pass completes, the tracker credits
  that chapter nothing more until another chapter has been shown
  (`DwellTracker::finish`). The clock stopping is not leaving.
- The tracker's refusals: a grace window before anything accrues (refunded
  once survived), an idle cutoff, and nothing on screen stops the clock and
  banks the tail. A late sample credits at most a few seconds. Only the first
  pane is tracked, and nothing while a dialog, Present, a map, the concept
  study or the study panel is up.
- On file a chapter's pass is `perVerse` (thousandths of each verse read),
  with `reached` and `dwell` kept in step so a build without `perVerse` reads
  the same coverage. Seconds such a build adds to `dwell` alone, and a pass
  with no `perVerse`, are placed from the first verse down to `reached`.
- The navigator's glow: never read is fully lit, part-read glows by what is
  left, read glows by how long ago, and any contact in the last 30 days is
  quiet.
- **A finished chapter is acknowledged in one line.** A bar pinned to the foot
  of the pane, never moving with the text, appears once the chapter's last
  line is on screen above it: "Read" once this visit's pass is complete, and
  the way to the next chapter. A plan day or plan closed by that chapter is
  named in one toast, only within seconds of a completed pass. There is no
  animation and no toast for the chapter itself.
- **Continuous scroll shows a book as one page** (`config.continuousScroll`,
  off unless the reader turns it on under Settings › Reading). The pane stacks
  the book's chapters as it is scrolled, and the pane's chapter is the one
  holding the first whole word on screen. With verse numbers on, the first
  verse of each chapter is numbered with its chapter, "41:1"
  (`LayoutConfig::chapter_label`), and a chapter opens as a paragraph does:
  indented, a paragraph's space below the chapter before. The bar says "Read" while the end of a
  chapter just read is on screen, and names the next book at the end of the
  book. A chapter laid out above the ones shown is placed only while the
  scroll is still, so a moving scroll is never repositioned.
- **A screen holding more than one chapter is read from the top down**
  (`reading::screen`, `DwellTracker::tick_screen`). The seconds go to the
  upper chapter until its verses on screen have had the time they take, then
  to the next. A chapter whose pass completed takes nothing more until it has
  left the screen.

### Plans

- A schedule is generated, not stored: the plan file keeps the generator's
  parameters and the walk is deterministic given the corpus. Pacing is
  sequence-anchored: today is the lowest unfinished day and absence builds no
  backlog. A day is done when every chapter it names is read; done days are
  cached in the plan file.
- A plan has a name the reader can change and can be started again
  (`plan::restart`): same name, look and scope, days cleared, `finished`
  incremented, `countFrom` set to the reader's day. A run with `countFrom`
  counts only chapters read on or after it. On restore, of two copies with
  different `countFrom` the later stands whole.
- Stock plan names are short and carry their length: "Bible in a year",
  "Bible in 180 days", "Chronological", "New Testament in 90 days". A toast
  names its plan, never "Reading plan".
- A plan table may name each day's chapters (`byDay`), and then its days are
  read as written (`plan::table_schedule`). "Psalms & Proverbs in a month" is
  such a table: day N is Psalms N, N+30, N+60, N+90 and N+120 and Proverbs N,
  and day 30 also reads Proverbs 31.
- A plan table may name tracks (`tracks`), each a walk read across the same
  days, and a track may be read more than once (`times`). A day is one portion
  of each track. "Old Testament once, New Testament 4 times, in a year" and its
  180-day partner are such tables: the Old Testament is read once beside four readings
  of the New, and both end on the last day.
- A chapter a plan names again is read only by a reading after the day its
  earlier naming was done (`plan::earlier_namings`, `plan::read_after`), so one
  reading never closes two days. Such a plan counts from the day it is started
  (`countFrom`).
- A retired stock plan keeps its row (`Builtin.retired`) so a plan under way
  keeps its name, icon and schedule. It is not offered.
- The Plans screen is three tabs: Current, Start a plan, Finished. It opens
  on Current with anything under way, else on Start.
- A devotional is one entry a day, completion declared by the reader, and the
  next entry waits for the next local midnight.
- The chronological table must cover every chapter of the canon exactly once
  (`scripts/build-chronological.mjs` fails otherwise).

### Memorization

- All memorization is a verse with a card, scheduled by an adapted SM-2. A
  passage only groups verses (`memory/passage.rs`): one row of the hub, one
  place in the queue, one against the daily cap. Working it is its due verses
  in order, then the first verse not passed yet; a pass opens the next in the
  same sitting. The first verse's card carries `through` and `perVerse`; a
  passage card without `perVerse` reads as every verse on one schedule and is
  split on its first grade. Removing a passage deletes every verse's card and
  records a tombstone for each.
- The hub is cards, least known first, each with the first words of its
  verse. A review that runs out of rows returns to the hub.
- Plain words: a row's button is "Review"; a verse is New, Learning, Known or
  Known well. Known means on a schedule of a day or more (`memory::known`).
- The review history shows each hub row against the last 14 days, paged, with
  chips for reviewed, not recalled and not reviewed, and a find server.
- Memorization is judged by the days its reviews were kept up
  (`memory::Upkeep`), counted from the day the first verse was added
  (`MemoryWindow.kept_of`), never by how many reviews there were.
- Verses added is a count for the window, never a rate.

### Prayer

- A prayer has a type (`prayer::KINDS`); a question is one, and can be
  answered. A request can instead be kept as ongoing, and an ongoing one is
  archived, not answered.
- A daily limit (`config.prayersPerDay`, 0 for none) shows the least recently
  prayed first, judged by the last day prayed before today.
- A prayer can be pinned (`prayer::set_pinned`) and unpinned at any time. A
  pinned prayer leads the list, is shown every day and does not count against
  the daily limit.
- An answered prayer is remembered on its date in every later year
  (`prayer::answered_years_ago`): it leads the Pray screen with the note
  written then, and a chip under the reader says so until Pray is opened that
  day. Archived prayers are not remembered; 29 February is kept on the 28th.

### The Activity card

- All of it is worked out in `core::standing` and fetched as
  `plumbline_engine_activity_json`: the card's mark, each line's arrow, and
  what the next mark takes. The shell only words and draws it.
- There are five windows: today, 7 days, 30 days, the last 365 days, all time. Each is
  measured against the same number of days immediately before it
  (`reading::baseline`); today against the daily figure of the 7 days before;
  all time against nothing.
- The card always carries one mark of seven: a dotted ring (no earlier
  period), an empty ring, a quarter ring (weakest under half), three quarters
  (under 90%), a tick (all at 90% or better), a silver star (one ahead), a
  gold star (two or more, none short). None is a warning.
- Ahead is growth of more than 10%, or a high level held. The bars: reading
  the Bible once a year in words a day; memorization kept up on 90% of days
  with 50 verses known or one added a week; prayer on 90% of days. Prayer's
  bar never earns the star alone. An unfinished today is left out when that
  is the better figure.
- Glints: reading at 1, 2, 3 and 5 times a year through the Bible;
  memorization at 50, 100, 250 and 500 verses known with reviews kept up;
  prayer for 90% of the last 7, 30 and 365 days. They are still under
  `prefers-reduced-motion`.
- A line always carries one of four arrows: up, down, level, or three dots
  with no earlier period. Today never draws down. A figure counted in days
  that is level at every day of its window draws up.
- The next mark is said as a number: words a day (never chapters), days of
  reviews or prayer, verses. Reading what it asks must move the card; the
  sweep in `standing/tests.rs` holds every figure to that.
- The card holds its shape: nothing moves when a window is picked. It is
  there from the first open, with zeros.

### Screens

- The Study page leads with four doors: Plans, Memorize, Topics, Notes. Plans
  have no rows of their own there.
- Settings is five pages: Language, Appearance, Reading, Downloads, Report a
  problem. A new setting goes on one of them.
- **The top bar can be hidden** (`config.hideTopBar`, Settings › Appearance).
  One bar at the foot of the screen then holds the chapter name between the
  two chapter arrows, the service mark, search and the menu, and nothing else,
  so the chapter name is never cut short. The destinations (Read, Study, Pray,
  Sing, Share) are the first rows of the menu, above Settings, and the menu
  marks the one that is open. The chapter name opens the navigator, and a
  second press on it, on search or on the menu closes what the first press
  opened. Away from the reader the chapter name leads back to it. Each
  screen's own bar becomes its title with a close mark at the top right. A
  single pane's bar is hidden with it, and the menu offers Split pane in its
  place.
- The Bible map under the text can be switched off (`config.canonStrip`,
  Settings › Appearance).
- Until the reader chooses, the top bar is shown and the map is on, at every
  width (`Session.topBarHidden`, `Session.canonStripShown`). An absent key
  means the reader has not chosen.
- The menu's Random verse row, beside History, opens one verse of the active
  pane's Bible in the reader, marked as a verse reached by a link is. Every
  verse is equally likely (`Corpus::verse_for`). The shell supplies the
  entropy and the core turns it into a verse, so the choice is deterministic
  under test.
- A verse's own actions are one row: add note, tag verse, add to thread.
- A page that lists what the reader made must offer a way to make one. The
  Memorize page, the Notes list and the Topics page each have a field that takes
  one verse by its reference (`lib/VerseBox.svelte`) and adds it, starts its
  note or opens its tag picker. A chip that says Add opens the form it names.
- Text size is the first setting on Settings › Appearance.
- The tag picker is a text server first: typing narrows, Enter takes or makes
  the tag of that name, and the eight most recent tags are chips once there
  are nine tags. Rename, category, merge and delete are on each tag's menu on
  the Topics screen (`study/tagActions`). Re-adding a tag writes nothing.
- A phone sheet with a text field is placed from `visualViewport`
  (`lib/keyboardInset.ts`), never taller than it, and moves once after the
  viewport holds still.
- A book's name alone is searched as a word (`search::book_query`), with a
  link to the book above the count; a query with a chapter is an address.
- Service detection (`core::session_slot`): the window is 30 minutes before
  `config.sundayService` to 3 hours after. A named seating shows a mark; a
  double tap dismisses it for that window. `config.serviceDetectionOff` turns
  it off.
- A device that can put the app on its home screen and has not done so is
  asked to, by the chip after the tip (`shell/installHint.svelte.ts`). An
  iPhone or iPad is given the steps, and a browser that offers to install is
  given an Install button. Done hides the chip for two days, and it is gone
  once the app is installed. Its day is kept in `localStorage`.
- A monthly backup reminder (`shell/backupReminder.ts`) lives in
  `localStorage`, as does the backup phrase: facts about a device are not
  restored onto another.
- A tip (`shell/spotlight.ts`) is the first chip of the row under the text.
  The first seven come one a day, the next four three days apart, and the rest
  a week apart. The first tip and every fourth after it is Words and verses,
  which says how to open a word's study and a verse's menu, and its two
  buttons open each one on the first word on screen. The other tips skip
  features the reader already uses. The position and the count are kept in
  `config.spotlight`, and a position without a count is read as a settled
  reader's.

### Themes and glow

- Nord is the dark theme and Nord Light the light one; `System` resolves to
  those by the device's setting, and a home that never chose is on `System`
  (`config::DEFAULT_THEME`). A device that states no preference gets Nord
  Light.
  Retired tokens read as their nearest survivor (`Theme::parse`,
  `RETIRED_THEMES`).
- The list is curated: one quiet theme per paper, at most one loud partner.
  Themes are picked from cards that picture the app in that theme. No theme is
  named for something a Bible reader would wince at.
- Body ink is near neutral in every theme; colour lives in accents and
  chrome. Every text role clears WCAG AA on every surface it is painted on
  (`every_text_role_clears_aa_on_every_surface`).
- Glow is a halo on the reader's page only, never on the app's own text. A
  change of theme resets every glow to the new theme's own. Verses with a note
  and verses being memorized glow unless switched off (`glowNotesOff`,
  `glowMemorizedOff`); tagged verses glow only when switched on
  (`glowTagged`). Each kind has a colour picked from discs of the colours
  themselves. Anything themed is picked by sight, not from a list of names.

### Restore and stock

- Restore merges (`core::merge`): notes and prayers by id with the newer edit
  winning; unions for tag members, weave links, plan days, hymn favourites and
  days prayed; per-chapter and per-day maxima for reading, and per-verse
  maxima for two copies of one pass; the backup's settings with both
  histories. It works on raw JSON so unknown fields survive, and a file it
  cannot read is never written over a readable one.
- The stock study set (`stock/`) is seeded once; the reader's edits and
  deletions stick. Stock tags ship empty. The set ships one prayer, Psalm
  119:18 in the King James's words, kept as ongoing. A stock file may ask for
  the instant or the day it is seeded (`{now}`, `{today}`), and the shell fills
  those in (`home.stampStock`).
- A new home starts with three things in place (`engine/starter.ts`): the stock
  prayer, John 3:16 as a memory card, and Bible in a year under way. They are
  added once, on the first open of a home that holds nothing, through the same
  calls the reader's own buttons make, so they are ordinary items the reader
  can work, change or delete. A home that already holds anything never gets
  them. The browser tests start without them (`plumbline:starter` set to `off`
  in `localStorage`).

## Layout of the tree

| Crate | What it is |
|-------|------------|
| `crates/core` | Pure domain: corpus, search, weaves, tags, plans, memory, prayer, reading, config, atomic store |
| `crates/layout` | Greedy line-breaker and hit regions, measuring through a callback |
| `crates/ffi` | The single flat C ABI, compiled to wasm for the shell |
| `crates/hydrate` | CLI: copy and verify the data pack into a home |
| `apps/web` | The PWA: Svelte over the core compiled to `wasm32-wasip1` |

Layout and hit-testing live in the core. Given a chapter, a width and a
measure callback, the core produces a display list: positioned runs and a
table of tappable word rectangles carrying verse, token index and Strong's
codes. The shell paints the list and sends taps back to be hit-tested.

The study panel is a content model (`core::panel`): typed blocks of runs with
a semantic colour role, a size and an optional link URI. The shell maps roles
to its palette. Every link parses in the core (`plumbline_route_link_json`).

## The ABI

- There are two opaque handles, the engine and a display list. Scalars go in;
  JSON comes out as
  NUL-terminated UTF-8, camelCase. A returned string is the caller's to free
  with `plumbline_string_free`; inputs are borrowed for the call. Null means
  no value or an error.
- Every entry point is wrapped in `catch_unwind`.
- An engine opened from bytes has no home: reads answer empty and writes
  return the "no home" error.
- On a serde enum, `rename_all` renames variants only; a tagged union also
  needs `rename_all_fields = "camelCase"`.
- **The shell's types for engine answers are generated** from the Rust wire
  structs into `apps/web/src/engine/wire.generated.ts`:
  `cargo run -p plumbline-ffi --features ts --bin plumbline-tsgen`. CI fails on
  drift. An answer is a named struct, never `serde_json::json!`. A field that
  can be left out carries `#[serde(default, skip_serializing_if = ...)]`, which
  is what marks it optional in TypeScript. Two wire types cannot share a name;
  the generator refuses. The shell uses no `any` type, and the rules check
  fails on one.
- After changing the extern surface, regenerate the header, after `cargo fmt`:
  `cargo run -p plumbline-ffi --features bindgen --bin plumbline-bindgen`.
  CI fails on drift. Keep wasm-only exports (`crates/ffi/src/wasm.rs`) in the
  bindgen exclude list.
- A new trailing argument on an existing endpoint reads as 0 from a caller
  that does not pass it, so 0 must mean the old behaviour.

## The web shell

- **There is one engine thread.** The engine lives in one worker
  (`engine/engine.worker.ts`), the only thread that can answer layout and tap
  calls. Nothing synchronous may hold it long: background loading and index
  warming run as separate tasks with yields between them. The engine's hooks
  are single-slot and only the worker wires them.
- **Reads are a cache.** Components read through `Session.q()`: a miss returns
  null and starts the fill, and the reply re-runs what depends on it. More
  data from the engine refreshes (`Session.refresh`): each read stays on
  screen until its new answer arrives. Only a write invalidates. Values that
  cross to the worker must be plain, not `$state` proxies.
- **Measure and paint must agree.** Layout is measured in the worker and
  painted on the main thread, so both must hold the same font files and be
  told the same face. Every bundled face carries every glyph the text can
  contain, keeps its kerning and ligature tables and its weight axis. The
  width cache is keyed by the full font string.
- **The depot is the only module that touches the Cache API**
  (`engine/depot.ts`). Nothing the engine worker needs may depend on a
  service worker controlling the page. Lookups ignore `Vary`; stored
  responses are ones the depot constructs.
- **The pin is not checked when it is read** (`engine/pin.ts`): a manifest stored
  beside the bytes, written only after every file it names is verified
  against its hash. Every read is "try the depot, else the cold path", and
  the cold path downloads only what is absent. A warm boot makes no network
  request before text.
- **The service worker serves the shell and nothing else.** It has one bucket, shared with the depot. Hashed assets are cache-first; navigations and
  unversioned files are network-first with a short timeout.
- **The shell's file list comes from the build** (`shell-manifest.json`),
  never from what a page happened to load. A new version is noticed by
  comparing its build id, never by reading `index.html`.
- **The pack manifest is the load spec** (`formatVersion: 2`): each entry has
  a `stage` (`text`, `study`, `corpus`, `optional`), a hash over the raw
  bytes, and where it applies `seedOnce` or a `role`. The loader switches on
  those. The corpus cache must build byte-identically.
- The in-memory home evicts pack files it has read, and only under `data/`:
  the user subtree is diffed against IndexedDB to derive deletions, and
  `data/kjv-notes.jsonl` is re-read on every authoring write.
- Settings › Offline counts only this device's files (`devicePackFiles`).
- The shell keeps a TypeScript twin of the share-link builder
  (`shell/church.ts`), because links are read synchronously; both sides are
  held to `crates/core/src/church_vectors.json`.
- The performance flag (`engine/perf.ts`) must never gate the bug report.
- `vite preview` serves the production Content-Security-Policy read from
  `ops/hetzner/cloud-init.yaml`, so the browser tests run under it. Changing
  the inline script in `index.html` means updating the Caddyfile on the .ch server
  first; Cloudflare's headers are generated from the same file at each deploy.

## Data formats (frozen)

- **`kjv.jsonl`**: line 1 is a header `{format, tokenization, source, verses}`;
  every other line is a verse `{"b":OSIS,"c":ch,"v":vs,"t":[token,...]}`. A
  token is `[pre, word, post, [strongs], flags]`; flags: `1` added (italics),
  `2` divine name, `4` psalm title, `8` paragraph mark precedes.
- **`strongs.json`** is one object, `"H7225" → {lemma?, xlit?, pron?, …}`.
- **`kjv-notes.jsonl`** holds the 1769 margin notes as `{"b","c","v","note"}`.
- **weave**: `{format:"overlay-weave-v2", name, kind, tokenization, notes,
  notesSource, created, approved, links:[{a, b, label?, approved?, spanA?,
  spanB?}]}`, an undirected graph of verse links.
- **note**: one file per note, `notes/<slug of refKey>-<id>.json`, format
  `plumbline-note-v2`. A `pure-note-v1` file is read, never written: it loads
  as one note with an id derived from its verse and creation stamp, and is
  rewritten as v2 on its next edit.
- **reading**: `plumbline-reading-v1`, one file per book, plus the day ledger
  `_days.json` and `_since.json`.
- **encrypted backup**: the backup zip as an age v1 file with one scrypt
  recipient, work factor 2^15, under five BIP39 English words
  (`core::backup`, checked against the C2SP vectors). `age -d` opens it.
- **overlay delta** (`akjv.jsonl`): spans `[startTok, endTok, replacement]`,
  rendered as `pre(start) + replacement + post(end)`.
- **own Bible**: `own.json` is `plumbline-own-bible-v1`, the module's name,
  books, versification and the verses printed under another number; its text
  is a corpus cache stamped `own-tok1`.
- **`tr1894.jsonl`** is the Greek New Testament in the corpus format, stamped
  `tr1894-tok1`. A word carries its Strong's number, and its form's own number
  after it where the King James tagging uses one.
- **`wlc.jsonl`** is the Hebrew Old Testament in the corpus format, stamped
  `wlc-tok1`, at the King James verse addresses. A word carries the Strong's
  numbers of its lemma, a joining line or verse end is its `post`, and a psalm's
  title carries flag `4`. `data-prep/hebrew/build-wlc.py` builds it.
- **`tr1894-kjv1769.jsonl`** is the alignment of the Greek with the King
  James, format `plumbline-alignment-v1`. Line 1 is a header
  `{format, original, bible, verses}` naming both tokenization stamps; every
  other line is a verse `{"b","c","v","groups":[{"g":[...],"e":[...],"h":[...]}]}`.
  `g` holds Greek token indexes, `e` the Bible's, and `h` the Bible words of
  the group that carry its meaning. Every Greek word of a verse is in exactly
  one group. It is built from the chapter files under
  `data-prep/alignment/kjv-tr1894/` by `data-prep/alignment/build.py`, and it
  is in the pack with role `align:grc`, fetched when the Greek is opened.
- **`wlc-kjv1769.jsonl`** is the alignment of the Hebrew with the King James
  in the same format, built from `data-prep/alignment/kjv-wlc/` and packed
  with role `align:hbo`.
- Every shipped corpus sits at the KJV's verse addresses, so `refKey` means
  one verse in all of them. A tradition's own numbering is only annotated
  (`core::versification`).
- The tokenizer is an offline step; loaders refuse a tokenization mismatch.
- Writes are atomic: a temp sibling, fsync, rename (`core::store`). Anything
  enumerating the reader's folders skips `store::is_temp_name`.

The data home is the first of `$PLUMBLINE_HOME` / `$OVERLAY_HOME`, a tree
containing `data/kjv.jsonl`, the executable's directory, or the per-user data
directory. Seed one with:

```sh
cargo run --release -p plumbline-hydrate -- copy --from . --to ~/.local/share/plumbline
```

## Testing

- A regression test must be able to fail against the bug it describes. Reason
  that through and say why in the pull request; do not prove it by breaking
  the fix and rerunning.
- Traps:
  - Playwright's `page.route()` bypasses service workers; service-worker
    behaviour needs a real stalling origin (`e2e/network.spec.ts`).
  - A fixed millisecond ceiling proves nothing about scheduling; derive the
    budget from the machine's own measured cost.
  - A ratio between two things that both regress sees nothing; calibrate
    against something the defect does not touch.
- A first visit must leave the device able to boot with the network off, and
  that is a test.
- Keep the boot-responsiveness test green.
- Tests that set process-global state (the UTC offset, the active language)
  are in their own binary or are `#[ignore]`d and run single-threaded.
- A run tests only what was rebuilt. `npm run build` re-bundles TypeScript
  only; after touching a Rust crate, rebuild and pack the wasm first. After
  touching `data/` or `stock/`, run `npm run pack:data`.

## Verification

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked -p plumbline-core -p plumbline-layout -p plumbline-ffi -p plumbline-hydrate
cargo build -p plumbline-ffi --release --target wasm32-wasip1
cd apps/web && npm run pack:data && npm run pack:wasm && npm run check && npm run build
node scripts/no-comments.mjs && node scripts/prose.mjs
npm run test:e2e
```

Run local checks once, at the end of the work, and let CI run the full
browser suite.

## Working with the owner

- **Every feature is run locally before it is handed over.** Start the dev
  server as part of building it, so the owner can try the change in a browser:
  `CHOKIDAR_USEPOLLING=1 npx vite --host 127.0.0.1 --port 5173 --strictPort`
  from `apps/web`, and give the address.
- **The local run follows the code.** Every later edit must reach the open
  browser without the owner asking. The tree is on a Windows drive under WSL,
  where file events do not reach Vite, so the server is always started with
  polling as above and never without it. After each edit the owner is meant
  to see, fetch the changed file from the server and confirm the edit is in
  it; restart the server when it is not. A change to a Rust crate reaches the
  browser only after the wasm is rebuilt, `npm run pack:wasm` is run and the
  server is restarted, since the browser keeps the engine it loaded under the
  old build id. A change to `data/` or `stock/` needs `npm run pack:data` the
  same way.
- **The local tree is left clean once the work is merged.** Stop the dev
  server, check out `main`, pull, and delete every local branch whose pull
  request is merged (`git branch -D`, since a squash merge leaves the branch
  unmerged in git's eyes). Run `git fetch --prune` so the remote's deleted
  branches go too. The next piece of work then starts from the latest `main`
  with no stale branches.

## Releases

A merged pull request that bumps the version is the release. Open the pull
request with the bump in `Cargo.toml`, `Cargo.lock` and
`apps/web/package.json`, and turn on auto-merge
(`gh pr merge <n> --auto --squash`). Every push to `main` runs
`.github/workflows/release.yml`: when `v<version>` is not yet tagged it
confirms the tree passed CI, creates the tag and the GitHub Release, and
deploys the site to the server that serves the .ch (`ops/hetzner/`) and to
Cloudflare, which serves the .org (`ops/cloudflare/`), then proves every
served byte against the release's `SHA256SUMS`. Nobody pushes a tag by hand, and a
tag that exists is never moved. A red run is re-run once automatically. A
manual `workflow_dispatch` run is a dry run.

The site is served at <https://plumblinebible.org/> and
<https://plumblinebible.ch/>, two origins; share links name the .org unless
the reader picks the .ch (`config.shareOrigin`). Every release also attaches
the whole served site as `plumbline-site.tar.gz`.
