import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createVoiceTracker, LEVEL_DB_FLOOR, toUpstreamLevel } from "./levels";

const DT = 0.032;
const encode = (db: number) =>
  Math.min(1, Math.max(0, (db - LEVEL_DB_FLOOR) / -LEVEL_DB_FLOOR));
// A steady seed so the jitter is the same on every run.
let seed = 7;
const jitter = () => {
  seed = (seed * 16807) % 2147483647;
  return seed / 2147483647 - 0.5;
};
const frame = (db: number, spread = 4) =>
  Array.from({ length: 16 }, (_, i) =>
    encode(db - i * 0.4 + jitter() * spread),
  );
const run = (
  track: ReturnType<typeof createVoiceTracker>,
  db: number,
  seconds: number,
) => {
  let max = 0;
  let last = 0;
  for (let t = 0; t < seconds; t += DT) {
    last = track(frame(db), DT).level;
    max = Math.max(max, last);
  }
  return { max, last };
};

// Room tone (about -48 dB in the visualizer) stays flat.
{
  const track = createVoiceTracker();
  assert.ok(run(track, -48, 3).max < 0.05, "room tone moved the wave");
  // Dictation (about -32 dB, peaks higher) fills it.
  assert.ok(run(track, -28, 0.5).max > 0.6, "speech did not fill the wave");
  // Back to silence: it falls flat again.
  assert.ok(
    run(track, -48, 1).last < 0.05,
    "the wave did not settle after speech",
  );
}

// A noisy room is flat too, once its noise is found.
{
  const track = createVoiceTracker();
  assert.ok(run(track, -38, 3).max < 0.05, "a noisy room moved the wave");
}

// A quiet built-in mic still moves it.
{
  const track = createVoiceTracker();
  run(track, -54, 2);
  assert.ok(run(track, -42, 1).max > 0.4, "quiet speech barely moved the wave");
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
