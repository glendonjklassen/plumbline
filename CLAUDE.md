# Plumbline — working rules

## Product rules

- **Shipped copy is plain, standard app copy.** Short imperative labels and
  flat sentences — no metaphors, rhetorical questions, or clever asides
  ("Choose a tag to rename", never "Which tag would you like to file?"). The
  test: would the string look normal in a mainstream app's settings screen?
  Applies to every user-visible string in `crates/core/src/i18n/` (every
  language) and any hardcoded shell copy.
- **No first run, and no personas.** The welcome screen, its four paths
  (curious / new believer / sharing / established) and the `start=new` link
  parameter were removed 2026-08-31: the reader is the first screen. A shared
  link's destination opens straight away, because a person handed it over and
  provides the context the welcome used to.
- **No analysis tiers.** "Scholars' analysis" (renderings, morphology,
  same-root-across-testaments, Treasury cross-references) and "Machine
  analysis" (appears-alongside, most-used-in, leitwort) were removed
  2026-11-22, with `crates/rnd`, `core::crossref`, their data files
  (`bridge/`, `cross-references.tsv`, `morphology.jsonl`, the witness and
  prior files) and the pack's `analysis` stage — git history has them. A word
  study is the dictionary entry, the word-usage lens, and the reader's own
  rows. Do not reintroduce a settings gate for study content.
- **One shell: the PWA (`apps/web`).** The GTK and WinUI desktop shells were
  retired 2026-07-25 and the Android/Compose one 2026-08-30 — git history has
  them all; ignore stale references to parity, "the two shells", or the
  Compose "UX gold standard". A native shell may be rebuilt from scratch one
  day, which is why the C ABI stays.
- Distribution: the PWA, deployed to <https://plumblinebible.org/> and
  <https://plumblinebible.ch/>, two boxes at two providers behind both names
  (`ops/hetzner/README.md`). Each name is a separate browser origin; share
  links name the .org unless the reader picks the .ch on the Share screen
  (`config.shareOrigin`, one of `church::MIRRORS`), and About lists both. Every
  release also puts the whole served site in `plumbline-site.tar.gz` beside
  it, linked from the Backup dialog, for anyone to keep or host without us. No app store,
  no account.
- `../overlay` (Haskell) is the read-only reference implementation — port
  from it, never modify it.
- Frozen contracts: the on-disk data formats (§Data formats below), `kjv1769-tok2`
  tokenization stamp, the camelCase wire JSON (additive evolution only), and
  refKey (`"Gen 1:7"`). The format tags keep their pre-rename names on purpose —
  they sit inside shipped backup zips, so renaming them with the product would
  break restore-from-backup: `overlay-weave-v2`, `overlay-memory-v1`, and
  `pure-note-v1`, which is still READ (never written) since notes became
  `plumbline-note-v2` in v0.78.0 (below).
- **Breaking, v0.78.0: notes are a list per verse.** One file per note,
  `notes/<slug of refKey>-<id>.json`, format `plumbline-note-v2` with an `id`
  (`crates/core/src/usernote.rs`). A `pure-note-v1` file still loads as one note
  whose id is derived from its verse and creation stamp, so two devices agree on
  it, and is rewritten as v2 on its next edit. Builds before 0.78.0 refuse v2
  files. The ABI's `plumbline_engine_user_note_set` is gone; notes are added,
  edited and deleted by id.
- **A passage is memorized verse by verse** (2026-11-27,
  `crates/core/src/memory/passage.rs`). All memorization is a verse with a
  card; a passage only groups them: one row of the hub, one place in the queue
  and one against the daily cap. Working it is its due verses in order, then
  the first verse not passed yet; a pass opens the next in the same sitting.
  On disk the first verse's card carries `through` and `perVerse`, and every
  other verse gets an ordinary card when it is first graded. A passage card
  without `perVerse` is from a build that drilled it as one chunk: it reads as
  every verse on that one schedule and is split on its first grade. Removing a
  passage deletes every verse's card and records a tombstone for each.
- **A day is the reader's own; a stamp is a UTC instant** (2026-11-28,
  `crates/core/src/civil.rs`). Shells send UTC stamps, and those are what
  "the newer edit wins" compares. Every DAY the core works out — read today,
  due today, the plan's day, the daily cap — goes through
  `civil::date_to_days`, which moves a UTC instant to the reader's clock using
  the offset the shell sets (`plumbline_set_utc_offset_minutes`); a bare
  `YYYY-MM-DD` is already a day and is never moved. Never take a stamp's first
  ten characters as its day: that is the UTC date, which is tomorrow all
  evening west of Greenwich. The shell's `dayStamp()` is the local day as a
  bare date.
