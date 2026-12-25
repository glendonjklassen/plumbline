const TIMES = 2;
let shown = 0;

export function takeTapAgainHint(): boolean {
  if (shown >= TIMES) return false;
  shown += 1;
  return true;
}
