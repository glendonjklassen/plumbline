import type * as W from "./wire.generated";
import type { WasmEngine } from "./engine";

export interface LayoutCfg {
  width: number;
  lineHeight: number;
  spaceWidth: number;
  verseNumGap: number;
  paraIndent: number;
  paraSpacing: number;
  versePerLine: boolean;
  chapterLabel?: boolean;
  verseNumbers?: boolean;
}

export interface LayoutRows {
  original: StudyEngine;
  rows: string;
  marked: number;
  greekSize: number;
  romanSize: number;
}

export type Grade = "again" | "hard" | "good" | "easy";

export function nowStamp(): string {
  return new Date().toISOString().replace(/\.\d{3}Z$/, "Z");
}

export function dayStamp(): string {
  return localDay();
}

export function utcOffsetMinutes(): number {
  return -new Date().getTimezoneOffset();
}

export function localDay(): string {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

export class DisplayList {
  #w: WasmEngine;
  #ptr: number;
  #json: unknown | null = null;

  constructor(w: WasmEngine, ptr: number) {
    this.#w = w;
    this.#ptr = ptr;
  }
  get raw(): unknown {
    this.#json ??= JSON.parse(this.#w.takeStr((this.#w.exports.plumbline_layout_to_json as Function)(this.#ptr) as number)!);
    return this.#json;
  }
  get height(): number {
    return (this.#w.exports.plumbline_layout_height as Function)(this.#ptr) as number;
  }
  get width(): number {
    return (this.#w.exports.plumbline_layout_width as Function)(this.#ptr) as number;
  }
  get itemCount(): number {
    return (this.#w.exports.plumbline_layout_item_count as Function)(this.#ptr) as number;
  }
  hitTest(x: number, y: number): W.WireHit | null {
    const s = this.#w.takeStr((this.#w.exports.plumbline_layout_hit_test_json as Function)(this.#ptr, x, y) as number);
    return s ? JSON.parse(s) : null;
  }
  free(): void {
    if (this.#ptr) (this.#w.exports.plumbline_layout_free as Function)(this.#ptr);
    this.#ptr = 0;
  }
}

export class StudyEngine {
  #w: WasmEngine;
  #engine: number;
  onAuthored: () => void = () => {};
  onReadingWrite: () => void = () => {};

  private constructor(w: WasmEngine, engine: number) {
    this.#w = w;
    this.#engine = engine;
  }

  static open(w: WasmEngine, home: string): StudyEngine {
    const homePtr = w.inStr(home);
    const [engine, err] = w.withErrSlot((slot) =>
      (w.exports.plumbline_engine_open as Function)(homePtr, slot) as number,
    );
    w.freeStr(homePtr);
    if (!engine) throw new Error(err ?? "engine open failed");
    return new StudyEngine(w, engine);
  }

  static openLang(w: WasmEngine, home: string, lang: string): StudyEngine {
    const homePtr = w.inStr(home);
    const langPtr = w.inStr(lang);
    const [engine, err] = w.withErrSlot((slot) =>
      (w.exports.plumbline_engine_open_lang as Function)(homePtr, langPtr, slot) as number,
    );
    w.freeStr(homePtr);
    w.freeStr(langPtr);
    if (!engine) throw new Error(err ?? `no ${lang} text on this device`);
    return new StudyEngine(w, engine);
  }

  static openOriginal(w: WasmEngine, home: string, code: string): StudyEngine {
    const homePtr = w.inStr(home);
    const codePtr = w.inStr(code);
    const [engine, err] = w.withErrSlot((slot) =>
      (w.exports.plumbline_engine_open_original as Function)(homePtr, codePtr, slot) as number,
    );
    w.freeStr(homePtr);
    w.freeStr(codePtr);
    if (!engine) throw new Error(err ?? `no ${code} text on this device`);
    return new StudyEngine(w, engine);
  }

  get wasm(): WasmEngine {
    return this.#w;
  }
  get handle(): number {
    return this.#engine;
  }

  #call<T>(f: (...ptrs: number[]) => T, args: (string | null)[]): T {
    const ptrs = args.map((a) => (a === null ? 0 : this.#w.inStr(a)));
    try {
      return f(...ptrs);
    } finally {
      for (const p of ptrs) if (p) this.#w.freeStr(p);
    }
  }
  #json<T>(name: string, ...args: (string | null)[]): T | null {
    const s = this.#call(
      (...ptrs) => this.#w.takeStr((this.#w.exports[name] as Function)(this.#engine, ...ptrs) as number),
      args,
    );
    return s === null ? null : (JSON.parse(s) as T);
  }
  #text(name: string, ...args: (string | null)[]): string | null {
    return this.#call(
      (...ptrs) => this.#w.takeStr((this.#w.exports[name] as Function)(this.#engine, ...ptrs) as number),
      args,
    );
  }
  #author(name: string, f: (exp: Function, ...ptrs: number[]) => number, args: (string | null)[]): string | null {
    const err = this.#call((...ptrs) => this.#w.takeStr(f(this.#w.exports[name] as Function, ...ptrs) as number), args);
    if (err === null) this.onAuthored();
    return err;
  }

  free(): void {
    if (this.#engine) (this.#w.exports.plumbline_engine_free as Function)(this.#engine);
    this.#engine = 0;
  }

  own(): W.WireOwnBible | null {
    const s = this.#w.takeStr((this.#w.exports.plumbline_engine_own_json as Function)(this.#engine) as number);
    return s ? (JSON.parse(s) as W.WireOwnBible) : null;
  }
  verseNote(verse: string): string | null {
    const p = this.#w.inStr(verse);
    try {
      return this.#w.takeStr((this.#w.exports.plumbline_engine_verse_note as Function)(this.#engine, p) as number);
    } finally {
      this.#w.freeStr(p);
    }
  }
  toc(): W.Toc | null {
    return this.#json("plumbline_engine_toc_json");
  }
  chapterCount(book: string): number {
    return this.#call((b) => (this.#w.exports.plumbline_engine_chapter_count as Function)(this.#engine, b) as number, [book]);
  }
  chapterVerseCount(book: string, chapter: number): number {
    return this.#call(
      (b) =>
        (this.#w.exports.plumbline_engine_chapter_verse_count as Function)(
          this.#engine,
          b,
          chapter,
        ) as number,
      [book],
    );
  }
  verse(refKey: string): W.WireVerse | null {
    return this.#json("plumbline_engine_verse_json", refKey);
  }
  token(refKey: string, tokenIndex: number): W.WireToken | null {
    const s = this.#call(
      (r) => this.#w.takeStr((this.#w.exports.plumbline_engine_token_json as Function)(this.#engine, r, tokenIndex) as number),
      [refKey],
    );
    return s === null ? null : JSON.parse(s);
  }

  layoutChapter(book: string, chapter: number, cfg: LayoutCfg, rows?: LayoutRows): DisplayList | null {
    const CFG_BYTES = 36;
    const cfgPtr = (this.#w.exports.plumbline_web_alloc as Function)(CFG_BYTES) as number;
    const dv = new DataView(this.#w.exports.memory.buffer);
    [cfg.width, cfg.lineHeight, cfg.spaceWidth, cfg.verseNumGap, cfg.paraIndent, cfg.paraSpacing].forEach(
      (v, i) => dv.setFloat32(cfgPtr + i * 4, v, true),
    );
    dv.setUint32(cfgPtr + 24, cfg.versePerLine ? 1 : 0, true);
    dv.setUint32(cfgPtr + 28, cfg.verseNumbers === false ? 0 : 1, true);
    dv.setUint32(cfgPtr + 32, cfg.chapterLabel ? 1 : 0, true);
    const dl = rows
      ? this.#call(
          (b, r) =>
            (this.#w.exports.plumbline_engine_layout_rows as Function)(
              this.#engine, rows.original.handle, b, chapter, cfgPtr, r, rows.marked, this.#w.measureFnptr, 0,
              rows.greekSize, rows.romanSize,
            ) as number,
          [book, rows.rows],
        )
      : this.#call(
          (b) =>
            (this.#w.exports.plumbline_engine_layout_chapter as Function)(
              this.#engine, b, chapter, cfgPtr, this.#w.measureFnptr, 0,
            ) as number,
          [book],
        );
    (this.#w.exports.plumbline_web_free as Function)(cfgPtr, CFG_BYTES);
    return dl ? new DisplayList(this.#w, dl) : null;
  }

  strongs(code: string): W.WireStrongs | null {
    return this.#json("plumbline_engine_strongs_json", code);
  }
  strongsOccurrences(code: string): W.Occurrences | null {
    return this.#json("plumbline_engine_strongs_occurrences_json", code);
  }
  wordCodes(word: string): W.WireWordCodes | null {
    return this.#json("plumbline_engine_word_codes_json", word);
  }
  search(query: string): W.WireSearch | null {
    return this.#json("plumbline_engine_search_json", query);
  }
  threads(): W.WireThreads | null {
    return this.#json("plumbline_engine_threads_json");
  }
  tags(): W.WireTags | null {
    return this.#json("plumbline_engine_tags_json");
  }
  verseXrefs(refKey: string): W.WireXrefs | null {
    return this.#json("plumbline_engine_verse_xrefs_json", refKey);
  }
  suggestedWeaves(): W.WireSuggestedWeaves | null {
    return this.#json("plumbline_engine_suggested_weaves_json");
  }
  verseNotes(refKey: string): W.WireVerseNotes | null {
    return this.#json("plumbline_engine_verse_notes_json", refKey);
  }
  weaves(): W.WireWeaves | null {
    return this.#json("plumbline_engine_weaves_json");
  }
  linkPairs(): W.WireLinkPairs | null {
    return this.#json("plumbline_engine_link_pairs_json");
  }
  canonSegments(): W.WireCanonSegments | null {
    return this.#json("plumbline_engine_canon_segments_json");
  }

  hymnal(): W.WireHymnal | null {
    return this.#json("plumbline_engine_hymnal_json");
  }
  hymn(id: string, semis: number): W.WireHymn | null {
    const s = this.#call(
      (p) => this.#w.takeStr((this.#w.exports.plumbline_engine_hymn_json as Function)(this.#engine, p, semis) as number),
      [id],
    );
    return s === null ? null : JSON.parse(s);
  }

  hymnFavourites(): W.WireFavourites | null {
    return this.#json("plumbline_engine_hymn_favourites_json");
  }
  hymnFavouriteSet(id: string, on: boolean, now: string): string | null {
    return this.#author(
      "plumbline_engine_hymn_favourite_set",
      (f, i, n) => f(this.#engine, i, on ? 1 : 0, n),
      [id, now],
    );
  }

  prayers(today: string): W.WirePrayers | null {
    return this.#json("plumbline_engine_prayers_json", today);
  }
  prayersToday(today: string, cap: number): W.WirePrayersToday | null {
    const s = this.#call(
      (n) =>
        this.#w.takeStr(
          (this.#w.exports.plumbline_engine_prayers_today_json as Function)(this.#engine, n, cap) as number,
        ),
      [today],
    );
    return s === null ? null : JSON.parse(s);
  }
  prayerPace(today: string): W.WirePrayerPace | null {
    return this.#json("plumbline_engine_prayer_pace_json", today);
  }
  prayerAdd(title: string, kind: string, stamp: string): string | null {
    return this.#author("plumbline_engine_prayer_add", (f, ...p) => f(this.#engine, ...p), [title, kind, stamp]);
  }
  prayerEdit(id: string, title: string, kind: string, stamp: string): string | null {
    return this.#author("plumbline_engine_prayer_edit", (f, ...p) => f(this.#engine, ...p), [id, title, kind, stamp]);
  }
  prayerPrayed(id: string, day: string): string | null {
    return this.#author("plumbline_engine_prayer_prayed", (f, ...p) => f(this.#engine, ...p), [id, day]);
  }
  prayerAnswer(id: string, comment: string, day: string, stamp: string): string | null {
    return this.#author("plumbline_engine_prayer_answer", (f, ...p) => f(this.#engine, ...p), [id, comment, day, stamp]);
  }
  prayerOngoing(id: string, stamp: string): string | null {
    return this.#author("plumbline_engine_prayer_ongoing", (f, ...p) => f(this.#engine, ...p), [id, stamp]);
  }
  prayerPin(id: string, pinned: boolean, stamp: string): string | null {
    return this.#author("plumbline_engine_prayer_pin", (f, i, n) => f(this.#engine, i, pinned ? 1 : 0, n), [id, stamp]);
  }
  prayerReopen(id: string, stamp: string): string | null {
    return this.#author("plumbline_engine_prayer_reopen", (f, ...p) => f(this.#engine, ...p), [id, stamp]);
  }
  prayerDelete(id: string): string | null {
    return this.#author("plumbline_engine_prayer_delete", (f, ...p) => f(this.#engine, ...p), [id]);
  }

  setAkjvOverlay(on: boolean): void {
    (this.#w.exports.plumbline_engine_set_akjv_overlay as Function)(this.#engine, on ? 1 : 0);
  }
  akjvAvailable(): boolean {
    return !!(this.#w.exports.plumbline_engine_akjv_available as Function)(this.#engine);
  }
  akjvToken(refKey: string, tokenIndex: number): W.AkjvTokenWire | null {
    const s = this.#call(
      (r) => this.#w.takeStr((this.#w.exports.plumbline_engine_akjv_token_json as Function)(this.#engine, r, tokenIndex) as number),
      [refKey],
    );
    return s === null ? null : JSON.parse(s);
  }

  gloss(code: string): string | null {
    return this.#text("plumbline_engine_gloss", code);
  }
  warmIndexes(): string | null {
    return this.#text("plumbline_engine_warm_indexes");
  }
  warmStep(step: number): boolean {
    return ((this.#w.exports.plumbline_engine_warm_step as Function)(this.#engine, step) as number) === 1;
  }
  deferBuilds(on: boolean): void {
    (this.#w.exports.plumbline_engine_defer_builds as Function)(this.#engine, on ? 1 : 0);
  }

  loadCoreData(): string | null {
    return this.#text("plumbline_engine_load_core_data");
  }

  chordMap(): W.WireChordMap | null {
    return this.#json("plumbline_engine_chord_map_json");
  }
  constellation(page: number, pins: number[]): W.WireConstellation | null {
    const s = this.#call(
      (p) => this.#w.takeStr((this.#w.exports.plumbline_engine_constellation_json as Function)(this.#engine, page, p) as number),
      [JSON.stringify(pins)],
    );
    return s === null ? null : JSON.parse(s);
  }

  wordStudyBlocks(refKey: string, tokenIndex: number): W.WirePanel | null {
    const s = this.#call(
      (r) =>
        this.#w.takeStr(
          (this.#w.exports.plumbline_engine_word_study_blocks_json as Function)(this.#engine, r, tokenIndex) as number,
        ),
      [refKey],
    );
    return s === null ? null : JSON.parse(s);
  }
  wordUsageBlocks(
    word: string,
    code: string,
    refKey: string,
    tokenIndex: number,
    scope: string,
    page: number,
    family = false,
    books = false,
    allCodes = false,
  ): W.WirePanel | null {
    const s = this.#call(
      (w, c, r, sc) =>
        this.#w.takeStr(
          (this.#w.exports.plumbline_engine_word_usage_blocks_json as Function)(
            this.#engine,
            w,
            c,
            r,
            tokenIndex,
            sc,
            page,
            (family ? 1 : 0) | (books ? 2 : 0) | (allCodes ? 4 : 0),
          ) as number,
        ),
      [word, code, refKey, scope],
    );
    return s === null ? null : JSON.parse(s);
  }
  codeStudyBlocks(code: string): W.WirePanel | null {
    const s = this.#call(
      (c) => this.#w.takeStr((this.#w.exports.plumbline_engine_code_study_blocks_json as Function)(this.#engine, c) as number),
      [code],
    );
    return s === null ? null : JSON.parse(s);
  }
  concordanceBlocks(code: string): W.WirePanel | null {
    return this.#json("plumbline_engine_concordance_blocks_json", code);
  }
  threadsBlocks(): W.WirePanel | null {
    return this.#json("plumbline_engine_threads_blocks_json");
  }
  threadBlocks(index: number, edit?: boolean): W.WirePanel | null {
    const s = this.#w.takeStr(
      (this.#w.exports.plumbline_engine_thread_blocks2_json as Function)(this.#engine, index, edit ? 1 : 0) as number,
    );
    return s === null ? null : JSON.parse(s);
  }
  aboutBlocks(): W.WirePanel | null {
    return this.#json("plumbline_panel_about_blocks_json");
  }
  tagsBlocks(): W.WirePanel | null {
    return this.#json("plumbline_engine_tags_blocks_json");
  }
  tagBlocks(index: number): W.WirePanel | null {
    const s = this.#w.takeStr((this.#w.exports.plumbline_engine_tag_blocks_json as Function)(this.#engine, index) as number);
    return s === null ? null : JSON.parse(s);
  }
  weavesBlocks(): W.WirePanel | null {
    return this.#json("plumbline_engine_weaves_blocks_json");
  }
  suggestedBlocks(): W.WirePanel | null {
    return this.#json("plumbline_engine_suggested_blocks_json");
  }
  compareBlocks(index: number): W.WirePanel | null {
    const s = this.#w.takeStr(
      (this.#w.exports.plumbline_engine_compare_blocks_json as Function)(this.#engine, index) as number,
    );
    return s === null ? null : JSON.parse(s);
  }
  searchBlocks(query: string): W.WirePanel | null {
    return this.#json("plumbline_engine_search_blocks_json", query);
  }
  searchBlocksScoped(query: string, scope: string, matching: string): W.WireSearchPanel | null {
    return this.#json("plumbline_engine_search_blocks_scoped_json", query, scope, matching);
  }

  threadAdd(name: string, refKey: string, note: string | null, added: string): string | null {
    return this.#author("plumbline_engine_thread_add", (f, ...p) => f(this.#engine, ...p), [name, refKey, note, added]);
  }
  threadRemove(name: string): string | null {
    return this.#author("plumbline_engine_thread_remove", (f, ...p) => f(this.#engine, ...p), [name]);
  }

  tagAdd(name: string, kind: string, value: string, note: string | null, added: string): string | null {
    return this.#author("plumbline_engine_tag_add", (f, ...p) => f(this.#engine, ...p), [name, kind, value, note, added]);
  }
  tagRemove(name: string, kind: string, value: string): string | null {
    return this.#author("plumbline_engine_tag_remove", (f, ...p) => f(this.#engine, ...p), [name, kind, value]);
  }
  tagDelete(name: string): string | null {
    return this.#author("plumbline_engine_tag_delete", (f, ...p) => f(this.#engine, ...p), [name]);
  }
  tagRename(from: string, to: string): string | null {
    return this.#author("plumbline_engine_tag_rename", (f, ...p) => f(this.#engine, ...p), [from, to]);
  }
  tagMerge(from: string, into: string): string | null {
    return this.#author("plumbline_engine_tag_merge", (f, ...p) => f(this.#engine, ...p), [from, into]);
  }
  tagSetCategory(name: string, category: string): string | null {
    return this.#author("plumbline_engine_tag_set_category", (f, ...p) => f(this.#engine, ...p), [name, category]);
  }
  weaveAddLink(name: string, aRef: string, bRef: string, added: string): string | null {
    return this.#author("plumbline_engine_weave_add_link", (f, ...p) => f(this.#engine, ...p), [name, aRef, bRef, added]);
  }
  weaveAddLinkSpans(
    name: string, aRef: string, bRef: string,
    aLo: number, aHi: number, bLo: number, bHi: number, added: string,
  ): string | null {
    return this.#author(
      "plumbline_engine_weave_add_link_spans",
      (f, n, a, b, ad) => f(this.#engine, n, a, b, aLo, aHi, bLo, bHi, ad),
      [name, aRef, bRef, added],
    );
  }
  weaveFromTag(tagName: string, refsJson: string | null, weaveName: string | null, added: string): string | null {
    return this.#author("plumbline_engine_weave_from_tag", (f, ...p) => f(this.#engine, ...p), [
      tagName,
      refsJson,
      weaveName,
      added,
    ]);
  }
  weaveApprove(index: number): string | null {
    const err = this.#w.takeStr((this.#w.exports.plumbline_engine_weave_approve as Function)(this.#engine, index) as number);
    if (err === null) this.onAuthored();
    return err;
  }
  weaveReject(index: number): string | null {
    const err = this.#w.takeStr((this.#w.exports.plumbline_engine_weave_reject as Function)(this.#engine, index) as number);
    if (err === null) this.onAuthored();
    return err;
  }
  weaveDelete(index: number): string | null {
    const err = this.#w.takeStr((this.#w.exports.plumbline_engine_weave_delete as Function)(this.#engine, index) as number);
    if (err === null) this.onAuthored();
    return err;
  }
  threadSetNotes(name: string, notes: string): string | null {
    return this.#author("plumbline_engine_thread_set_notes", (f, ...p) => f(this.#engine, ...p), [name, notes]);
  }
  threadSetOpening(name: string, opening: string): string | null {
    return this.#author("plumbline_engine_thread_set_opening", (f, ...p) => f(this.#engine, ...p), [name, opening]);
  }
  threadSetClosing(name: string, closing: string): string | null {
    return this.#author("plumbline_engine_thread_set_closing", (f, ...p) => f(this.#engine, ...p), [name, closing]);
  }
  threadCreate(name: string, outlineJson: string, created: string): string | null {
    return this.#author("plumbline_engine_thread_create", (f, ...p) => f(this.#engine, ...p), [name, outlineJson, created]);
  }
  threadSetOutline(name: string, outlineJson: string): string | null {
    return this.#author("plumbline_engine_thread_set_outline", (f, ...p) => f(this.#engine, ...p), [name, outlineJson]);
  }
  threadAddRange(name: string, refKey: string, endVerse: number, note: string | null, added: string): string | null {
    return this.#author(
      "plumbline_engine_thread_add_range",
      (f, n, r, no, a) => f(this.#engine, n, r, endVerse, no, a),
      [name, refKey, note, added],
    );
  }
  passageQuery(text: string): W.WirePassageQuery | null {
    return this.#json("plumbline_engine_passage_query_json", text);
  }
  threadEntryRemove(name: string, index: number): string | null {
    return this.#author("plumbline_engine_thread_entry_remove", (f, n) => f(this.#engine, n, index), [name]);
  }
  threadEntryMove(name: string, from: number, to: number): string | null {
    return this.#author("plumbline_engine_thread_entry_move", (f, n) => f(this.#engine, n, from, to), [name]);
  }
  threadEntrySetNote(name: string, index: number, note: string): string | null {
    return this.#author(
      "plumbline_engine_thread_entry_set_note",
      (f, n, no) => f(this.#engine, n, index, no),
      [name, note],
    );
  }
  weaveSetNotes(name: string, notes: string): string | null {
    return this.#author("plumbline_engine_weave_set_notes", (f, ...p) => f(this.#engine, ...p), [name, notes]);
  }
  userNoteAdd(refKey: string, text: string, stamp: string): string | null {
    return this.#author("plumbline_engine_user_note_add", (f, ...p) => f(this.#engine, ...p), [refKey, text, stamp]);
  }
  userNoteEdit(id: string, text: string, stamp: string): string | null {
    return this.#author("plumbline_engine_user_note_edit", (f, ...p) => f(this.#engine, ...p), [id, text, stamp]);
  }
  userNoteDelete(id: string): string | null {
    return this.#author("plumbline_engine_user_note_delete", (f, ...p) => f(this.#engine, ...p), [id]);
  }

  copyText(refKey: string, kind: string): string | null {
    return this.#text("plumbline_engine_copy_text", refKey, kind);
  }
  copyRangeText(startRef: string, throughRef: string, kind: string): string | null {
    return this.#text("plumbline_engine_copy_range_text", startRef, throughRef, kind);
  }
  copyRowsText(
    original: StudyEngine | undefined,
    startRef: string,
    throughRef: string | null,
    kind: string,
    rows: string,
  ): string | null {
    return this.#call(
      (from, through, k, r) =>
        this.#w.takeStr(
          (this.#w.exports.plumbline_engine_copy_rows_text as Function)(
            this.#engine, original?.handle ?? 0, from, through, k, r,
          ) as number,
        ),
      [startRef, throughRef, kind, rows],
    );
  }
  userNote(id: string): W.WireUserNote | null {
    return this.#json("plumbline_engine_user_note_json", id);
  }
  userNotes(): W.WireUserNotes | null {
    return this.#json("plumbline_engine_user_notes_json");
  }

  memoryAdd(verseRef: string, now: string): string | null {
    return this.#author("plumbline_engine_memory_add", (f, ...p) => f(this.#engine, ...p), [verseRef, now]);
  }
  memoryAddPassage(startRef: string, throughRef: string, now: string): string | null {
    return this.#author("plumbline_engine_memory_add_passage", (f, ...p) => f(this.#engine, ...p), [
      startRef,
      throughRef,
      now,
    ]);
  }
  memoryGrade(verseRef: string, grade: Grade, now: string): string | null {
    return this.#author("plumbline_engine_memory_grade", (f, ...p) => f(this.#engine, ...p), [verseRef, grade, now]);
  }
  memoryRemove(verseRef: string): string | null {
    return this.#author("plumbline_engine_memory_remove", (f, ...p) => f(this.#engine, ...p), [verseRef]);
  }
  memoryCard(verseRef: string): W.WireMemoryCard | null {
    return this.#json("plumbline_engine_memory_card_json", verseRef);
  }
  memoryDue(now: string): W.WireMemoryDue | null {
    return this.#json("plumbline_engine_memory_due_json", now);
  }
  memoryToday(now: string, cap: number): W.WireMemoryToday | null {
    const s = this.#call(
      (n) =>
        this.#w.takeStr(
          (this.#w.exports.plumbline_engine_memory_today_json as Function)(this.#engine, n, cap) as number,
        ),
      [now],
    );
    return s === null ? null : JSON.parse(s);
  }
  memoryPace(now: string): W.WireMemoryPace | null {
    return this.#json("plumbline_engine_memory_pace_json", now);
  }
  activity(today: string): W.WireActivity | null {
    return this.#json("plumbline_engine_activity_json", today);
  }
  memoryCoverage(now: string): W.WireMemoryCoverage | null {
    return this.#json("plumbline_engine_memory_coverage_json", now);
  }
  memoryActivity(): W.WireMemoryActivity | null {
    return this.#json("plumbline_engine_memory_activity_json");
  }
  memoryDrill(verseRef: string, level: number): W.WireMemoryDrill | null {
    const s = this.#call(
      (r) => this.#w.takeStr((this.#w.exports.plumbline_engine_memory_drill_json as Function)(this.#engine, r, level) as number),
      [verseRef],
    );
    return s === null ? null : JSON.parse(s);
  }
  memoryRun(verseRef: string, now: string): W.WireMemoryRun | null {
    return this.#json("plumbline_engine_memory_run_json", verseRef, now);
  }
  memoryNext(verseRef: string, now: string): W.WireMemoryNext | null {
    return this.#json("plumbline_engine_memory_next_json", verseRef, now);
  }
  memoryScore(verseRef: string, typed: string): W.RecallScore | null {
    return this.#json("plumbline_engine_memory_score_json", verseRef, typed);
  }

  readingBooks(now: string): W.WireReadingBooks | null {
    return this.#json("plumbline_engine_reading_books_json", now);
  }
  readingChapters(book: string, now: string): W.WireReadingChapters | null {
    return this.#json("plumbline_engine_reading_chapters_json", book, now);
  }
  readingTick(
    book: string | null,
    chapter: number,
    reached: number,
    stepSeconds: number,
    interacted: boolean,
    now: string,
    first = 0,
    throughChapter = 0,
    throughVerse = 0,
  ): W.WireReadingRecorded | null {
    const str = this.#call(
      (b, n) =>
        this.#w.takeStr(
          (this.#w.exports.plumbline_engine_reading_tick_json as Function)(
            this.#engine, b, chapter, reached, stepSeconds, interacted ? 1 : 0, n, first, throughChapter, throughVerse,
          ) as number,
        ),
      [book, now],
    );
    if (str !== null) this.onReadingWrite();
    return str === null ? null : JSON.parse(str);
  }
  readingRecord(book: string, chapter: number, reached: number, seconds: number, now: string): W.WireReadingRecorded | null {
    const str = this.#call(
      (b, n) =>
        this.#w.takeStr(
          (this.#w.exports.plumbline_engine_reading_record_json as Function)(
            this.#engine, b, chapter, reached, seconds, n,
          ) as number,
        ),
      [book, now],
    );
    if (str !== null) this.onReadingWrite();
    return str === null ? null : JSON.parse(str);
  }
  readingMarkRead(book: string, chapter: number, date: string): string | null {
    return this.#author(
      "plumbline_engine_reading_mark_read",
      (f, b, d) => f(this.#engine, b, chapter, d),
      [book, date],
    );
  }
  readingForget(book: string, chapter: number): string | null {
    return this.#author("plumbline_engine_reading_forget", (f, b) => f(this.#engine, b, chapter), [book]);
  }

  plans(now: string): W.WirePlans | null {
    return this.#json("plumbline_engine_plans_json", now || new Date().toISOString());
  }
  planStart(id: string, now: string): string | null {
    return this.#author("plumbline_engine_plan_start", (f, i, n) => f(this.#engine, i, n), [id, now]);
  }
  planStartCustom(spans: [string, number, number][], days: number, now: string): string | null {
    const id = this.#call(
      (sp, n) =>
        this.#w.takeStr(
          (this.#w.exports.plumbline_engine_plan_start_custom as Function)(this.#engine, sp, days, n) as number,
        ),
      [JSON.stringify(spans), now],
    );
    if (id !== null && !id.startsWith("!")) this.onAuthored();
    return id;
  }
  planStop(id: string): string | null {
    return this.#author("plumbline_engine_plan_stop", (f, i) => f(this.#engine, i), [id]);
  }
  planSetPaused(id: string, paused: boolean): string | null {
    return this.#author("plumbline_engine_plan_set_paused", (f, i) => f(this.#engine, i, paused ? 1 : 0), [id]);
  }
  planSetAppearance(id: string, icon: string | null, color: string | null): string | null {
    return this.#author(
      "plumbline_engine_plan_set_appearance",
      (f, i, ic, co) => f(this.#engine, i, ic, co),
      [id, icon, color],
    );
  }
  planSetName(id: string, name: string | null): string | null {
    return this.#author("plumbline_engine_plan_set_name", (f, i, n) => f(this.#engine, i, n), [id, name]);
  }
  planRestart(id: string, now: string): string | null {
    return this.#author("plumbline_engine_plan_restart", (f, i, n) => f(this.#engine, i, n), [id, now]);
  }
  conceptStudyStart(tag: string, now: string): string | null {
    const id = this.#text("plumbline_engine_concept_study_start", tag, now);
    if (id !== null && !id.startsWith("!")) this.onAuthored();
    return id;
  }
  conceptStudySweep(id: string, book: string, chapter: number): string | null {
    return this.#author(
      "plumbline_engine_concept_study_sweep",
      (f, i, b) => f(this.#engine, i, b, chapter),
      [id, book],
    );
  }

  shareOptions(lang: string, uiLang: string): W.WireShareOptions | null {
    return this.#json("plumbline_engine_share_options_json", lang || "en", uiLang || lang || "en");
  }

  devotionals(lang: string, today: string): W.WireDevotionals | null {
    return this.#json("plumbline_engine_devotionals_json", lang || "en", today || localDay());
  }
  devotionalDay(id: string, day: number, lang: string): W.WireDevotionalToday | null {
    const raw = this.#call(
      (i, l) =>
        this.#w.takeStr(
          (this.#w.exports.plumbline_engine_devotional_day_json as Function)(this.#engine, i, day, l) as number,
        ),
      [id, lang || "en"],
    );
    return raw === null ? null : JSON.parse(raw);
  }
  devotionalStart(id: string, now: string): string | null {
    return this.#author("plumbline_engine_devotional_start", (f, i, n) => f(this.#engine, i, n), [id, now]);
  }
  devotionalStop(id: string): string | null {
    return this.#author("plumbline_engine_devotional_stop", (f, i) => f(this.#engine, i), [id]);
  }
  devotionalDone(id: string, day: number, today: string): string | null {
    return this.#author(
      "plumbline_engine_devotional_done",
      (f, i, t) => f(this.#engine, i, day, t),
      [id, today || localDay()],
    );
  }
  devotionalSetPaused(id: string, paused: boolean): string | null {
    return this.#author("plumbline_engine_devotional_set_paused", (f, i) => f(this.#engine, i, paused ? 1 : 0), [id]);
  }
}

