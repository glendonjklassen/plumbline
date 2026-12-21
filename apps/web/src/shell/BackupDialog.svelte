<script lang="ts">
  import { backupReminderOff, setBackupReminderOff } from "./backupReminder";
  import { getSession } from "../state/session.svelte";
  import { modal } from "../lib/modal";
  import { zipRead, zipWrite } from "../engine/zip";
  import { isEncryptedBackup } from "../engine/backupCrypto";
  import { idbApply } from "../engine/idb";
  import { nowStamp } from "../engine/StudyEngine";
  import { plural, t } from "../lib/i18n.svelte";

  const s = getSession();

  let archive = $state<{ path: string; bytes: number } | null>(null);
  $effect(() => {
    if (!s.showBackup) return;
    fetch("archive.json", { cache: "no-cache" })
      .then((r) => (r.ok ? r.json() : null))
      .then((a) => (archive = a && typeof a.path === "string" && typeof a.bytes === "number" ? a : null))
      .catch(() => (archive = null));
  });

  const BACKUP_DIRS = ["tags/", "threads/", "weaves/", "notes/", "memory/", "reading/", "plans/", "devotionals/", "hymnal/", "prayers/", "deleted/", ".config/"];

  const LEGACY_CONFIG = ".config/pure-study/";
  const currentConfigPath = (p: string): string =>
    p.startsWith(LEGACY_CONFIG) ? ".config/plumbline/" + p.slice(LEGACY_CONFIG.length) : p;

  const RESTORE_FAILED = "plumbline:restoreFailed";
  let restoreFailed = $state<string | null>(null);
  try {
    const carried = sessionStorage.getItem(RESTORE_FAILED);
    if (carried) {
      sessionStorage.removeItem(RESTORE_FAILED);
      restoreFailed = carried;
    }
  } catch {
  }

  const PHRASE_KEY = "plumbline:backupPhrase";

  function storedPhrase(): string | null {
    try {
      return localStorage.getItem(PHRASE_KEY);
    } catch {
      return null;
    }
  }
  const canonical = (phrase: string): string => phrase.trim().split(/\s+/).map((w) => w.toLowerCase()).join(" ");

  function rememberPhrase(phrase: string): void {
    try {
      localStorage.setItem(PHRASE_KEY, canonical(phrase));
    } catch {
    }
  }

  async function ensurePhrase(): Promise<string | null> {
    const have = storedPhrase();
    if (have) return have;
    const phrase = await s.rpc.backupPhrase();
    if (!(await s.askPhrase(phrase))) return null;
    rememberPhrase(phrase);
    return phrase;
  }

  async function showPhrase(): Promise<void> {
    const phrase = storedPhrase() ?? (await s.rpc.backupPhrase());
    if (await s.askPhrase(phrase)) rememberPhrase(phrase);
  }

  async function exportZip(): Promise<{ zip: Uint8Array; n: number }> {
    const files = new Map<string, Uint8Array>(await s.rpc.exportUserData());
    files.set(
      "plumbline-backup.json",
      new TextEncoder().encode(JSON.stringify({ format: 1, app: "web", exported: nowStamp() })),
    );
    return { zip: zipWrite(files), n: files.size - 1 };
  }

  function download(bytes: Uint8Array, name: string, type: string): void {
    const blob = new Blob([bytes as unknown as BlobPart], { type });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = name;
    a.click();
    URL.revokeObjectURL(a.href);
  }

  async function handOver(
    bytes: Uint8Array,
    name: string,
    type = "application/octet-stream",
  ): Promise<"shared" | "saved" | "declined"> {
    const file = new File([bytes as unknown as BlobPart], name, { type });
    if (navigator.canShare?.({ files: [file] })) {
      try {
        await navigator.share({ files: [file], title: name });
        return "shared";
      } catch (err) {
        if (err instanceof DOMException && err.name === "AbortError") return "declined";
      }
    }
    download(bytes, name, type);
    return "saved";
  }

  async function backup(): Promise<void> {
    try {
      const phrase = await ensurePhrase();
      if (!phrase) return;
      const { zip, n } = await exportZip();
      const sealed = await s.rpc.backupSeal(zip, phrase);
      if (sealed.error) throw new Error(sealed.error.message);
      const name = `plumbline-backup-${nowStamp().slice(0, 10)}.age`;
      const how = await handOver(sealed.bytes, name);
      if (how !== "declined") {
        s.backupReminderDone();
        s.showToast(plural("settings.backedUp.one", "settings.backedUp.other", n, { name }));
      }
    } catch (err) {
      const why = err instanceof Error ? err.message : String(err);
      s.showToast(t("settings.backupFailed", { why }));
    }
  }

  async function backupPlain(): Promise<void> {
    const ok = await s.askConfirm(
      t("settings.backupPlainAsk"),
      t("settings.backupPlainBody"),
      t("settings.backupPlainVerb"),
    );
    if (!ok) return;
    const name = `plumbline-backup-${nowStamp().slice(0, 10)}.zip`;
    try {
      const { zip, n } = await exportZip();
      const how = await handOver(zip, name, "application/zip");
      if (how !== "declined") {
        s.backupReminderDone();
        s.showToast(plural("settings.backedUp.one", "settings.backedUp.other", n, { name }));
      }
    } catch (err) {
      const why = err instanceof Error ? err.message : String(err);
      s.showToast(t("settings.backupFailed", { why }));
    }
  }

  async function unseal(file: Uint8Array): Promise<Uint8Array | null> {
    let phrase = storedPhrase();
    let typed = "";
    for (;;) {
      if (phrase === null) {
        const answer = await s.askText(t("settings.phraseAsk"), typed);
        if (answer === null) return null;
        phrase = typed = answer;
      }
      const opened = await s.rpc.backupOpen(file, phrase);
      if (opened.bytes) {
        if (!storedPhrase()) rememberPhrase(phrase);
        return opened.bytes;
      }
      if (opened.error.kind !== "wrongPhrase") throw new Error(opened.error.message);
      s.showToast(t("settings.restoreWrongPhrase"));
      phrase = null;
    }
  }

  async function restore(e: Event): Promise<void> {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    let muted = false;
    try {
      let bytes: Uint8Array = new Uint8Array(await file.arrayBuffer());
      if (isEncryptedBackup(bytes)) {
        const opened = await unseal(bytes);
        if (!opened) return;
        bytes = opened;
      }
      const entries = await zipRead(bytes);
      const safe = new Map<string, Uint8Array>();
      for (const [path, bytes] of entries)
        if (BACKUP_DIRS.some((d) => path.startsWith(d)) && !path.includes(".."))
          safe.set(currentConfigPath(path), bytes);
      if (safe.size === 0) {
        s.showToast(t("settings.restoreNothing"));
        return;
      }
      const merged = await s.rpc.backupMerge([...safe]);
      muted = true;
      s.restoring = true;
      await s.rpc.freeze();
      await idbApply("user", new Map(merged.write), merged.delete);
      try {
        localStorage.removeItem("plumbline:themeChoice");
      } catch {
      }
      location.reload();
    } catch (err) {
      const why = err instanceof Error ? err.message : String(err);
      if (!muted) {
        restoreFailed = t("settings.restoreUnreadable", { why });
        return;
      }
      try {
        sessionStorage.setItem(
          RESTORE_FAILED,
          t("settings.restoreIncomplete", { why }),
        );
      } catch {
      }
      location.reload();
    }
  }

  let reminderOff = $state(backupReminderOff());
