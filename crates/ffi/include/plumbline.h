#pragma once

#include <stdarg.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>

#define PLUMBLINE_FLAG_ADDED 1

#define PLUMBLINE_FLAG_DIVINE 2

#define PLUMBLINE_FLAG_TITLE 4

#define PLUMBLINE_FLAG_PARA 8

#define PLUMBLINE_FLAG_RERENDERED 16

#define OCCURRENCE_CAP 500

#define PLUMBLINE_WIRE_VERSION 2

#define PLUMBLINE_BACKUP_ENTROPY_LEN 48

#define PLUMBLINE_BACKUP_PHRASE_ENTROPY_LEN 8

#define MEMORY_OPENING_WORDS 8

#define MEMORY_OPENING_CHARS 60

typedef struct PlumblineDisplayList PlumblineDisplayList;

typedef struct PlumblineEngine PlumblineEngine;

typedef struct PlumblineLayoutConfig {
  float width;
  float line_height;
  float space_width;
  float verse_num_gap;
  float para_indent;
  float para_spacing;
  uint32_t verse_break;
  uint32_t verse_numbers;
  uint32_t chapter_label;
} PlumblineLayoutConfig;

typedef float (*PlumblineMeasureFn)(void *ctx, const char *text);

char *plumbline_version(void);

void plumbline_string_free(char *ptr);

struct PlumblineEngine *plumbline_engine_open(const char *home, char **out_err);

struct PlumblineEngine *plumbline_engine_open_lang(const char *home,
                                                   const char *lang,
                                                   char **out_err);

struct PlumblineEngine *plumbline_engine_open_original(const char *home,
                                                       const char *code,
                                                       char **out_err);

struct PlumblineEngine *plumbline_engine_open_from_bytes(const uint8_t *kjv_ptr,
                                                         size_t kjv_len,
                                                         const uint8_t *strongs_ptr,
                                                         size_t strongs_len,
                                                         char **out_err);

void plumbline_engine_free(struct PlumblineEngine *engine);

char *plumbline_engine_toc_json(const struct PlumblineEngine *engine);

uint32_t plumbline_engine_chapter_count(const struct PlumblineEngine *engine, const char *book);

uint32_t plumbline_engine_chapter_verse_count(const struct PlumblineEngine *engine,
                                              const char *book,
                                              uint32_t chapter);

char *plumbline_engine_verse_json(const struct PlumblineEngine *engine, const char *ref_key);

char *plumbline_engine_token_json(const struct PlumblineEngine *engine,
                                  const char *ref_key,
                                  uint32_t token_index);

void plumbline_engine_set_akjv_overlay(const struct PlumblineEngine *engine, bool on);

bool plumbline_engine_akjv_available(const struct PlumblineEngine *engine);

char *plumbline_engine_akjv_token_json(const struct PlumblineEngine *engine,
                                       const char *ref_key,
                                       uint32_t token_index);

struct PlumblineDisplayList *plumbline_engine_layout_chapter(const struct PlumblineEngine *engine,
                                                             const char *book,
                                                             uint32_t chapter,
                                                             struct PlumblineLayoutConfig cfg,
                                                             PlumblineMeasureFn measure,
                                                             void *measure_ctx);

struct PlumblineDisplayList *plumbline_engine_layout_rows(const struct PlumblineEngine *engine,
                                                          const struct PlumblineEngine *original,
                                                          const char *book,
                                                          uint32_t chapter,
                                                          struct PlumblineLayoutConfig cfg,
                                                          const char *rows,
                                                          uint32_t marked_verse,
                                                          PlumblineMeasureFn measure,
                                                          void *measure_ctx,
                                                          uint32_t greek_percent,
                                                          uint32_t roman_percent);

char *plumbline_layout_to_json(const struct PlumblineDisplayList *dl);

float plumbline_layout_height(const struct PlumblineDisplayList *dl);

float plumbline_layout_width(const struct PlumblineDisplayList *dl);

uint32_t plumbline_layout_item_count(const struct PlumblineDisplayList *dl);

char *plumbline_layout_hit_test_json(const struct PlumblineDisplayList *dl, float x, float y);

void plumbline_layout_free(struct PlumblineDisplayList *dl);