- **All time is the reader's time with the app** (2026-11-29). The Activity
  card's all-time window opens on the day in `reading/_since.json`
  (`reading::all_time_from`) for reading, memorization and prayer alike, or at
  the column's first entry when that is earlier. It is not each column's own
  first entry: a prayer list begun nine days ago read "prayed 9 of 9 days".
- **Activity is measured against the period before** (2026-12-01,
  `reading::baseline`). The last 7 days against the 7 before, the 30 against
  the 30 before, today against the daily figure of the 7 days before it; all
  time has no arrow, and neither does a window whose earlier period the
  reader's time with the app does not cover. It was the next broader window,
  which contains the one measured, so a rising window could be marked down.
  Today draws no down arrow. The card always carries one mark of seven and a
  line always one of four (2026-12-04; a mark that came and went read as
  broken). The card: a dotted ring with no earlier period, an empty ring with
  nothing in the window, a ring a quarter filled when the weakest practice is
  under half of the earlier period, three quarters when it is under 90%, a
  tick when every practice is at 90% or better, a silver star when one is
  also ahead, and a gold star when two or more practices are all ahead. A line: a
  green triangle for above, a red one for below, a dash for level (and for
  Today when behind), three dots with no earlier period. A figure counted
  in days (reviews kept up, prayer) that is level at every day of its window
  draws the green triangle, not the dash (2026-12-09), and Today's reviews
  line carries the kept-up arrow. No level of the card's
  mark is a warning. "Ahead" is growth OR a high level held
  (2026-12-04): growth is a ratio with a ceiling, so each practice has a bar —
  reading the Bible once a year in words a day, memorization kept up on 90% of
  days with 50 verses known or one added a week, prayer on 90% of days. A
  practice over its bar never counts below steady, and holding 90% of the
  earlier period over it is ahead; a chapter a day is under the bar on
  purpose. Prayer's bar never earns the star by itself. The mark shines on the
  tick and on either star (2026-12-04): glints on its right for reading, one
  for each time a year the pace goes through the Bible up to three, and on
  its left for memorization, at 50, 100 and 250 verses known with the reviews
  kept up, and under it for prayer (2026-12-09), on 90% of the last 7 days, of
  the last 30 as well, of the last 365 as well, whichever window is picked;
  prayer has no fourth glint and does not run the ring through the colours. Known is on a schedule of a day or more (`memory::known`), never
  merely added. The top of either, 5 times a year or 500 verses, adds a
  fourth glint and runs the ring through the palette's colours. A tap says
  why in whole sentences ("At this pace you read the whole Bible 3 times a
  year"); the pace is never a line of text on the card, and the guide has a
  section on the levels. The tap ends with what the next level takes
  (2026-12-05), as a number and not a sentence: "1,200 more words a day for
  the next badge" (words, never chapters: a chapter count was a guess at 664
  words to one, 2026-12-09), days of reviews or prayer, verses, or "Memorize a verse or pray as well" for gold. No
  message says "practice": name reading, memorization and prayer. The glints shimmer, faster and deeper with each
  tier, and are still under `prefers-reduced-motion`. With no earlier period
  a practice over its bar still draws the tick and its shine, so all time is
  not a dotted ring for the readers who have done the most.
  Memorization is judged by the days its
  reviews were kept up (`memory::Upkeep`), not by how many there were: a
  schedule asks for fewer as verses mature. Those days are counted from
  the day the first verse was added (`MemoryWindow.kept_of`, 2026-12-16), and
  its earlier period must lie after that day too: a day before any verse
  owed nothing, and counted as kept it read "up to date on 365 of 365 days"
  to a reader a month in. The bar leaves an unfinished today out when that
  is the better figure, as reading's does (`shell/standing.ts`): a review
  owed this morning is not a day missed yet. The card holds its shape
  (2026-12-02): the mark on the title's line, the chips on their own row, the
  practices in places the card's width alone decides, and every line one
  height with or without an arrow — nothing moves when a chip is picked. The
  dots are one block labelled "Last 7 days" under weekday letters, not a strip
  per column.
- **Memorize has a review log, not stats** (2026-12-01, `memory::review_log`):
  each hub row against the last 14 days, a dot on a day it was reviewed. The
  table of counts by section and the bar per day are gone. The log is paged,
  with chips for reviewed, not recalled and not reviewed, and a find box
  (2026-12-06).
- **The next badge's figure is arithmetic in `shell/standing.ts`**
  (2026-12-12), with no strings, and `e2e/standing.spec.ts` holds every
  reading figure to its word: read what it asks and the card stands higher.
  It was inside the card and said "1 more word" for ever to a reader over the
  yearly pace but under their earlier period. A new level or message goes
  through that module and that test.
