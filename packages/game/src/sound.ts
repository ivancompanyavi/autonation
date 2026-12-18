/**
 * Tiny synthesized sound cues (no audio files): a soft "ka-ching" when a feature ships and a short
 * fanfare when a funding round closes. Muting is a player preference kept in localStorage.
 */
const MUTE_KEY = 'autonation-muted';

let ctx: AudioContext | null = null;
let lastShip = 0;

export function isMuted(): boolean {
  return localStorage.getItem(MUTE_KEY) === '1';
}

export function setMuted(muted: boolean): void {
  localStorage.setItem(MUTE_KEY, muted ? '1' : '0');
}

function audio(): AudioContext | null {
  if (isMuted()) return null;
  try {
    ctx ??= new AudioContext();
    if (ctx.state === 'suspended') void ctx.resume();
    return ctx;
  } catch {
    return null;
  }
}

/** One soft bell note. */
function note(a: AudioContext, freq: number, at: number, length: number, volume: number): void {
  const osc = a.createOscillator();
  const gain = a.createGain();
  osc.type = 'triangle';
  osc.frequency.value = freq;
  gain.gain.setValueAtTime(0, at);
  gain.gain.linearRampToValueAtTime(volume, at + 0.01);
  gain.gain.exponentialRampToValueAtTime(0.0001, at + length);
  osc.connect(gain).connect(a.destination);
  osc.start(at);
  osc.stop(at + length + 0.05);
}

/** A feature shipped. At high game speed ships come in bursts, so cues are spaced out. */
export function playShip(): void {
  const now = performance.now();
  if (now - lastShip < 180) return;
  lastShip = now;
  const a = audio();
  if (!a) return;
  const t = a.currentTime;
  note(a, 1318.5, t, 0.12, 0.05);
  note(a, 1975.5, t + 0.06, 0.25, 0.05);
}

/** A funding round closed. */
export function playRoundClosed(): void {
  const a = audio();
  if (!a) return;
  const t = a.currentTime;
  [523.25, 659.25, 783.99, 1046.5].forEach((f, i) => note(a, f, t + i * 0.11, 0.5, 0.07));
}
