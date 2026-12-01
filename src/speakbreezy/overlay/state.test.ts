import assert from "node:assert/strict";
import { isLive, pillStateOf, showsMessage } from "./state";

// The session's own states, wordless.
assert.equal(pillStateOf("recording", false, null), "prep");
assert.equal(pillStateOf("recording", true, null), "rec");
assert.equal(pillStateOf("transcribing", true, null), "stt");
assert.equal(pillStateOf("processing", true, null), "llm");
for (const s of ["prep", "rec", "stt", "llm"] as const) {
  assert.ok(!showsMessage(s), s);
}

// Color only while the mic is live.
assert.ok(isLive("rec"));
for (const s of ["prep", "stt", "llm", "copied", "error", "warning"] as const) {
  assert.ok(!isLive(s), s);
}

// Words only when the user has something to do.
assert.equal(
  pillStateOf("notice", true, { code: "PasteTargetChanged", level: "warning" }),
  "copied",
);
assert.equal(
  pillStateOf("notice", true, { code: "MicrophoneSilent", level: "error" }),
  "error",
);
assert.equal(
  pillStateOf("notice", true, { code: "PostProcessFailed", level: "warning" }),
  "warning",
);
// A notice wins over whatever the session was doing.
assert.equal(
  pillStateOf("recording", true, { code: "PasteFailed", level: "error" }),
  "error",
);
for (const s of ["copied", "error", "warning"] as const) {
  assert.ok(showsMessage(s), s);
}

console.log("overlay state: ok");