char *plumbline_engine_strongs_json(const struct PlumblineEngine *engine, const char *code);

char *plumbline_engine_strongs_occurrences_json(const struct PlumblineEngine *engine,
                                                const char *code);

char *plumbline_engine_word_codes_json(const struct PlumblineEngine *engine, const char *word);

char *plumbline_engine_search_json(const struct PlumblineEngine *engine, const char *query);

char *plumbline_engine_search_scoped_json(const struct PlumblineEngine *engine,
                                          const char *query,
                                          const char *scope,
                                          const char *matching);

char *plumbline_engine_threads_json(const struct PlumblineEngine *engine);

char *plumbline_engine_tags_json(const struct PlumblineEngine *engine);

char *plumbline_engine_verse_xrefs_json(const struct PlumblineEngine *engine, const char *ref_key);

char *plumbline_engine_suggested_weaves_json(const struct PlumblineEngine *engine);

char *plumbline_engine_thread_add(struct PlumblineEngine *engine,
                                  const char *name,
                                  const char *ref_key,
                                  const char *note,
                                  const char *added);

char *plumbline_engine_thread_add_range(struct PlumblineEngine *engine,
                                        const char *name,
                                        const char *ref_key,
                                        uint32_t end_verse,
                                        const char *note,
                                        const char *added);

char *plumbline_engine_thread_create(struct PlumblineEngine *engine,
                                     const char *name,
                                     const char *outline_json,
                                     const char *created);

char *plumbline_engine_thread_set_outline(struct PlumblineEngine *engine,
                                          const char *name,
                                          const char *outline_json);

char *plumbline_engine_passage_query_json(const struct PlumblineEngine *engine, const char *query);

char *plumbline_engine_thread_remove(struct PlumblineEngine *engine, const char *name);

char *plumbline_engine_tag_add(struct PlumblineEngine *engine,
                               const char *name,
                               const char *kind,
                               const char *value,
                               const char *note,
                               const char *added);

char *plumbline_engine_tag_remove(struct PlumblineEngine *engine,
                                  const char *name,
                                  const char *kind,
                                  const char *value);

char *plumbline_engine_tag_delete(struct PlumblineEngine *engine, const char *name);

char *plumbline_engine_tag_rename(struct PlumblineEngine *engine, const char *from, const char *to);

char *plumbline_engine_tag_set_category(struct PlumblineEngine *engine,
                                        const char *name,
                                        const char *category);

char *plumbline_engine_tag_merge(struct PlumblineEngine *engine,
                                 const char *from,
                                 const char *into);

char *plumbline_engine_weave_add_link(struct PlumblineEngine *engine,
                                      const char *name,
                                      const char *a_ref,
                                      const char *b_ref,
                                      const char *added);

char *plumbline_engine_weave_from_tag(struct PlumblineEngine *engine,
                                      const char *tag_name,
                                      const char *refs_json,
                                      const char *weave_name,
                                      const char *added);

char *plumbline_engine_weave_approve(struct PlumblineEngine *engine, uint32_t index);

char *plumbline_engine_weave_reject(struct PlumblineEngine *engine, uint32_t index);

char *plumbline_engine_weave_delete(struct PlumblineEngine *engine, uint32_t index);

char *plumbline_engine_thread_set_notes(struct PlumblineEngine *engine,
                                        const char *name,
                                        const char *notes);

char *plumbline_engine_thread_set_opening(struct PlumblineEngine *engine,
                                          const char *name,
                                          const char *opening);

char *plumbline_engine_thread_set_closing(struct PlumblineEngine *engine,
                                          const char *name,
                                          const char *closing);

char *plumbline_engine_thread_entry_set_note(struct PlumblineEngine *engine,
                                             const char *name,
                                             uint32_t index,
                                             const char *note);

char *plumbline_engine_thread_entry_remove(struct PlumblineEngine *engine,
                                           const char *name,
                                           uint32_t index);

char *plumbline_engine_thread_entry_move(struct PlumblineEngine *engine,
                                         const char *name,
                                         uint32_t from,
                                         uint32_t to);

char *plumbline_engine_weave_set_notes(struct PlumblineEngine *engine,
                                       const char *name,
                                       const char *notes);