- **The Memorize hub is cards, the least known first** (2026-12-06,
  `memory::card_list`): each with the first words of its verse. A review that
  runs out of rows goes to the hub; there is no "every card reviewed" screen.
- **Verses added is a count, not a rate** (2026-12-06). The Activity card
  shows it for the window with no arrow and never "a day": adding is not a
  daily duty. The bar of one verse added a week still counts toward the star.
- **Memorize says it in plain words** (2026-12-06): a row's button is
  "Review", and a verse is New, Learning, Known or Known well. Not "drill",
  "young" or "mature", which are the scheduling literature's terms.
- **The tag picker is a box first** (2026-12-06): typing narrows the list and
  Enter takes the tag of exactly that name or makes it; the eight most recently
  used tags are chips under the box once there are nine tags (five until
  2026-12-12). Rename, category,
  merge and delete are on each tag's own menu on the Tags screen
  (`study/tagActions`), never on the picker's rows. The Tags screen is searched
  and sorted by name, most verses or most recent.
- **Stock plan names are short** (2026-12-09): "Bible in a year", "Bible in
  180 days", "Chronological", "New Testament in 90 days". The length stays in
  the name, since the Start list shows nothing else. A plan bookmark's toast
  names its plan ("Bible in a year bookmark"), never "Reading plan".
- **The Plans screen is three tabs** (2026-12-08): Current (plans and
  devotionals under way, and today's memorization), Start a plan (the built-ins,
  the custom builder, the devotionals on offer) and Finished. It opens on
  Current with anything under way, else on Start, chosen once per visit.
- **A plan has a name and can be started again** (2026-12-08, v0.97.0,
  `plan::restart`). `name` is the reader's own (any plan can be renamed; a
  blank name clears it). A finished plan stays on file under Finished; Start
  again keeps its name, look and scope, clears its days, adds one to
  `finished`, and sets `countFrom` to the reader's day: a run with `countFrom`
  counts only chapters read on or after that day (`plan::counts`), since every
  chapter of a finished plan has been read already, and any full pass may
  close one of its days, not only a chapter's first. A plan started over
  chapters that are all read gets `countFrom` too, so it does not start
  finished. A first run still counts every read. On restore, of two copies
  with different `countFrom` the later stands whole (`merge.rs`); `started`
  cannot tell them apart, because two devices following one plan each started
  it at their own moment.
- **The Activity card has five windows** (2026-12-08): today, 7 days, 30
  days, the last 365 days ("Year", `reading::YEAR_DAYS`, measured against the
  365 before) and all time. All time shows totals for reading, as Today does,
  never a figure per day. From 44em of its own width the card puts the last 7
  days beside the figures; below that the days run the card's width.
- **Plans have no rows on the Study page** (2026-12-08). A row per running
  plan and devotional sat under the Plans door; the door now counts the ones
  with something to read today, and the rows are gone. The Activity card is
  there from the first open, with zeros.
- **Nord is the dark theme and Nord Light the light one** (2026-12-08). The
  warm brown `Dark` is retired: a stored `dark` reads as Nord
  (`Theme::parse`), and `ThemeChoice::System` resolves to Nord or Nord Light.
  The warm `Light` (labelled "Cream") and the other presets stay as choices;
  the list is the next rule's. The pre-paint
  colours in `index.html` and `404.html` are Nord Light and Nord; they are in
  a `<style>`, which the CSP does not pin by hash, so only the script there
  is frozen.
