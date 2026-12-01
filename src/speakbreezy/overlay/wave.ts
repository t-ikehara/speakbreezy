// Draws the pill's voice on a canvas: a row of thin bars while recording,
// lining up at one even height once the speech is being read.
import type { Voice } from "./levels";

export type WaveState = "prep" | "rec" | "stt" | "llm";

export const WAVE_WIDTH = 120;
export const WAVE_HEIGHT = 22;
/** `mic-level` is computed per 512 samples at 16kHz, so it arrives every 32–40ms. */
const SAMPLE_SECONDS = 0.036;
/** One bar per sample: 3px apart, so the row holds about 1.5 seconds. */
const STEP = 3;
const BAR_WIDTH = 1.6;
const COUNT = Math.floor(WAVE_WIDTH / STEP) + 1;
const READ_SECONDS = 1.2;

const PREP = "#5a626e";
const GRAY = [107, 116, 128];
const HEAD = "195, 202, 211";

const clamp = (v: number) => Math.min(1, Math.max(0, v));
const smoothstep = (v: number) => {
  const x = clamp(v);
  return x * x * (3 - 2 * x);
};

/**
 * A bar's height, 0 to 1. Speech gets a good height however loud it is (the
 * voice is compressed), silence stays a dot, and a faint blip only grows a
 * little, so room noise never throws up a tall bar.
 */
export const barHeight = (level: number, texture: number) =>
  (0.5 + 0.5 * Math.pow(level, 0.5)) *
  (0.85 + 0.15 * texture) *
  smoothstep((level - 0.06) / 0.14);

const LINED_HEIGHT = 0.3;
const WORD_HEIGHT = 0.42;

/**
 * The bars lined up: every bar that carried voice at one even height, and the
 * short gaps between syllables (up to two bars) filled, so a phrase reads as
 * one tidy run; silence stays a dot.
 */
export function lineUp(heights: readonly number[]) {
  const voiced = heights.map((h) => h >= 0.2);
  for (let i = 1; i < voiced.length - 1; i++) {
    if (voiced[i]) continue;
    const before = voiced[i - 1];
    const after = voiced[i + 1] || (i + 2 < voiced.length && voiced[i + 2]);
    if (before && after) voiced[i] = true;
  }
  return voiced.map((v) => (v ? LINED_HEIGHT : 0));
}

// Where the word breaks fall when the lined-up bars regroup while polishing.
const TIDY = (() => {
  const words = [5, 3, 6, 4, 5, 2, 4, 7, 3];
  const out: number[] = [];
  let word = 0;
  let left = words[0];
  let gap = 0;
  for (let i = 0; i < COUNT; i++) {
    if (gap > 0) {
      out.push(0);
      gap--;
    } else if (left === 0) {
      out.push(0);
      gap = 1;
      word++;
      left = words[word % words.length];
    } else {
      out.push(0.36);
      left--;
    }
  }
  return out;
})();

export interface DrawOptions {
  state: WaveState;
  /** The mode's color as "r, g, b". */
  color: string;
  /** 0..1, eases toward 1 while recording and back to 0 after. */
  live: number;
  /** 0..1, eases toward 1 while polishing. */
  tidy: number;
  /** Seconds in the current state. */
  stateSeconds: number;
  reducedMotion: boolean;
}

const HOLD_SECONDS = 0.12;

/**
 * Bar heights over time. Speech has short gaps between syllables and words;
 * within one, the bar stays up a little lower instead of dropping to a dot,
 * so talking reads as a continuous row of bars.
 */
export function createBarShaper() {
  let held = 0;
  let holdLeft = 0;
  const shape = (voice: Voice, dt: number) => {
    const h = barHeight(voice.level, voice.texture);
    if (h >= 0.2) {
      held = h;
      holdLeft = HOLD_SECONDS;
      return h;
    }
    holdLeft -= dt;
    return holdLeft > 0 ? Math.max(h, held * 0.8) : h;
  };
  shape.reset = () => {
    held = 0;
    holdLeft = 0;
  };
  return shape;
}

export class VoiceWave {
  private heights = new Array<number>(COUNT).fill(0);
  private shaper = createBarShaper();
  private sinceSample = 0;
  private interval = SAMPLE_SECONDS;
  private smoothed = 0;
  private offset = 0;

  reset() {
    this.heights.fill(0);
    this.shaper.reset();
    this.sinceSample = 0;
    this.offset = 0;
    this.smoothed = 0;
  }

