import type { StudyEngine } from "./StudyEngine";

export const STARTER_OFF_KEY = "plumbline:starter";
export const NEW_HOME_ONLY: readonly string[] = ["prayers/"];

type Starter = (e: StudyEngine, now: string) => string | null;

const STARTERS: readonly Starter[] = [
  (e, now) => e.planStart("bible-365", now),
  (e, now) => e.memoryAdd("John 3:16", now),
];

export function startNewHome(e: StudyEngine, now: string): void {
  for (const start of STARTERS) start(e, now);
}

export function startersWanted(): boolean {
  try {
    return localStorage.getItem(STARTER_OFF_KEY) !== "off";
  } catch {
    return true;
  }
}
