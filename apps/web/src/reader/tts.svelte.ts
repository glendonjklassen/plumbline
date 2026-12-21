let speaking = $state<{ passage: string } | null>(null);

export function ttsSpeaking(): { passage: string } | null {
  return speaking;
}

export function ttsSupported(): boolean {
  return typeof window !== "undefined" && "speechSynthesis" in window;
}

export function ttsStop(): void {
  speaking = null;
  try {
    window.speechSynthesis.cancel();
  } catch {
  }
}

export function ttsSpeak(passage: string, verses: string[], lang: string): void {
  if (!ttsSupported() || verses.length === 0) return;
  ttsStop();
  speaking = { passage };
  const last = verses.length - 1;
  verses.forEach((body, i) => {
    const u = new SpeechSynthesisUtterance(body);
    u.lang = lang || "en";
    if (i === last) u.onend = () => (speaking = null);
    u.onerror = () => (speaking = null);
    window.speechSynthesis.speak(u);
  });
}
