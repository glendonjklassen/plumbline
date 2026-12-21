import { localDay } from "../engine/StudyEngine";

const SINCE_KEY = "plumbline:backupSince";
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
  }
}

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

export function restartBackupClock(): void {
  write(SINCE_KEY, localDay());
}

export function backupReminderDue(): boolean {
  if (backupReminderOff()) return false;
  const since = read(SINCE_KEY);
  if (!since || !/^\d{4}-\d{2}-\d{2}$/.test(since)) {
    restartBackupClock();
    return false;
  }
  return daysBetween(since, localDay()) >= BACKUP_REMINDER_DAYS;
}
