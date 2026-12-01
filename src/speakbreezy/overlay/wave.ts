// Draws the pill's voice wave on a canvas (mocks/overlay-v5.html).
import type { Voice } from "./levels";

export type WaveState = "prep" | "rec" | "stt" | "llm";

export const WAVE_WIDTH = 120;
export const WAVE_HEIGHT = 22;
/** `mic-level` is computed per 512 samples at 16kHz, so it arrives every 32–40ms. */
const SAMPLE_SECONDS = 0.036;
const STEP = 2;
const COUNT = WAVE_WIDTH / STEP + 1;

const PREP = "#5a626e";
const GRAY = [107, 116, 128];
const HEAD = "195, 202, 211";

const clamp = (v: number) => Math.min(1, Math.max(0, v));
const smoothstep = (v: number) => {
  const x = clamp(v);
  return x * x * (3 - 2 * x);
};

// Word-like blocks the wave settles into while the text is polished.
const TIDY = (() => {
  const words = [7, 4, 9, 5, 8, 3, 6, 10, 5];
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

export class VoiceWave {
  private levels = new Array<number>(COUNT).fill(0);
  private textures = new Array<number>(COUNT).fill(0);
  private sinceSample = 0;
  private interval = SAMPLE_SECONDS;
  private smoothed = 0;

  reset() {
    this.levels.fill(0);
    this.textures.fill(0);
    this.sinceSample = 0;
    this.smoothed = 0;
  }

  /** `dt`: seconds since the previous sample, to glide at the pace they arrive. */
  push(voice: Voice, dt: number) {
    this.levels.push(voice.level);
    this.levels.shift();
    this.textures.push(voice.texture);
    this.textures.shift();
    this.sinceSample = 0;
    this.interval += (Math.min(0.1, dt) - this.interval) * 0.2;
    this.smoothed +=
      (voice.level - this.smoothed) *
      (voice.level > this.smoothed ? 0.55 : 0.2);
  }

  /** Advances the glide between samples so 32ms steps don't read as jumps. */
  tick(dt: number) {
    this.sinceSample += dt;
  }

  draw(ctx: CanvasRenderingContext2D, o: DrawOptions) {
    const mid = WAVE_HEIGHT / 2;
    const maxA = WAVE_HEIGHT / 2 - 1;
    ctx.clearRect(0, 0, WAVE_WIDTH, WAVE_HEIGHT);

    if (o.state === "prep") {
      const reveal = o.reducedMotion ? 1 : smoothstep(o.stateSeconds / 0.25);
      const w = (WAVE_WIDTH - 6) * reveal;
      ctx.fillStyle = PREP;
      ctx.fillRect(WAVE_WIDTH - 2 - w, mid - 0.6, w, 1.2);
      return;
    }

    const rgb = o.color.split(",").map(Number);
    const fill = `rgb(${GRAY.map((g, i) => Math.round(g + (rgb[i] - g) * o.live)).join(",")})`;
    const shape = (pts: [number, number][]) => {
      ctx.beginPath();
      ctx.moveTo(pts[0][0], mid);
      for (const [x, a] of pts) ctx.lineTo(x, mid - a);
      for (let i = pts.length - 1; i >= 0; i--)
        ctx.lineTo(pts[i][0], mid + pts[i][1]);
      ctx.closePath();
      ctx.fillStyle = fill;
      ctx.fill();
    };

    // Reduced motion while recording: nothing flows; a centered hump rises and falls.
    if (o.reducedMotion && o.state === "rec") {
      const pts: [number, number][] = [];
      for (let x = 2; x <= WAVE_WIDTH - 2; x += 2) {
        const d = (x - WAVE_WIDTH / 2) / (WAVE_WIDTH / 2);
        const bell = Math.exp(-d * d * 3.2) * (0.75 + 0.25 * Math.cos(x * 0.9));
        pts.push([
          x,
          Math.max(0.6, Math.pow(this.smoothed, 1.1) * maxA * bell),
        ]);
      }
      shape(pts);
      return;
    }

    const offset =
      o.state === "rec" && !o.reducedMotion
        ? Math.min(1, this.sinceSample / this.interval) * STEP
        : 0;

    // Transcribing: a bright head reads left to right; what it passed thins,
    // and comes back on the next pass. It moves even when the wave is flat.
    let head: number | null = null;
    let restoring = false;
    if (o.state === "stt" && !o.reducedMotion) {
      const phase = (o.stateSeconds / 2.4) % 2;
      head = (phase % 1) * (WAVE_WIDTH + 36) - 18;
      restoring = phase >= 1;
    }
    const slowPulse =
      o.state === "llm" || (o.state === "stt" && o.reducedMotion)
        ? 0.74 + 0.26 * Math.sin((o.stateSeconds * Math.PI * 2) / 2.4)
        : 1;

    const pts: [number, number][] = [];
    for (let i = 0; i < COUNT; i++) {
      const x = WAVE_WIDTH - 2 - (COUNT - 1 - i) * STEP - offset;
      if (x < 0) continue;
      let a = Math.pow(this.levels[i], 1.1) * (0.62 + 0.38 * this.textures[i]);
      a += (TIDY[i] - a) * o.tidy;
      if (head !== null) {
        const passed = smoothstep((head - x) / 18 + 0.5);
        a *= restoring ? 0.3 + 0.7 * passed : 1 - 0.7 * passed;
      }
      // Only the oldest end tapers; the newest sample keeps its full height.
      pts.push([x, Math.max(0.6, a * maxA) * smoothstep(x / 22)]);
    }
    pts.push([WAVE_WIDTH, 0.6]);
    ctx.globalAlpha = slowPulse;
    shape(pts);
    ctx.globalAlpha = 1;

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