- **Themes are picked from cards, and the list is curated** (2026-12-09,
  `shell/ThemePicker.svelte`). The picker is folded under the current theme's
  name; each card is a small picture of the app in that theme (nav strip, a
  few verses with the real roles, a study panel), one to a row, with no
  border. Cards run light then dark, each next to the paper nearest its own.
  One quiet theme per paper, plus at most one loud partner (Phosphor,
  Synthwave): a new theme whose paper sits beside an existing quiet one is a
  duplicate. Retired tokens read as their nearest survivor (`Theme::parse`
  and `RETIRED_THEMES` in the shell). "Light" and "Dark" are the neutral
  white and near-black (tokens `plain-light`, `plain-dark`); Night is the
  true black. **Body ink is near neutral in every theme**
  (`body_ink_is_near_neutral_in_every_theme`): a theme must work with the
  verse numbers off, so its colour lives in accents and chrome. `Palette.glow`
  is a halo on the reader's page only: verse numbers, the divine name and
  psalm titles, never on body text. It is not on the app's own text
  (2026-12-13): lit menus, settings and toasts read as blurred. The
  loud themes' palettes set it (Phosphor, Synthwave, Revelation; only
  Revelation until 2026-12-14); the reader can switch it for the dark theme
  on screen (2026-12-12, `config.glowThemes`, the "Glow" switch on
  Settings › Appearance, under the fonts and sliders and not beside the
  theme cards, where it was too prominent), and a change of theme puts every glow back to the new theme's own
  (2026-12-14, `Session.setTheme`: it was kept per theme, and a glow turned
  on once came back with that theme). A theme that comes with the glow comes
  with all of it, so the change also turns the tagged-verse switch below on
  for those three themes and off for every other, and puts the other two
  back on (their default since 2026-12-20, see below); the colours and the
  strength stay, and it is not offered on a light theme, where a halo of
  dark ink is a smudge. Under it (2026-12-13) are a switch that lights the
  text of tagged verses (`config.glowTagged`), one for verses with a note
  (`config.glowNotesOff`, on unless set) and one for verses being memorized
  (`config.glowMemorizedOff`, on unless set; 2026-12-14: every verse with a card or inside a
  passage), the one case of a halo on body text, drawn in any theme. A verse
  that is more than one takes the colour of the later in that order. Each of
  the four kinds has its own colour (`config.glowColors`,
  `config::GLOW_KINDS` to one of the six plan colours as the theme has it):
  a row of small discs of the colours themselves under its switch while it
  is on, never a list of names: anything themed is picked by sight. With none chosen a glow is each
  text's own colour, and gold for a lit verse on a light theme. "Strong glow"
  (`config.glowStrength`, a token from `config::GLOW_STRENGTHS`; 2026-12-14)
  makes every glow a wider halo drawn twice; it is a switch while there are
  two strengths. The weave
  gutter dots have a switch on Settings › Reading (`config.weaveDotsOff`). No theme is named for
  something a Bible reader would wince at (Abyss and Wine became Lagoon and
  Mulberry). Signal, once Hazard, was retired 2026-12-12 as Revelation
  without the glow, and reads as Revelation.
- **Settings is five pages** (2026-12-14, `shell/SettingsDialog.svelte`):
  Language, Appearance, Reading, Downloads and Report a problem, a list whose
  rows each say what the page holds. It was one scroll with an "Advanced"
  fold. Appearance is everything about how the app looks, the glow included;
  Reading is how the text is read, with the daily limits and the Sunday
  service; Downloads is offline use and the study sets. A new setting goes on
  one of those; a sixth page needs a reason a reader would give ("Glow and
  marks" beside "Appearance", and "Offline" beside "Study content", were two
  places to look for one thing).
- **A verse's own actions are one row** (2026-12-09, `panel::verse_own`):
  "＋ add note", "＋ tag verse", "＋ add to thread". The "Notes" heading
  appears only over a note that exists.
- **A phone sheet with a text field sits in the visible viewport**
  (2026-12-09, `lib/keyboardInset.ts`): placed from `visualViewport`'s top
  and height, never taller than it, so the keyboard neither covers it nor
  pushes its top off the screen. With the keyboard up it takes three fifths
  of that area at most, and it moves once after the area has held still for
  a moment, with a glide (2026-12-10: following every report of a keyboard
  coming up made it jump about on a Pixel 9 Pro Fold).
- **The Study page leads with four doors** (2026-12-06): Plans, Memorize, Tags
  and Notes, two by two on a phone and four across from 720px.
- **A word is studied by its verses, never by a definition** (2026-12-20).
  The card for a word names the original word (lemma, transliteration,
  pronunciation) and links to every verse with the same native-language word,
  the same original word, and its same-root family. Strong's definition, its
  derivation prose and its list of renderings are extrabiblical and are never
  shown: not on the card (`panel::code_study`, whose `StrongsView` has no
  field for them), not in the reader's hover tooltip, not as a distilled
  gloss, and the wire's `def`/`deriv`/`kjv` keys are always empty. The
  machine-translated German and Spanish dictionaries, their caveat and the
  "English Strong's definitions" setting went with them. Do not add a gloss,
  a definition or commentary beside the text. Still owed: the pack ships
  `strongs-de.json` and `strongs-es.json`, which now feed nothing on screen.