char *plumbline_engine_verse_notes_json(const struct PlumblineEngine *engine, const char *ref_key);

char *plumbline_engine_weaves_json(const struct PlumblineEngine *engine);

char *plumbline_engine_link_pairs_json(const struct PlumblineEngine *engine);

char *plumbline_engine_canon_segments_json(const struct PlumblineEngine *engine);

char *plumbline_engine_hymnal_json(const struct PlumblineEngine *engine);

char *plumbline_engine_hymn_json(const struct PlumblineEngine *engine,
                                 const char *id,
                                 int32_t transpose);

char *plumbline_engine_chord_map_json(const struct PlumblineEngine *engine);

char *plumbline_engine_constellation_json(const struct PlumblineEngine *engine,
                                          uint32_t page,
                                          const char *pins_json);

char *plumbline_engine_gloss(const struct PlumblineEngine *engine, const char *code);

char *plumbline_engine_word_study_blocks_json(const struct PlumblineEngine *engine,
                                              const char *ref_key,
                                              uint32_t token_index);

char *plumbline_engine_code_study_blocks_json(const struct PlumblineEngine *engine,
                                              const char *code);

char *plumbline_engine_concordance_blocks_json(const struct PlumblineEngine *engine,
                                               const char *code);

char *plumbline_engine_threads_blocks_json(const struct PlumblineEngine *engine);

char *plumbline_engine_thread_blocks_json(const struct PlumblineEngine *engine, uint32_t index);

char *plumbline_engine_tags_blocks_json(const struct PlumblineEngine *engine);

char *plumbline_engine_tag_blocks_json(const struct PlumblineEngine *engine, uint32_t index);

char *plumbline_engine_weaves_blocks_json(const struct PlumblineEngine *engine);

char *plumbline_engine_suggested_blocks_json(const struct PlumblineEngine *engine);

char *plumbline_engine_compare_blocks_json(const struct PlumblineEngine *engine, uint32_t index);

char *plumbline_engine_search_blocks_json(const struct PlumblineEngine *engine, const char *query);

char *plumbline_engine_search_blocks_scoped_json(const struct PlumblineEngine *engine,
                                                 const char *query,
                                                 const char *scope,
                                                 const char *matching);

char *plumbline_engine_weave_add_link_spans(struct PlumblineEngine *engine,
                                            const char *name,
                                            const char *a_ref,
                                            const char *b_ref,
                                            int32_t a_lo,
                                            int32_t a_hi,
                                            int32_t b_lo,
                                            int32_t b_hi,
                                            const char *added);

char *plumbline_route_link_json(const char *uri);

char *plumbline_config_load_json(void);

char *plumbline_config_save_json(const char *json);

char *plumbline_engine_copy_text(const struct PlumblineEngine *engine,
                                 const char *ref_key,
                                 const char *kind);

char *plumbline_engine_copy_range_text(const struct PlumblineEngine *engine,
                                       const char *start_ref,
                                       const char *through_ref,
                                       const char *kind);

char *plumbline_engine_copy_rows_text(const struct PlumblineEngine *engine,
                                      const struct PlumblineEngine *original,
                                      const char *start_ref,
                                      const char *through_ref,
                                      const char *kind,
                                      const char *rows);

char *plumbline_theme_palette_json(const char *theme);

char *plumbline_session_slot(const char *date, uint32_t hour);

char *plumbline_session_slot_at(const char *date, uint32_t minute, int32_t sunday_service);

char *plumbline_i18n_catalog_json(const char *chosen, const char *device);

char *plumbline_i18n_set_language(const char *chosen, const char *device);

char *plumbline_engine_warm_indexes(const struct PlumblineEngine *engine);

char *plumbline_engine_load_core_data(const struct PlumblineEngine *engine);

char *plumbline_panel_guide_blocks_json(const char *rows);

char *plumbline_panel_about_blocks_json(const struct PlumblineEngine *engine);

char *plumbline_engine_activity_json(const struct PlumblineEngine *engine, const char *today);

void plumbline_bytes_free(uint8_t *ptr, size_t len);

uint8_t *plumbline_backup_encrypt(const uint8_t *data,
                                  size_t len,
                                  const char *phrase,
                                  const uint8_t *entropy,
                                  size_t entropy_len,
                                  size_t *out_len,
                                  char **out_err);

