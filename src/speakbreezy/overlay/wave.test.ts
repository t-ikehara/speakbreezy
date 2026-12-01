import assert from "node:assert/strict";
import { barHeight, createBarShaper, lineUp } from "./wave";

// Silence is a dot; any speech stands at least half the height.
assert.equal(barHeight(0, 0), 0);
assert.equal(barHeight(0.06, 1), 0);
for (const level of [0.2, 0.5, 1]) {
  assert.ok(barHeight(level, 0) >= 0.5 * 0.72 * 0.99, `level ${level}`);
}
// A faint blip only grows a little.
assert.ok(barHeight(0.1, 1) < 0.3);

// Within a short gap between syllables the bar stays up, lower; then drops.
{
  const shape = createBarShaper();
  const loud = { level: 1, texture: 1 };
  const quiet = { level: 0, texture: 0 };
  assert.equal(shape(loud, 0.035), 1);
  const held = shape(quiet, 0.035);
  assert.ok(held > 0.5 && held < 1, `held ${held}`);
  shape(quiet, 0.035);
  shape(quiet, 0.035);
  assert.equal(shape(quiet, 0.035), 0);
  shape.reset();
  assert.equal(shape(quiet, 0.035), 0);
}

// Lining up: voiced bars at one height, gaps of up to two bars filled,
// longer silence left as dots.
{
  const v = 0.8;
  const lined = lineUp([0, v, 0, v, 0, 0, v, 0, 0, 0, v, 0]);
  const on = lined.map((h) => (h > 0 ? 1 : 0));
  assert.deepEqual(on, [0, 1, 1, 1, 1, 1, 1, 0, 0, 0, 1, 0]);
  assert.equal(new Set(lined.filter((h) => h > 0)).size, 1);
  assert.deepEqual(lineUp([0, 0, 0]), [0, 0, 0]);
}

console.log("overlay wave: ok");