- **A finished chapter is acknowledged, quietly** (2026-12-20). Under the
  last verse the reader shows "Read" once this visit's pass over the chapter
  is complete, and always the way to the next chapter
  (`ReaderPane`'s `chapter-end`, `Session.readJust`). A plan day closed by
  that chapter, or the plan itself, is named in one toast ("Bible in a year:
  day 12 of 365 read"), and only within seconds of a completed pass, so a
  restore or a chapter marked by hand says nothing. No animation, and no
  toast for the chapter itself. It was silent on purpose until then.
- **An answered prayer is remembered on its date** (2026-12-20,
  `prayer::answered_years_ago`). In every later year, on the day it was
  answered, it leads the Pray screen with the note written at the time, and a
  chip under the reader says "Answered 2 years ago" until Pray is opened that
  day. An archived prayer is not remembered, and 29 February is kept on the
  28th in a year without one.
- **Verses with a note and verses being memorized glow unless switched off**
  (2026-12-20). `config.glowNotesOff` and `config.glowMemorizedOff` replace
  `glowNotes` and `glowMemorized`, which were off unless set; a file that
  still has an old key is asking for what is now the default. Tagged verses
  stay off unless switched on (`config.glowTagged`).
- **A book's name alone is searched as a word** (2026-12-20,
  `search::book_query`): "lament", "john", "kings". The results carry a link
  to the book above the count, and the query is an address only when the text
  has no such word. A query with a chapter ("john 3") is always an address.
- **A weave shows its passages, not commentary** (2026-12-20,
  `Weave::own_notes`). Generated notes are never shown and the stock set
  ships none; a note the reader wrote (`notesSource: "hand"`) is. Homes seeded
  earlier keep the generated text on file, unseen. Do not ship prose with a
  stock weave.
- **A monthly backup reminder** (2026-12-20, `shell/backupReminder.ts`): a
  sticky notice after 30 days without a backup on this device, counted from
  the last backup, the last dismissal or the first day the reminder ran
  there. Its switch is in the Backup dialog, and both are in the shell's
  `localStorage`, since when a device last backed up is not something a
  restore should carry to another.
- **More data from the engine refreshes; only a write invalidates**
  (2026-12-20, `Session.refresh`). When the dictionary lands, the indexes
  finish or the overlay switches on, cached reads are marked and asked again
  on their next read, each kept on screen until its new answer arrives, and
  an answer that comes back equal wakes nobody. `invalidate()` there emptied
  every open surface up to three times in the first seconds of a visit
  (`e2e/boot-steady.spec.ts`). `invalidate()` stays for writes, where a list
  whose rows moved must not be answered from before the move.
- **Re-adding a tag is a no-op** (`tag::add_member`): nothing is written when
  the verse is already in the tag, and a name that slugs to an existing tag's
  file is that tag.
- **Service detection** (`core::session_slot`, 2026-11-29). The Sunday window
  is 30 minutes before `config.sundayService` to 3 hours after, so one stored
  time covers a late service too. The shell asks which seating it is at boot,
  on a return to the foreground, before a save and once a minute while on
  screen. A named seating shows a mark in the top bar; a tap on it says why it
  is there, and a double tap removes the service for the rest of that window
  (2026-12-06, `Session.dismissService`; kept in the shell's `localStorage`
  as day and seating, so the next service is detected as usual). `config.serviceDetectionOff` (Settings ›
  Reading) turns all of it off: every moment is the everyday seating.
- **A daily prayer limit** (`config.prayersPerDay`, 0 = none, 2026-11-29). The
  list shows the least recently prayed first (`prayer::today`), judged by the
  last day prayed BEFORE today, so the day's prayers do not shift as they are
  prayed. The reminder chip counts only those.
- **A question is a type of prayer** (2026-12-06, `prayer::KINDS`), and it
  can be answered, kept as ongoing and archived like a request.
- **A request can be kept as ongoing** (`prayer::set_ongoing`, 2026-12-03).
  The dialog the Answered button opens also offers "Ongoing": the
  request stays on the list with no Answered button and never moves to the
  answered list by itself. Its Edit form carries an Archive button, which is
  `prayer::answer` with no comment; `ongoing` stays set on the file, and that
  is what makes the answered list read "Archived" instead of "Answered".
- **The default theme is Nord** (`config::DEFAULT_THEME`, 2026-11-28) for a
  home that has never chosen one. `ThemeChoice::default()` stays `System`: it
  is what an unreadable token falls back to. The first-ever splash is the
  device's light or dark, in Nord Light or Nord (2026-12-08): the pre-paint
  script in `index.html` is pinned by hash in the servers' CSP
  (`ops/hetzner/cloud-init.yaml`) and changing it means updating both boxes
  before the release, but the colours beside it are in a `<style>` and are not.
- **Restore merges** (`crates/core/src/merge.rs`): it combines the backup with
  the device instead of writing over it — notes by id (newer edit wins, different
  ids all kept), unions for tag members, weave links, plan days and hymn
  favourites, prayers by id (newer edit wins, days prayed are a union),
  per-chapter maxima for reading (and per-day maxima for the
  reading day ledger `reading/_days.json`, which the pace reads), the backup's
  settings with both histories. Every deletion
  is recorded in `deleted/tombstones.json` (`crates/core/src/tombstone.rs`) by the
  ABI endpoint that did it, so a restore never brings it back. Records are kept,
  not pruned. A new delete path must record its tombstone, or merges will
  resurrect what it deleted.
- The bundled stock study set lives at `stock/` (threads/tags/weaves); the
  shell seeds it once and user edits/deletions stick. The stock tags are
  two, shipped empty for the reader to fill (2026-12-12): "Things I Don't
  Understand Yet" and "Favorite Verses". "False teaching" was the stock tag
  until then and no longer seeds; an install that has it keeps it.

## Layout of the tree

| Crate (package) | What it is |
|-----------------|------------|
| `crates/core` (`plumbline-core`) | Pure domain: corpus, Strong's, search, weaves, tags, config, atomic store |
| `crates/layout` (`plumbline-layout`) | Greedy line-breaker + hit regions (measures via callback) |
| `crates/ffi` (`plumbline-ffi`) | The single flat C ABI (cdylib), compiled to wasm for the shell — see [crates/ffi/README.md](crates/ffi/README.md) |
| `crates/hydrate` (`plumbline-hydrate`) | CLI: copy/verify the data pack into a home |
| `apps/web` | The PWA shell (Svelte + the core compiled to wasm32-wasip1) |

The four portable crates are dependency-light pure Rust and build anywhere,
including `wasm32-wasip1`. CI runs the portable tests, an MSRV check, a header-drift guard, and the web shell's Playwright suite. The
offline pipeline that produced the data pack is documented in
[data-prep/README.md](data-prep/README.md).

## Architecture

Decisions in force:

| # | Decision | Choice |
|---|----------|--------|
| 1 | UI strategy | **Thin shell over a shared Rust core.** Today one shell: the PWA. The GTK/WinUI and Compose shells were built and retired; the C ABI is what makes another one cheap. |
| 2 | Build order | Desktop first (GTK4) → Windows → Android → web; everything but the PWA then retired. |
| 3 | Data delivery | **Text first, the rest behind it** — the open Bible and the stock set are stage `text`; Strong's, margin notes and the hymnal follow as `study`; the other Bibles download in the background as `corpus`; machine-translated dictionaries and suggested weaves are `optional`. |
| 4 | Analysis tiers | **Removed 2026-11-22** (see Product rules). Was: two opt-out tiers and a 3 MB background pack. |
| — | Patches / signed rules | Dropped — the Ed25519 point-patch/rule layer was not ported. |
| — | Future | The paid sync SaaS was **cancelled** — the product is entirely free. Keep the data-model discipline it imposed anyway (stable ids, no host-local assumptions, exportable single-file JSON). |

```
Rust core (pure, headless, fully testable)
  ├─ crates/core     domain: canon, references, corpus, Strong's, search, weaves, threads
  ├─ crates/layout   text layout + per-word HIT-TESTING → a display list
  └─ crates/ffi      one C ABI surface → the wasm web binding

Thin shell (paints the display list, forwards input coords back to core)
  └─ apps/web        Svelte PWA over the core compiled to wasm32-wasip1
```

The load-bearing idea: **layout and hit-testing live in the core.** Given a
chapter + width + font metrics (via an injected measure callback — canvas
measureText on the web), the core
produces a *display list*: positioned glyph runs plus a table of tappable word
rectangles, each carrying its verse ref, token index, and Strong's refs. A
shell only paints that list and sends tap / hover `(x, y)` back for the core to
hit-test. Word-level study features are written once, and shells stay
genuinely thin.

## Data formats (frozen)

- **`kjv.jsonl`** — line 1 is a header `{format, tokenization, source, verses}`;
  every subsequent line is a verse `{"b":OSIS,"c":ch,"v":vs,"t":[token,...]}`.
  A **token** is a positional array `[pre, word, post, [strongs], flags]`.
  `flags` is a bitfield: `1` added (KJV italics), `2` divine name, `4` title
  (psalm superscription), `8` paragraph mark (¶) precedes the word.
- **`strongs.json`** — one minified object, `"H7225" → {lemma?, xlit?, pron?,
  derivation?, strongs_def?, kjv_def?}` (14,197 entries).
- **`kjv-notes.jsonl`** — `{"b","c","v","note"}` (1769 translators' margin notes).
- **weave** — `{format:"overlay-weave-v2", name, kind, tokenization, notes,
  notesSource, created, approved, links:[{a:"Gen 1:7", b:..., label?, approved?,
  spanA?, spanB?}]}`. A weave is an undirected graph of verse↔verse links.
- **`refKey`** — the frozen compact ref string, `"Gen 1:7"` (OSIS book id).
- **encrypted backup** — the backup zip sealed as an **age v1** file
  (`age-encryption.org/v1`) with one `scrypt` recipient, work factor 2^15, the
  passphrase being five BIP39 English words (`crates/core/src/backup.rs`, checked
  against the C2SP age vectors). Chosen so `age -d` opens it without Plumbline;
  do not fork the format. The phrase lives in the shell's `localStorage`
  (`plumbline:backupPhrase`), never in the home.
- **tokenization version** — `kjv1769-tok2`; loaders refuse a version mismatch.

The **tokenizer** stays an offline data-prep step — the runtime only
*consumes* `kjv.jsonl`, carrying the version stamp check but not the tokenizer
itself.

The **data home** is the first of: `$PLUMBLINE_HOME` / `$OVERLAY_HOME`, a
directory tree containing `data/kjv.jsonl` (a checkout counts), the
executable's directory, or the per-user data dir (`~/.local/share/plumbline`
on Linux). Seed one outside the checkout with:

```sh
cargo run --release -p plumbline-hydrate -- copy --from . --to ~/.local/share/plumbline
```

## Working on this machine (Linux)

Everything Rust builds and tests natively, and the one shipping target — the
web engine — cross-builds from here via `wasm32-wasip1`. No other toolchain is
needed.

## UI testing

- **Web shell:** Playwright end-to-end tests are sanctioned and wanted
  (`apps/web`, `npm run test:e2e`). Keep the boot-responsiveness regression
  test green — the engine lives in ONE worker thread, so a long synchronous
  engine call starves every layout/tap RPC queued behind it. Background
  loading must stay chunked with yields (see `engine.worker.ts`).
- **A regression test must be able to FAIL against the bug it describes.** Do
  not prove that by mutation — breaking the fix, rebuilding and rerunning costs
  more time than it is worth (maintainer, 2026-08-26). Reason it through
  instead, and say so in the test's comment. Three traps to reason about:
  - `page.route()` (Playwright interception) **bypasses service workers** — SW
    behaviour must be driven by a real stalling origin, see
    `e2e/network.spec.ts`.
  - a fixed millisecond ceiling that a whole un-chunked warm still fits inside —
    budgets for worker-scheduling tests must be **derived from the machine's own
    measured chunk cost**, not a constant.
  - a *ratio* between two things that BOTH regress (a German chapter turn against
    an English one, to catch a per-word cost, where the defect slows English
    too). **A comparative budget cannot see a cost both sides pay** — calibrate
    against something the defect does not touch (e.g. the same chapter re-served
    from the turn cache).

  And a run only tests what was actually rebuilt: `pack:wasm` stages to
  `public/`, and only `npm run build` copies it into `dist/`, so a skipped build
  leaves Playwright testing the engine you packed last time.
- **A warm boot must make ZERO network requests before text.** The pin
  (`engine/pin.ts`) is a manifest stored in the depot, written only after every
  file it names is present — and every pack file is checked against its manifest
  hash BEFORE it is stored (`verifierFor` in `engine/pack.ts`, passed to
  `depotBytes`), so a truncated body or a portal page is never pinned — so boot
  never asks the network anything it
  already has. Pack URLs are content-addressed per file (`?h=<hash of raw bytes>`)
  and stored EXPLICITLY in the pin, which is what makes a release that changes one
  file download one file. The pin is a CLAIM, NOT A PROOF: browsers evict, so
  every read is "try the depot, else fall back to the cold path" — and the cold
  path IS the repair, because the read-through only downloads what is absent.
  `sw.js` no longer touches `/pack/`, the wasm or the pin; those get an early
  `return`, so nothing the engine needs depends on the service worker winning its
  first-visit race.
- **The offline promise is a test, not a hope.** A first visit must leave the
  device able to boot with the network off. The SW cannot manage that alone:
  it isn't controlling the page while the shell loads and it claims the engine
  worker mid-boot, so app code stores its own downloads. **`engine/depot.ts` is
  the only module that touches the Cache API** — pack, wasm and shell all go
  through it, and the invariant is that nothing the engine worker needs may
  depend on being SW-controlled (a bare `fetch()` for one of those works on a
  desktop and fails offline on a phone). `ignoreVary: true` is baked into its
  lookups: responses come back `Vary: Origin` and Vite's `<script crossorigin>`
  requests carry an Origin that a plain fetch does not, which otherwise hides an
  entry from the request it was stored for. Entries the depot writes are
  Responses it constructs, so they carry no Vary at all.
- **Settings › Offline counts this device's files only** (2026-12-12,
  `engine/offline.ts`): `devicePackFiles`, the set the pin names. It counted
  the whole manifest, so a dictionary the reader never asked for was fetched
  by "Download everything", reclaimed by the prune as unpinned, and asked for
  again at every visit. The suggested-weaves bundle is never one of them,
  installed or not (2026-12-13, `hasOptional`): the install reads it once
  and writes its weaves into the home, and counted as the device's it was
  asked for again as 116 KB.