export function routeLink(w: WasmEngine, uri: string): W.WirePanelLink | null {
  const p = w.inStr(uri);
  const s = w.takeStr((w.exports.plumbline_route_link_json as Function)(p) as number);
  w.freeStr(p);
  return s === null ? null : JSON.parse(s);
}

export function configLoad(w: WasmEngine): W.WireConfigState | null {
  const s = w.takeStr((w.exports.plumbline_config_load_json as Function)() as number);
  return s === null ? null : JSON.parse(s);
}

export function configSave(w: WasmEngine, config: unknown): string | null {
  const p = w.inStr(JSON.stringify(config));
  const err = w.takeStr((w.exports.plumbline_config_save_json as Function)(p) as number);
  w.freeStr(p);
  return err;
}

export function shareLink(
  w: WasmEngine,
  request: {
    base?: string;
    church?: { name: string; info: string; url: string };
    at?: string;
    lang?: string;
    thread?: string;
    devotional?: string;
    path?: string;
  },
): W.WireShare | null {
  const p = w.inStr(JSON.stringify(request));
  const s = w.takeStr((w.exports.plumbline_share_url_json as Function)(p) as number);
  w.freeStr(p);
  return s === null ? null : JSON.parse(s);
}

export function readingSpec(w: WasmEngine): W.Spec | null {
  const s = w.takeStr((w.exports.plumbline_reading_spec_json as Function)() as number);
  return s === null ? null : JSON.parse(s);
}

