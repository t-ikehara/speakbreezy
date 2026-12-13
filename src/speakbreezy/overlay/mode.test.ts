import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { MODE_COLOR, MODE_EVENT, modeOf } from "./mode";

// The custom mode key colors the pill; anything else is text mode.
assert.equal(modeOf("custom"), "custom");
assert.equal(modeOf("text"), "text");
assert.equal(modeOf(undefined), "text");
assert.equal(modeOf("cmd"), "text");
assert.notEqual(MODE_COLOR.custom, MODE_COLOR.text);

// Rust sends the same event and names.
const rust = readFileSync("src-tauri/src/speakbreezy/overlay.rs", "utf8");
assert.ok(rust.includes(`"${MODE_EVENT}"`));
assert.ok(rust.includes('"custom"') && rust.includes('"text"'));

console.log("mode.test.ts: ok");
