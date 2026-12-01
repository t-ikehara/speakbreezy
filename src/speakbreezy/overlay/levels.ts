// Turns the `mic-level` buckets into the pill's voice level (mocks/overlay-v5.html).
// Rust sends each bucket's dB linearly over [LEVEL_DB_FLOOR, 0]
// (src-tauri/src/speakbreezy/overlay.rs).

export const LEVEL_DB_FLOOR = -80;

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

const GATE_DB = 5;
const MIN_RANGE_DB = 8;

const approach = (dt: number, tau: number) => 1 - Math.exp(-dt / tau);

/**
 * Tracks each bucket's room noise and the recent speech range, so a quiet
 * built-in mic still moves the wave and a noisy room stays flat. State carries
 * over between recordings, so the next one starts with the right scale.
 */
export function createVoiceTracker() {
  const floor = new Float32Array(16);
  const smooth = new Float32Array(16);
  let started = false;
  let range = MIN_RANGE_DB;

  return (levels: ArrayLike<number>, dt: number): Voice => {
    const count = Math.min(16, levels.length);
    const above = new Float32Array(16);
    let peak = 0;
    for (let i = 0; i < count; i++) {
      const db = decodeDb(levels[i]);
      if (!started) floor[i] = db;
      if (db < floor[i]) {
        floor[i] += (db - floor[i]) * approach(dt, 0.4);
      } else {
        // Rise slowly, and much slower still while it sounds like speech.
        const nearFloor = db < floor[i] + 6;
        floor[i] +=
          (db - floor[i]) *
          approach(dt, nearFloor ? 2 : 6) *
          (nearFloor ? 1 : 0.15);
      }
      above[i] = Math.max(0, db - floor[i] - GATE_DB);
      if (above[i] > peak) peak = above[i];
    }
    started = count > 0 || started;
    range += (peak - range) * approach(dt, peak > range ? 0.04 : 3.5);
    const scale = Math.max(range, MIN_RANGE_DB);

    let sum = 0;
    let loudest = 0;
    let high = 0;
    for (let i = 0; i < count; i++) {
      const v = Math.min(1, above[i] / scale);
      smooth[i] += (v - smooth[i]) * approach(dt, v > smooth[i] ? 0.02 : 0.06);
      sum += smooth[i];
      if (smooth[i] > loudest) loudest = smooth[i];
      if (i >= 8 && smooth[i] > high) high = smooth[i];
    }
    return {
      level: count ? Math.min(1, 0.75 * loudest + (0.4 * sum) / count) : 0,
      texture: loudest > 0.02 ? high / loudest : 0,
    };
  };
}