export function i18nCatalog(w: WasmEngine, chosen: string, device: string): W.WireCatalog | null {
  const a = w.inStr(chosen);
  const b = w.inStr(device);
  const s = w.takeStr((w.exports.plumbline_i18n_catalog_json as Function)(a, b) as number);
  w.freeStr(a);
  w.freeStr(b);
  return s === null ? null : JSON.parse(s);
}

export function i18nSetLanguage(w: WasmEngine, chosen: string, device: string): string {
  const a = w.inStr(chosen);
  const b = w.inStr(device);
  const s = w.takeStr((w.exports.plumbline_i18n_set_language as Function)(a, b) as number);
  w.freeStr(a);
  w.freeStr(b);
  return s ?? "en";
}

export function themePalette(w: WasmEngine, theme: string): W.Palette | null {
  const p = w.inStr(theme);
  const s = w.takeStr((w.exports.plumbline_theme_palette_json as Function)(p) as number);
  w.freeStr(p);
  return s === null ? null : JSON.parse(s);
}

export function sessionSlot(w: WasmEngine, date: string, hour: number): string {
  const p = w.inStr(date);
  const s = w.takeStr((w.exports.plumbline_session_slot as Function)(p, hour) as number);
  w.freeStr(p);
  return s ?? "other";
}

export function sessionSlotAt(w: WasmEngine, date: string, minute: number, sundayService: number): string {
  const p = w.inStr(date);
  const s = w.takeStr((w.exports.plumbline_session_slot_at as Function)(p, minute, sundayService) as number);
  w.freeStr(p);
  return s ?? "other";
}

export function guideBlocks(w: WasmEngine, rows: string): W.WirePanel | null {
  const p = w.inStr(rows);
  const s = w.takeStr((w.exports.plumbline_panel_guide_blocks_json as Function)(p) as number);
  w.freeStr(p);
  return s === null ? null : JSON.parse(s);
}

export function engineVersion(w: WasmEngine): string {
  return w.takeStr((w.exports.plumbline_version as Function)() as number) ?? "?";
}

type Methods = {
  [K in keyof StudyEngine as StudyEngine[K] extends (...args: never[]) => unknown ? K : never]: StudyEngine[K];
};
export type EngineMethod = keyof Methods & string;
export type EngineArgs<K extends EngineMethod> = Methods[K] extends (...args: infer A) => unknown ? A : never;
export type EngineAnswer<K extends EngineMethod> = Methods[K] extends (...args: never[]) => infer R ? R : never;