- **The data pack's manifest is the load spec** (`formatVersion: 2`). Each entry
  carries `stage` (`text` | `study` | `corpus` | `optional`), `seedOnce` for the stock study
  set, `role: "corpusCache"`, and a per-file `hash` over the RAW bytes — raw
  because some hosts serve `.gz` with `Content-Encoding: gzip`, so the loader
  cannot know which form it received. The loader switches on those instead of
  re-deriving tiers from filenames; `scripts/check-web-pack.mjs` (run by
  `pack:data` and CI) validates the shape and re-derives every hash from the
  shipped bytes. The corpus **idxcache must build byte-identically** — it is the
  biggest file and the manifest hashes it, so a nondeterministic cache re-mints
  every URL and re-downloads the whole pack on a release that changed no data.
- **The in-memory home evicts read pack files, and only under `data/`.** The WASI
  shim's `File` copies its input, so the home held a second copy of everything
  (~45 MB). Eviction never touches the user subtree, because `persistUserData`
  derives deletions by diffing that tree against IndexedDB — evicting there would
  permanently delete the reader's data on their next write, and truncate the
  backup zip. `data/kjv-notes.jsonl` can never be evicted either: `load_study`
  re-reads it at every authoring site.

## Verification

- `cargo test --locked -p plumbline-core -p plumbline-layout -p plumbline-ffi -p plumbline-hydrate`
- After touching `crates/ffi`'s extern surface: regenerate the header
  (`cargo run -p plumbline-ffi --features bindgen --bin plumbline-bindgen`) — CI
  fails on drift — and keep the wasm-only exports in `crates/ffi/src/wasm.rs` in
  the bindgen exclude list.
