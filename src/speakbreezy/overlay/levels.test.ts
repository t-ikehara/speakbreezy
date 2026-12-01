import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
  createVoiceTracker,
  LEVEL_DB_FLOOR,
  toUpstreamLevel,
  type VoiceTracker,
} from "./levels";
import { createBarShaper } from "./wave";

// The visualizer's buckets (sink.rs / visualizer.rs): a 512-point FFT at 16kHz,
// 400–4000 Hz split on a squared scale, so the low buckets are one or two bins.
const BINS = Array.from({ length: 16 }, (_, b) => {
  const hz = (x: number) => 400 + 3600 * (x / 16) ** 2;
  const bin = (f: number) => Math.floor((f * 512) / 16000);
  return Math.max(1, bin(hz(b + 1)) - bin(hz(b)));
});

const encode = (db: number) =>
  Math.min(1, Math.max(0, (db - LEVEL_DB_FLOOR) / -LEVEL_DB_FLOOR));

let seed = 7;
const random = () => {
  seed = (seed * 16807) % 2147483647;
  return seed / 2147483647;
};
// A bin's power in noise follows an exponential distribution around its mean.
const binPower = (db: number) =>
  -Math.log(1 - random() * 0.999999) * 10 ** (db / 10);

/** One mic-level event: room noise, plus speech at `speechDb` if given. */
const frame = (roomDb: number, speechDb: number | null) => {
  const levels = BINS.map((bins, b) => {
    let power = 0;
    for (let k = 0; k < bins; k++) {
      power += binPower(roomDb - b * 0.4);
      if (speechDb !== null) power += binPower(speechDb - b * 0.8);
    }
    return encode(10 * Math.log10(power / bins));
  });
  // visualizer.rs smooths each bucket with its neighbours.
  return levels.map((v, i) =>
    i === 0 || i === 15
      ? v
      : v * 0.7 + levels[i - 1] * 0.15 + levels[i + 1] * 0.15,
  );
};

/**
 * Speech as it comes: syllables of 0.1–0.2 s, each a peak that fades, with
 * short gaps between some; `peakDb` is a syllable's loudest moment.
 */
const syllables = (peakDb: number) => {
  let left = 0;
  let length = 0;
  let gap = 0;
  return (dt: number): number | null => {
    if (left <= 0) {
      if (gap > 0) {
        gap -= dt;
        return null;
      }
      length = 0.1 + random() * 0.1;
      left = length;
      gap = random() < 0.3 ? 0.05 + random() * 0.05 : 0;
    }
    left -= dt;
    // Fades by up to 12 dB through the syllable.
    return peakDb - 12 * (1 - left / length);
  };
};

/** Bars the pill would draw for `seconds` of room noise, with speech if given. */
const run = (
  track: VoiceTracker,
  roomDb: number,
  speechPeakDb: number | null,
  seconds: number,
) => {
  const shape = createBarShaper();
  const voice = speechPeakDb === null ? null : syllables(speechPeakDb);
  const bars: number[] = [];
  for (let t = 0; t < seconds; ) {
    const dt = 0.032 + random() * 0.008;
    t += dt;
    const speech = voice ? voice(dt) : null;
    const v = track(frame(roomDb, speech), dt);
    bars.push(shape(v, dt));
  }
  return {
    /** How often a visible bar (over a fifth of the height) stands. */
    moving: bars.filter((h) => h > 0.2).length / bars.length,
    /** How often a bar stands at half the height or more. */
    tall: bars.filter((h) => h >= 0.5).length / bars.length,
  };
};
const zeros = new Array(16).fill(0);
const opening = (track: VoiceTracker, roomDb: number) => {
  // A mic opens with pure zeros, then the high buckets come in last.
  for (let t = 0; t < 0.3; t += 0.035) track(zeros, 0.035);
  for (let t = 0; t < 0.2; t += 0.035)
    track(
      frame(roomDb, null).map((v, i) => (i < 6 ? v : 0)),
      0.035,
    );
};