  /** `dt`: seconds since the previous sample, to glide at the pace they arrive. */
  push(voice: Voice, dt: number) {
    const h = this.shaper(voice, dt);
    this.heights.push(h);
    this.heights.shift();
    this.sinceSample = 0;
    this.interval += (Math.min(0.1, dt) - this.interval) * 0.2;
    this.smoothed += (h - this.smoothed) * (h > this.smoothed ? 0.55 : 0.2);
  }

  /** Advances the glide between samples so the bars move smoothly. */
  tick(dt: number) {
    this.sinceSample += dt;
  }

  draw(ctx: CanvasRenderingContext2D, o: DrawOptions) {
    const mid = WAVE_HEIGHT / 2;
    const maxA = WAVE_HEIGHT / 2 - 1;
    ctx.clearRect(0, 0, WAVE_WIDTH, WAVE_HEIGHT);

    const rgb = o.color.split(",").map(Number);
    const fill =
      o.state === "prep"
        ? PREP
        : `rgb(${GRAY.map((g, i) => Math.round(g + (rgb[i] - g) * o.live)).join(",")})`;
    const xOf = (i: number, offset: number) =>
      WAVE_WIDTH - 2 - (COUNT - 1 - i) * STEP - offset;

    const bars = (
      heightOf: (i: number) => number,
      offset: number,
      alpha = 1,
    ) => {
      ctx.fillStyle = fill;
      for (let i = 0; i < COUNT; i++) {
        const x = xOf(i, offset);
        if (x < 1) continue;
        // The oldest bars fade out at the left; the newest keeps its height.
        // Silence is a faint dot, so it doesn't read as a string between words.
        const h = heightOf(i);
        ctx.globalAlpha = alpha * smoothstep(x / 18) * (h > 0.02 ? 1 : 0.45);
        const half = Math.max(1, h * maxA);
        ctx.beginPath();
        ctx.roundRect(
          x - BAR_WIDTH / 2,
          mid - half,
          BAR_WIDTH,
          half * 2,
          BAR_WIDTH / 2,
        );
        ctx.fill();
      }
      ctx.globalAlpha = 1;
    };

    if (o.state === "prep") {
      bars(() => 0, 0);
      return;
    }

    if (o.state === "rec") {
      if (o.reducedMotion) {
        // Nothing flows: a centered hump of bars rises and falls with the voice.
        bars((i) => {
          const d = (xOf(i, 0) - WAVE_WIDTH / 2) / (WAVE_WIDTH / 2);
          return (
            this.smoothed *
            Math.exp(-d * d * 3.2) *
            (0.75 + 0.25 * Math.cos(i * 1.7))
          );
        }, 0);
        return;
      }
      this.offset = Math.min(1, this.sinceSample / this.interval) * STEP;
      bars((i) => this.heights[i], this.offset);
      return;
    }
    // After recording, the bars stay where the last glide left them.
    const offset = this.offset;

    // Transcribing: a bright head reads the bars once, left to right, and the
    // bars it passed line up at one even, low height (silence stays a dot).
    // Then the head keeps gliding along them, so it moves even when nothing
    // was said. Polishing: the lined-up bars regroup into word-like blocks.
    let head: number | null = null;
    let read = 1;
    if (o.state === "stt" && !o.reducedMotion) {
      read = Math.min(1, o.stateSeconds / READ_SECONDS);
      const glide =
        read < 1 ? read : ((o.stateSeconds - READ_SECONDS) / 1.8) % 1;
      head = glide * (WAVE_WIDTH + 36) - 18;
    }
    const pulse =
      o.state === "llm" || (o.state === "stt" && o.reducedMotion)
        ? 0.74 + 0.26 * Math.sin((o.stateSeconds * Math.PI * 2) / 2.4)
        : 1;
    const readHead = read < 1 ? head : null;
    const lined = lineUp(this.heights);
    bars(
      (i) => {
        const passed =
          readHead === null
            ? 1
            : smoothstep((readHead - xOf(i, offset)) / 12 + 0.5);
        let h = this.heights[i] + (lined[i] - this.heights[i]) * passed;
        const word = lined[i] > 0 && TIDY[i] > 0 ? WORD_HEIGHT : 0;
        h += (word - h) * o.tidy;
        return h;
      },
      offset,
      pulse,
    );

    if (head !== null) {
      const from = Math.max(2, head - 16);
      const to = Math.min(WAVE_WIDTH - 2, head);
      if (to > from) {
        const g = ctx.createLinearGradient(head - 16, 0, head, 0);
        g.addColorStop(0, `rgba(${HEAD}, 0)`);
        g.addColorStop(1, `rgba(${HEAD}, 1)`);
        ctx.fillStyle = g;
        ctx.fillRect(from, mid - 0.75, to - from, 1.5);
      }
    }
  }
}
