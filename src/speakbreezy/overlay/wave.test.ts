import assert from "node:assert/strict";
import { barHeight, lineUp, MAX_BAR } from "./wave";

// Silence is a dot; the loudest stands at the cap, no taller.
assert.equal(barHeight(0, 0), 0);
assert.ok(Math.abs(barHeight(1, 1) - MAX_BAR) < 1e-9);
assert.ok(MAX_BAR <= 0.75, "bars stay well inside the pill");
for (let level = 0; level <= 1; level += 0.1) {
  for (const texture of [0, 0.5, 1]) {
    assert.ok(barHeight(level, texture) <= MAX_BAR + 1e-9);
  }
}

// A voice's rise and fall shows: louder is taller, all the way up.
for (let level = 0.1; level < 1; level += 0.1) {
  assert.ok(barHeight(level + 0.1, 0) > barHeight(level, 0), `level ${level}`);
}
// Not compressed: quieter syllables stay low (half the level, half the height).
assert.ok(Math.abs(barHeight(0.5, 1) - 0.5 * MAX_BAR) < 1e-9);
// A changing sound makes a bar up to twice as tall, so neighbours differ.
assert.ok(barHeight(0.6, 1) > barHeight(0.6, 0) * 1.9);

// Lining up: voiced bars at one height, gaps of up to two bars filled,
// longer silence left as dots.
{
  const v = 0.4;
  const lined = lineUp([0, v, 0, v, 0, 0, v, 0, 0, 0, v, 0]);
  const on = lined.map((h) => (h > 0 ? 1 : 0));
  assert.deepEqual(on, [0, 1, 1, 1, 1, 1, 1, 0, 0, 0, 1, 0]);
  assert.equal(new Set(lined.filter((h) => h > 0)).size, 1);
  assert.deepEqual(lineUp([0, 0, 0]), [0, 0, 0]);
  // A quiet bar still counts as voice.
  assert.ok(lineUp([0, barHeight(0.15, 0), 0])[1] > 0);
}

console.log("overlay wave: ok");