const SEEDS = [1, 7, 42, 99, 1234];
for (const s of SEEDS) {
  seed = s;
  // Rooms stay flat: a measured quiet mic, a usual room, a noisy room.
  for (const roomDb of [-105, -48, -38]) {
    const track = createVoiceTracker();
    track.begin();
    opening(track, roomDb);
    const quiet = run(track, roomDb, null, 10);
    assert.ok(
      quiet.moving < 0.01,
      `seed ${s}: room ${roomDb} moved the wave (${quiet.moving})`,
    );
  }

  // Talking on and on, quietly (12 dB over the room) or loud (30 dB): it
  // stays tall second after second, and never learns the voice as the room.
  for (const [roomDb, peakDb] of [
    [-105, -90],
    [-105, -75],
    [-56, -44],
  ]) {
    const track = createVoiceTracker();
    track.begin();
    opening(track, roomDb);
    run(track, roomDb, null, 1);
    for (let second = 0; second < 6; second++) {
      const talk = run(track, roomDb, peakDb, 1);
      assert.ok(
        talk.tall > 0.5,
        `seed ${s}: ${peakDb} over ${roomDb}, second ${second}: ${talk.tall}`,
      );
    }
    // Speak and pause, again and again.
    for (let round = 0; round < 5; round++) {
      const talk = run(track, roomDb, peakDb, 1.5);
      assert.ok(
        talk.tall > 0.5,
        `seed ${s}: ${peakDb} over ${roomDb}, round ${round}: ${talk.tall}`,
      );
      run(track, roomDb, null, 0.4);
    }
    // Then silence: flat again.
    run(track, roomDb, null, 1);
    const after = run(track, roomDb, null, 3);
    assert.ok(
      after.moving < 0.01,
      `seed ${s}: did not settle (${after.moving})`,
    );
  }

  // Talking from the very first moment of a recording.
  {
    const track = createVoiceTracker();
    // The first recording ever: no room known yet, so the first pause finds it.
    track.begin();
    opening(track, -105);
    run(track, -105, -80, 2);
    run(track, -105, null, 0.6);
    const second = run(track, -105, -80, 2);
    assert.ok(
      second.tall > 0.5,
      `seed ${s}: after the first pause ${second.tall}`,
    );
    // The next recording starts from the room it knows: the first words show.
    track.begin();
    opening(track, -105);
    const first = run(track, -105, -80, 2);
    assert.ok(first.tall > 0.5, `seed ${s}: first words ${first.tall}`);
  }

  // A mic that ramps up from far below the room: flat once it settles.
  {
    const track = createVoiceTracker();
    track.begin();
    track(frame(-135, null), 0.035);
    track(frame(-125, null), 0.035);
    run(track, -105, null, 0.5);
    const quiet = run(track, -105, null, 8);
    assert.ok(
      quiet.moving < 0.01,
      `seed ${s}: a ramping mic moved (${quiet.moving})`,
    );
  }

  // A louder mic in the next recording: its steady room takes over within the window.
  {
    const track = createVoiceTracker();
    track.begin();
    opening(track, -62);
    run(track, -62, null, 3);
    track.begin();
    opening(track, -44);
    run(track, -44, null, 5);
    const louder = run(track, -44, null, 5);
    assert.ok(
      louder.moving < 0.01,
      `seed ${s}: a louder mic moved (${louder.moving})`,
    );
  }
}

// The Live panel keeps upstream's mapping: room tone ~0.77, dictation clipped at 1.
assert.ok(Math.abs(toUpstreamLevel(encode(-48)) - 0.766) < 0.01);
assert.equal(toUpstreamLevel(encode(-32)), 1);
assert.equal(toUpstreamLevel(encode(-80)), 0);

// The Rust side encodes with the same floor.
const rust = readFileSync(
  new URL("../../../src-tauri/src/speakbreezy/overlay.rs", import.meta.url),
  "utf8",
);
assert.ok(
  rust.includes(
    `pub const LEVEL_DB_FLOOR: f32 = ${LEVEL_DB_FLOOR.toFixed(1)};`,
  ),
  "LEVEL_DB_FLOOR in overlay.rs differs",
);

console.log("overlay levels: ok");
