// Turns the `mic-level` buckets into the pill's voice level (mocks/overlay-v5.html).
// Rust sends each bucket's dB linearly over [LEVEL_DB_FLOOR, 0]
// (src-tauri/src/speakbreezy/overlay.rs).

export const LEVEL_DB_FLOOR = -120;

export const decodeDb = (level: number) => LEVEL_DB_FLOOR * (1 - level);

/** Upstream's bar height (-68..-30 dB, gain 1.3, curve 0.7), for the Live panel. */
export const toUpstreamLevel = (level: number) => {
  const normalized = Math.min(1, Math.max(0, (decodeDb(level) + 68) / 38));
  return Math.min(1, Math.pow(normalized * 1.3, 0.7));
};

export interface Voice {
  /** 0 (room noise or silence) to 1 (the loudest of the last few seconds). */
  level: number;
  /** How much of it is in the high buckets, 0 to 1; gives the wave its grain. */
  texture: number;
}

export interface VoiceTracker {
  (levels: ArrayLike<number>, dt: number): Voice;
  /** Starts a recording: the room is found again, the speech range is kept. */
  begin(): void;
}

const BUCKETS = 16;
const MIN_GATE_DB = 4;
const MIN_RANGE_DB = 8;
// The first half second learns the room fast.
const SETTLE_SECONDS = 0.5;

const approach = (dt: number, tau: number) => 1 - Math.exp(-dt / tau);

/**
 * Tracks each bucket's room noise (its mean and how much it wobbles) and the
 * recent speech range, so a quiet built-in mic still moves the wave while a
 * noisy room, or a low bucket that is a single FFT bin, stays flat.
 */
export function createVoiceTracker(): VoiceTracker {
  const floor = new Float32Array(BUCKETS);
  // Starts wide (a one-bin bucket wobbles ~5 dB) and narrows as it learns.
  const wobble = new Float32Array(BUCKETS).fill(3);
  const smooth = new Float32Array(BUCKETS);
  // Seconds since each bucket's first real value; negative until then.
  const age = new Float32Array(BUCKETS).fill(-1);
  let range = MIN_RANGE_DB;

  const track = ((levels: ArrayLike<number>, dt: number): Voice => {
    const count = Math.min(BUCKETS, levels.length);
    if (count === 0) return { level: 0, texture: 0 };
    const above = new Float32Array(BUCKETS);
    let peak = 0;
    for (let i = 0; i < count; i++) {
      // A mic opens with chunks of pure zeros, some buckets longer than others;
      // a bucket's room starts at its first real value.
      if (levels[i] <= 0.001) continue;
      const db = decodeDb(levels[i]);
      if (age[i] < 0) {
        age[i] = 0;
        floor[i] = db;
        smooth[i] = 0;
      }
      const settling = age[i] < SETTLE_SECONDS;
      age[i] += dt;
      const d = db - floor[i];
      if (d < 6 + 2.5 * wobble[i]) {
        // Room noise: follow its mean both ways, and learn how much it wobbles.
        const k = approach(dt, settling ? 0.15 : 1);
        floor[i] += d * k;
        wobble[i] += (Math.abs(d) - wobble[i]) * k;
      } else {
        // Sounds like speech: creep up only, in case the room got louder.
        floor[i] += d * approach(dt, 30);
      }
      above[i] = Math.max(
        0,
        db - floor[i] - Math.max(MIN_GATE_DB, 2.5 * wobble[i]),
      );
      if (above[i] > peak) peak = above[i];
    }
    range += (peak - range) * approach(dt, peak > range ? 0.04 : 3.5);
    const scale = Math.max(range, MIN_RANGE_DB);

    let sum = 0;
    let loudest = 0;
    let high = 0;
    for (let i = 0; i < count; i++) {
      const v = Math.min(1, above[i] / scale);
      // Quick both ways, so syllables keep crisp edges instead of round lumps.
      smooth[i] += (v - smooth[i]) * approach(dt, v > smooth[i] ? 0.015 : 0.03);
      sum += smooth[i];
      if (smooth[i] > loudest) loudest = smooth[i];
      if (i >= 8 && smooth[i] > high) high = smooth[i];
    }
    return {
      level: Math.min(1, 0.5 * loudest + (0.8 * sum) / count),
      texture: loudest > 0.02 ? high / loudest : 0,
    };
  }) as VoiceTracker;

  track.begin = () => {
    age.fill(-1);
  };
  return track;
}
