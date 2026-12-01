// Turns the `mic-level` buckets into the pill's voice level.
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
  /** How much the sound just changed, 0 to 1; gives neighbouring bars variety. */
  texture: number;
}

export interface VoiceTracker {
  (levels: ArrayLike<number>, dt: number): Voice;
  /** Starts a recording: the room is found again, the speech range is kept. */
  begin(): void;
}

/** How far above the room a sound must be to count as voice. */
const MARGIN_DB = 5;
const MIN_RANGE_DB = 8;
/** The room is the quietest moment of this window; speech always has gaps. */
const ROOM_WINDOW_SECONDS = 4;
/** A mic ramps up as it opens; these first moments don't show the room. */
const WARM_UP_SECONDS = 0.2;
const ROOM_RISE_SECONDS = 8;
/** A window whose sound swings less than this holds no speech. */
const STEADY_DB = 4;

const approach = (dt: number, tau: number) => 1 - Math.exp(-dt / tau);

/**
 * Finds voice in the buckets. It works on all buckets together: one bucket can
 * be a single FFT bin and wobble by several dB, but their sum barely does. The
 * room is the quietest the sound has been in the last few seconds, so speech
 * never raises it. A recording starts from the last one's room, so talking
 * from the first moment shows; a changed mic's room takes over within the window.
 */
export function createVoiceTracker(): VoiceTracker {
  let room: { t: number; db: number }[] = [];
  let lastRoom: number | null = null;
  let held: number | null = null;
  let clock = 0;
  let warm = 0;
  let slow: number | null = null;
  let fast: number | null = null;
  let previous = 0;
  let smooth = 0;
  let range = MIN_RANGE_DB;

  const track = ((levels: ArrayLike<number>, dt: number): Voice => {
    clock += dt;
    if (levels.length === 0) return { level: 0, texture: 0 };
    // A mic opens with chunks of pure zeros, some buckets longer than others;
    // until every bucket carries sound, the room can't be read.
    let power = 0;
    for (let i = 0; i < levels.length; i++) {
      if (levels[i] <= 0.001) return { level: 0, texture: 0 };
      power += 10 ** (decodeDb(levels[i]) / 10);
    }
    const db = 10 * Math.log10(power);
    warm += dt;
    if (warm <= WARM_UP_SECONDS) return { level: 0, texture: 0 };

    slow = slow === null ? db : slow + (db - slow) * approach(dt, 0.05);
    fast =
      fast === null
        ? db
        : fast + (db - fast) * approach(dt, db > fast ? 0.01 : 0.03);
    room.push({ t: clock, db: slow });
    room = room.filter((r) => r.t > clock - ROOM_WINDOW_SECONDS);
    let quietest = Infinity;
    let loudest = -Infinity;
    for (const r of room) {
      if (r.db < quietest) quietest = r.db;
      if (r.db > loudest) loudest = r.db;
    }
    // Down at once. Up slowly while the window holds speech (it swings), so a
    // long stretch of talk without a pause doesn't become the room; quickly
    // once the window is steady, which only a louder room is.
    const steady = loudest - quietest < STEADY_DB;
    held =
      held === null || quietest < held
        ? quietest
        : held +
          (quietest - held) * approach(dt, steady ? 0.5 : ROOM_RISE_SECONDS);
    const floor = held;
    lastRoom = floor;

    const above = Math.max(0, fast - floor - MARGIN_DB);
    range += (above - range) * approach(dt, above > range ? 0.04 : 3.5);
    const v = Math.min(1, above / Math.max(range, MIN_RANGE_DB));
    // Quick both ways, so syllables keep crisp edges instead of round lumps.
    smooth += (v - smooth) * approach(dt, v > smooth ? 0.015 : 0.03);
    const texture = Math.min(1, Math.abs(fast - previous) / 6);
    previous = fast;
    return { level: smooth, texture: smooth > 0.02 ? texture : 0 };
  }) as VoiceTracker;

  track.begin = () => {
    room = lastRoom === null ? [] : [{ t: clock, db: lastRoom }];
    held = lastRoom;
    warm = 0;
    slow = null;
    fast = null;
    smooth = 0;
  };
  return track;
}