</script>

{#if s.showBackup}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="backdrop" onclick={() => (s.showBackup = false)}></div>
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-label={t("shell.backup")}
    data-surface="backup"
    use:modal={{ close: () => (s.showBackup = false) }}
  >
    <h2>{t("shell.backup")}</h2>
    <p class="label">{t("settings.data")}</p>
    <div class="actions">
      <button class="action" onclick={backup}>{t("settings.backup")}</button>
      <p class="desc-note">{t("settings.backupDesc")}</p>
      <button class="action" onclick={() => void backupPlain()}>{t("settings.backupPlain")}</button>
      <p class="desc-note">{t("settings.backupPlainDesc")}</p>
    </div>
    <hr />
    <div class="actions">
      <label class="action">
        {t("settings.restore")}
        <input type="file" accept=".zip,.age,application/zip,application/octet-stream" onchange={restore} hidden />
      </label>
      <p class="desc-note">{t("settings.restoreDesc")}</p>
      <button class="action" onclick={() => void showPhrase()}>{t("settings.phraseShow")}</button>
    </div>
    {#if archive}
      <hr />
      <div class="actions">
        <a class="action" href={archive.path} download>
          {t("settings.siteArchive", { size: String(Math.round(archive.bytes / 1e6)) })}
        </a>
      </div>
    {/if}
    <hr />
    <label class="remind">
      <span class="remind-body">
        <span>{t("backup.reminderSetting")}</span>
        <span class="desc-note">{t("backup.reminderSettingDesc")}</span>
      </span>
      <input
        type="checkbox"
        data-setting="backupReminder"
        checked={!reminderOff}
        onchange={() => {
          reminderOff = !reminderOff;
          setBackupReminderOff(reminderOff);
          s.checkBackupReminder();
        }}
      />
    </label>
    <button class="done" onclick={() => (s.showBackup = false)}>{t("settings.done")}</button>
  </div>
{/if}

{#if restoreFailed}
  <div class="err-backdrop"></div>
  <div
    class="err-dialog"
    role="alertdialog"
    aria-modal="true"
    aria-label={t("settings.restoreFailedTitle")}
    data-surface="restore-failed"
    use:modal
  >
    <h2>{t("settings.restoreFailedTitle")}</h2>
    <p class="err-body">{restoreFailed}</p>
    <button class="done" data-modal-focus onclick={() => (restoreFailed = null)}>{t("common.close")}</button>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(20, 16, 8, 0.35);
    z-index: 40;
  }
  .dialog {
    position: fixed;
    z-index: 41;
    top: 8vh;
    left: 50%;
    transform: translateX(-50%);
    width: min(440px, 94vw);
    max-height: calc(84vh - var(--bottomNavH, 0px));
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    background: var(--popupPaper, #f2eee6);
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 12px;
    padding: 18px;
    box-shadow: 0 12px 48px rgba(0, 0, 0, 0.25);
    gap: 10px;
  }
  h2 {
    font-size: calc(17px * var(--uiScale, 1));
    font-weight: 600;
  }
  .label {
    font-size: calc(12px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .remind {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    font-size: calc(14px * var(--uiScale, 1));
    cursor: pointer;
  }
  .remind-body {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .actions {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .action {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 100%;
    min-height: 44px;
    padding: 6px 12px;
    text-align: center;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 7px;
    cursor: pointer;
    font-size: calc(14px * var(--uiScale, 1));
  }
  .action + .desc-note {
    margin: -2px 2px 6px;
  }
  hr {
    border: none;
    border-top: 1px solid var(--rule, #d8cba8);
    margin: 2px 0;
  }
  .action:hover {
    border-color: var(--gold, #9e7d38);
    color: var(--gold, #9e7d38);
  }
  a.action {
    color: inherit;
    text-decoration: none;
  }
  a.action:hover {
    color: var(--gold, #9e7d38);
  }
  .desc-note {
    font-size: calc(11.5px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .done {
    align-self: flex-end;
    padding: 6px 18px;
    border: 1px solid var(--gold, #9e7d38);
    color: var(--gold, #9e7d38);
    border-radius: 7px;
  }
  .err-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(20, 16, 8, 0.4);
    z-index: 52;
  }
  .err-dialog {
    position: fixed;
    z-index: 53;
    top: 22vh;
    left: 50%;
    transform: translateX(-50%);
    width: min(400px, 92vw);
    max-height: calc(70vh - var(--bottomNavH, 0px));
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 20px 22px 14px;
    background: var(--popupPaper, #f2eee6);
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 12px;
    box-shadow: 0 16px 64px rgba(0, 0, 0, 0.32);
  }
  .err-dialog h2 {
    font-size: calc(17px * var(--uiScale, 1));
  }
  .err-body {
    font-size: calc(14.5px * var(--uiScale, 1));
    line-height: 1.5;
    color: var(--faded, #8a8276);
  }
</style>