uint8_t *plumbline_backup_decrypt(const uint8_t *data,
                                  size_t len,
                                  const char *phrase,
                                  size_t *out_len,
                                  char **out_err);

char *plumbline_backup_phrase(const uint8_t *entropy, size_t entropy_len);

int32_t plumbline_backup_is_encrypted(const uint8_t *data, size_t len);

char *plumbline_backup_merge_json(const char *request);

char *plumbline_engine_devotionals_json(const struct PlumblineEngine *engine,
                                        const char *lang,
                                        const char *today);

char *plumbline_engine_devotional_day_json(const struct PlumblineEngine *engine,
                                           const char *id,
                                           uint32_t day,
                                           const char *lang);

char *plumbline_engine_devotional_start(struct PlumblineEngine *engine,
                                        const char *id,
                                        const char *now);

char *plumbline_engine_devotional_stop(struct PlumblineEngine *engine, const char *id);

char *plumbline_engine_devotional_done(struct PlumblineEngine *engine,
                                       const char *id,
                                       uint32_t day,
                                       const char *today);

char *plumbline_engine_devotional_set_paused(struct PlumblineEngine *engine,
                                             const char *id,
                                             bool paused);

char *plumbline_reading_spec_json(void);

char *plumbline_engine_reading_tick_json(struct PlumblineEngine *engine,
                                         const char *book,
                                         uint32_t chapter,
                                         uint32_t reached,
                                         float step_seconds,
                                         bool interacted,
                                         const char *now,
                                         uint32_t first,
                                         uint32_t through_chapter,
                                         uint32_t through_verse);

char *plumbline_engine_hymn_favourites_json(const struct PlumblineEngine *engine);

char *plumbline_engine_hymn_favourite_set(struct PlumblineEngine *engine,
                                          const char *id,
                                          bool on,
                                          const char *now);

char *plumbline_engine_memory_grade(struct PlumblineEngine *engine,
                                    const char *verse_ref,
                                    const char *grade,
                                    const char *now);

char *plumbline_engine_memory_add(struct PlumblineEngine *engine,
                                  const char *verse_ref,
                                  const char *now);

char *plumbline_engine_memory_add_passage(struct PlumblineEngine *engine,
                                          const char *start_ref,
                                          const char *through_ref,
                                          const char *now);

char *plumbline_engine_memory_remove(struct PlumblineEngine *engine, const char *verse_ref);

char *plumbline_engine_memory_card_json(const struct PlumblineEngine *engine,
                                        const char *verse_ref);

char *plumbline_engine_memory_due_json(const struct PlumblineEngine *engine, const char *now);

char *plumbline_engine_memory_coverage_json(const struct PlumblineEngine *engine, const char *now);

char *plumbline_engine_memory_activity_json(const struct PlumblineEngine *engine);

char *plumbline_engine_memory_drill_json(const struct PlumblineEngine *engine,
                                         const char *verse_ref,
                                         uint32_t level);

char *plumbline_engine_memory_score_json(const struct PlumblineEngine *engine,
                                         const char *verse_ref,
                                         const char *typed);

char *plumbline_engine_memory_run_json(const struct PlumblineEngine *engine,
                                       const char *verse_ref,
                                       const char *now);

char *plumbline_engine_memory_next_json(const struct PlumblineEngine *engine,
                                        const char *verse_ref,
                                        const char *now);

char *plumbline_engine_memory_pace_json(const struct PlumblineEngine *engine, const char *now);

char *plumbline_engine_memory_today_json(const struct PlumblineEngine *engine,
                                         const char *now,
                                         uint32_t cap);

char *plumbline_engine_user_notes_json(const struct PlumblineEngine *engine);

char *plumbline_engine_user_note_json(const struct PlumblineEngine *engine, const char *id);

char *plumbline_engine_user_note_add(struct PlumblineEngine *engine,
                                     const char *ref_key,
                                     const char *text,
                                     const char *stamp);

char *plumbline_engine_user_note_edit(struct PlumblineEngine *engine,
                                      const char *id,
                                      const char *text,
                                      const char *stamp);

char *plumbline_engine_user_note_delete(struct PlumblineEngine *engine, const char *id);

