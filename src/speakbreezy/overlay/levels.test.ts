import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
  createVoiceTracker,
  LEVEL_DB_FLOOR,
  toUpstreamLevel,
  type VoiceTracker,
} from "./levels";
import { barHeight } from "./wave";

// The visualizer's buckets (sink.rs / visualizer.rs): a 512-point FFT at 16kHz,
// 400–4000 Hz split on a squared scale, so the low buckets are one or two bins.
const BINS = Array.from({ length: 16 }, (_, b) => {
  const hz = (x: number) => 400 + 3600 * (x / 16) ** 2;
  const bin = (f: number) => Math.floor((f * 512) / 16000);
  return Math.max(1, bin(hz(b + 1)) - bin(hz(b)));
});

const encode = (db: number) =>
  Math.min(1, Math.max(0, (db - LEVEL_DB_FLOOR) / -LEVEL_DB_FLOOR));

// A steady seed so every run sees the same noise.
let seed = 7;
const random = () => {
  seed = (seed * 16807) % 2147483647;
  return seed / 2147483647;
};
// A bin's power in noise follows an exponential distribution around its mean.
const binPower = (db: number) =>
  -Math.log(1 - random() * 0.999999) * 10 ** (db / 10);

/** One mic-level event: room noise, plus speech if given, per bucket. */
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

// Events arrive every 32–64 ms. What counts is the bar the pill draws:
// `moving` is how often a visible bar (over a fifth of the height) stands.
const run = (
  track: VoiceTracker,
  roomDb: number,
  speechDb: number | null,
  seconds: number,
) => {
  const bars: number[] = [];
  for (let t = 0; t < seconds; ) {
    const dt = 0.032 + random() * 0.032;
    t += dt;
    const voice = track(frame(roomDb, speechDb), dt);
    bars.push(barHeight(voice.level, voice.texture));
  }
  return {
    moving: bars.filter((h) => h > 0.2).length / bars.length,
    mean: bars.reduce((a, b) => a + b, 0) / bars.length,
  };
};

// Room tone (about -48 dB in the visualizer) stays flat.
{
  const track = createVoiceTracker();
  track.begin();
  run(track, -48, null, 1);
  const quiet = run(track, -48, null, 10);
  assert.ok(quiet.moving < 0.01, `room tone moved the wave (${quiet.moving})`);
  // Dictation (about -32 dB) fills it.
  const speech = run(track, -48, -32, 1);
  assert.ok(speech.mean > 0.5, `speech barely moved the wave (${speech.mean})`);
  // Back to silence: it settles flat again.
  run(track, -48, null, 1);
  const after = run(track, -48, null, 3);
  assert.ok(after.moving < 0.01, `the wave did not settle (${after.moving})`);
}

// A noisy room is flat too, once its noise is found.
{
  const track = createVoiceTracker();
  track.begin();
  run(track, -38, null, 1);
  const noisy = run(track, -38, null, 10);
  assert.ok(
    noisy.moving < 0.01,
    `a noisy room moved the wave (${noisy.moving})`,
  );
}

// A quiet built-in mic still moves it.
{
  const track = createVoiceTracker();
  track.begin();
  run(track, -56, null, 2);
  const quiet = run(track, -56, -44, 1);
  assert.ok(
    quiet.mean > 0.4,
    `quiet speech barely moved the wave (${quiet.mean})`,
  );
}

// A louder mic in the next recording: the room is found again at once.
{
  const track = createVoiceTracker();
  track.begin();
  run(track, -62, null, 5);
  track.begin();
  run(track, -44, null, 0.5);
  const louder = run(track, -44, null, 5);
  assert.ok(
    louder.moving < 0.01,
    `a louder mic's room moved the wave (${louder.moving})`,
  );
}

// The mic measured on 2026-12-02: room near -105, speech around -75. A mic
// opens with chunks of pure zeros, the high buckets for longer; the room is
// not those, so the first real values don't read as speech.
{
  const track = createVoiceTracker();
  track.begin();
  const feed = (levels: number[], seconds: number) => {
    const out: number[] = [];
    for (let t = 0; t < seconds; t += 0.035)
      out.push(track(levels, 0.035).level);
    return out;
  };
  feed(new Array(16).fill(0), 0.3);
  feed(
    frame(-105, null).map((v, i) => (i < 6 ? v : 0)),
    0.2,
  );
  const opening = run(track, -105, null, 10);
  assert.ok(
    opening.moving < 0.01,
    `the mic's opening moved the wave (${opening.moving})`,
  );
  const speech = run(track, -105, -75, 1);
  assert.ok(
    speech.mean > 0.4,
    `the measured mic's speech barely moved the wave (${speech.mean})`,
  );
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
