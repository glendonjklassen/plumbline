// The monthly backup reminder (2026-12-20).
//
// A reader's notes, tags and memory work live on this device and nowhere else,
// so a device that has gone a month without a backup says so, once, with the
// way to make one. The clock starts on the day this device first ran a build
// with the reminder, and starts again at every backup and every dismissal.
//
// In the shell's `localStorage`, like the backup phrase: when THIS device last
// handed a backup over is a fact about the device, and the home is what a
// backup contains, so a restore must not carry another device's answer in.

import { localDay } from "../engine/StudyEngine";

/** The day the month is counted from: the last backup, the last dismissal, or
 *  the first day the reminder ran here. A bare `YYYY-MM-DD`. */
const SINCE_KEY = "plumbline:backupSince";
/** `"1"` when the reader has turned the reminder off (the Backup dialog). */
const OFF_KEY = "plumbline:backupReminderOff";

export const BACKUP_REMINDER_DAYS = 30;

function read(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function write(key: string, value: string | null): void {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
  } catch {
    /* storage refused: the reminder just asks again next launch */
  }
}

/** Whole days from one bare date to another, by the calendar and not by
 *  elapsed hours, so a clock change cannot make a day short. */
function daysBetween(from: string, to: string): number {
  const day = (d: string) => {
    const [y, m, dd] = d.split("-").map(Number);
    return Date.UTC(y, (m || 1) - 1, dd || 1) / 86_400_000;
  };
  return Math.round(day(to) - day(from));
}

export function backupReminderOff(): boolean {
  return read(OFF_KEY) === "1";
}

export function setBackupReminderOff(off: boolean): void {
  write(OFF_KEY, off ? "1" : null);
}

/** Start the month again from today: a backup was handed over, or the reader
 *  dismissed the reminder. */
export function restartBackupClock(): void {
  write(SINCE_KEY, localDay());
}

/** Whether to remind now. The first call on a device starts the clock and
 *  answers no. An unreadable stored day starts it again too. */
export function backupReminderDue(): boolean {
  if (backupReminderOff()) return false;
  const since = read(SINCE_KEY);
  if (!since || !/^\d{4}-\d{2}-\d{2}$/.test(since)) {
    restartBackupClock();
    return false;
  }
  return daysBetween(since, localDay()) >= BACKUP_REMINDER_DAYS;
}