uint8_t *plumbline_own_import(const uint8_t *archive,
                              size_t archive_len,
                              const char *canons_json,
                              const char *maps_json,
                              size_t *out_len,
                              char **out_err);

char *plumbline_own_summary_json(const char *meta_json);

char *plumbline_engine_own_json(const struct PlumblineEngine *engine);

char *plumbline_engine_verse_note(const struct PlumblineEngine *engine, const char *verse_ref);

char *plumbline_engine_plans_json(const struct PlumblineEngine *engine, const char *now);

char *plumbline_engine_plan_start(struct PlumblineEngine *engine, const char *id, const char *now);

char *plumbline_engine_plan_start_custom(struct PlumblineEngine *engine,
                                         const char *spans,
                                         uint32_t days,
                                         const char *now);

char *plumbline_engine_concept_study_start(struct PlumblineEngine *engine,
                                           const char *tag,
                                           const char *now);

char *plumbline_engine_concept_study_sweep(struct PlumblineEngine *engine,
                                           const char *id,
                                           const char *book,
                                           uint32_t chapter);

char *plumbline_engine_plan_stop(struct PlumblineEngine *engine, const char *id);

char *plumbline_engine_plan_set_paused(struct PlumblineEngine *engine, const char *id, bool paused);

char *plumbline_engine_plan_set_appearance(struct PlumblineEngine *engine,
                                           const char *id,
                                           const char *icon,
                                           const char *color);

char *plumbline_engine_plan_set_name(struct PlumblineEngine *engine,
                                     const char *id,
                                     const char *name);

char *plumbline_engine_plan_restart(struct PlumblineEngine *engine,
                                    const char *id,
                                    const char *now);

char *plumbline_engine_prayers_json(const struct PlumblineEngine *engine, const char *today);

char *plumbline_engine_prayers_today_json(const struct PlumblineEngine *engine,
                                          const char *today,
                                          uint32_t cap);

char *plumbline_engine_prayer_pace_json(const struct PlumblineEngine *engine, const char *today);

char *plumbline_engine_prayer_add(struct PlumblineEngine *engine,
                                  const char *title,
                                  const char *kind,
                                  const char *stamp);

char *plumbline_engine_prayer_edit(struct PlumblineEngine *engine,
                                   const char *id,
                                   const char *title,
                                   const char *kind,
                                   const char *stamp);

char *plumbline_engine_prayer_prayed(struct PlumblineEngine *engine,
                                     const char *id,
                                     const char *day);

char *plumbline_engine_prayer_answer(struct PlumblineEngine *engine,
                                     const char *id,
                                     const char *comment,
                                     const char *day,
                                     const char *stamp);

char *plumbline_engine_prayer_ongoing(struct PlumblineEngine *engine,
                                      const char *id,
                                      const char *stamp);

char *plumbline_engine_prayer_pin(struct PlumblineEngine *engine,
                                  const char *id,
                                  uint32_t pinned,
                                  const char *stamp);

char *plumbline_engine_prayer_reopen(struct PlumblineEngine *engine,
                                     const char *id,
                                     const char *stamp);

char *plumbline_engine_prayer_delete(struct PlumblineEngine *engine, const char *id);

char *plumbline_engine_reading_books_json(const struct PlumblineEngine *engine, const char *now);

char *plumbline_engine_reading_chapters_json(const struct PlumblineEngine *engine,
                                             const char *book,
                                             const char *now);

char *plumbline_engine_reading_record_json(struct PlumblineEngine *engine,
                                           const char *book,
                                           uint32_t chapter,
                                           uint32_t reached,
                                           float seconds,
                                           const char *now);

char *plumbline_engine_reading_mark_read(struct PlumblineEngine *engine,
                                         const char *book,
                                         uint32_t chapter,
                                         const char *date);

char *plumbline_engine_reading_forget(struct PlumblineEngine *engine,
                                      const char *book,
                                      uint32_t chapter);

char *plumbline_share_url_json(const char *request);

char *plumbline_engine_share_options_json(const struct PlumblineEngine *engine,
                                          const char *lang,
                                          const char *ui_lang);

void plumbline_set_utc_offset_minutes(int32_t minutes);