- Web: `cd apps/web && npm run check && npm run build`. Full pipeline:
  `npm run pack:data`, `cargo build -p plumbline-ffi --release --target
  wasm32-wasip1`, `npm run pack:wasm`, `npm run build`, `npm run preview`.
- **Touched a Rust crate? The web suite needs the wasm rebuilt, not just the
  bundle.** `npm run build` only re-bundles TypeScript; the engine — and with it
  the theme palette, every core behaviour, and the whole ABI — lives in
  `dist/plumbline_ffi.wasm`. Run `cargo build -p plumbline-ffi --release --target
  wasm32-wasip1 && npm run pack:wasm` before `npm run build`, or Playwright will
  test the last engine you packed and report failures that are stale by
  construction. The two ways this bites: a theme colour that looks unchanged,
  and removed ABI endpoints that look still-present.
- No 3k-line source files.

## Releases

**A merged pull request that bumps the version is the release** (2026-12-13).
Nobody pushes a tag. Open the PR with the version bump and turn on auto-merge
(`gh pr merge <n> --auto --squash`): GitHub merges it when its checks are
green, and every push to `main` runs `.github/workflows/release.yml`. That
reads the version from `Cargo.toml`; when `v<version>` is already tagged the
merge did not bump it and nothing is released. Otherwise it makes sure the
commit's tree has passed CI, creates the annotated tag and the GitHub Release
(the changelog), and deploys the PWA to <https://plumblinebible.org/>: a
Hetzner server in Helsinki (`ops/hetzner/`, its runbook and cloud-init), where
DNS has pointed since 2026-10.

CI is not run twice on one tree. A squash merge of an up-to-date branch (which
branch protection requires) has the same tree as the PR's head; the `version`
job compares the two tree hashes and looks for a green CI run on that head,
and only without one does the release call the CI workflow as its `ci` job.
It was a tag pushed by hand, and the tag ran the whole suite again minutes
after the PR had passed it.

The `site` job attaches a `SHA256SUMS` of `dist` to the release, rsyncs `dist`
to the boxes, then `ops/hetzner/check-site.sh` proves DNS and every served
byte match, then GitHub Pages is deployed as a standby that cannot fail the
release. The same check runs daily against the latest release's `SHA256SUMS`
(`site-check.yml`). A red CI or Release run is re-run once, its failed jobs
only, by `rerun-once.yml`, which is what a Playwright flake needs; a second red
holds the merge or the publish until someone looks. The tag is made only after
the tests, so a release that fails them leaves no tag and the fix ships under
the same version; a tag that exists is still never moved. A manual
`workflow_dispatch` run is a dry run: it builds and tests everything and
publishes nothing.
