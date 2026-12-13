import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
  MODEL,
  NEW_PROMPT,
  SLOT,
  hasSlot,
  saveProblem,
  summaryOf,
  withSlot,
} from "./modeRules";

// A mode is saved only when the transcript reaches the LLM and it has a name.
assert.equal(saveProblem("整える", `直して\n\n文：${SLOT}`), null);
assert.equal(saveProblem("整える", "直して"), "noSlot");
assert.equal(saveProblem(" ", `文：${SLOT}`), "noName");
assert.equal(saveProblem("", "直して"), "noSlot");

// A new mode starts with the slot already in.
assert.ok(hasSlot(NEW_PROMPT));
assert.equal(saveProblem("a", NEW_PROMPT), null);

// The button puts the slot on its own line at the end.
assert.equal(withSlot("要約して。\n\n"), `要約して。\n\n文：${SLOT}`);
assert.ok(hasSlot(withSlot("")));

// The list shows what the prompt asks for, not the shared opener or the slot.
assert.equal(
  summaryOf(
    `次の文は音声入力で書き起こしたものです。句読点を整えてください。\n\n文：${SLOT}`,
  ),
  "句読点を整えてください。",
);
assert.equal(
  summaryOf(`\n<transcript>\n${SLOT}\n</transcript>\nFix it.`),
  "Fix it.",
);
assert.equal(summaryOf(`文：${SLOT}`), "");

// The backend checks the same slot and uses the model the page names.
const rust = readFileSync("src-tauri/src/speakbreezy/custom_modes.rs", "utf8");
assert.ok(rust.includes(`pub const SLOT: &str = "${SLOT}";`));
const llm = readFileSync("src-tauri/src/speakbreezy/llm.rs", "utf8");
assert.ok(llm.includes(`pub const MODEL: &str = "${MODEL}";`));

console.log("modeRules.test.ts: ok");
