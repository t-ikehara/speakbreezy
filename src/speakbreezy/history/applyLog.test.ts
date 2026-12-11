import assert from "node:assert/strict";
import type { ApplyLog } from "@/bindings";
import {
  appName,
  heardMarks,
  layer,
  pastedMarks,
  segments,
  summary,
  times,
} from "./applyLog";

const log: ApplyLog = {
  version: 1,
  heard: "えー、クロードコードでユーズオースを見て",
  rules: [
    {
      file: "standard/ai/replacements.csv",
      line: 2,
      from: "クロードコード",
      to: "Claude Code",
      changes: [{ before: "クロードコード", after: "Claude Code" }],
    },
    {
      file: "user/replacements.csv",
      line: 4,
      from: "ユーザー",
      to: "user",
      changes: [
        { before: "ユーザー", after: "user" },
        { before: "ユーザー", after: "user" },
      ],
    },
  ],
  fillers: ["えー"],
  llm: {
    kind: "sent",
    suspects: ["ユーズオース"],
    result: {
      kind: "corrected",
      applied: [{ from: "ユーズオース", to: "useAuth" }],
      rejected: [],
    },
  },
  hints: { words: [], dropped: [], inText: [] },
  learned: [{ from: "ユーズオース", to: "useAuth" }],
  unfixed: ["ズスタンド"],
  paste: { kind: "pasted", process: "WindowsTerminal.exe", joined: 0 },
  timings: { transcribeMs: 700, llmMs: 1400, totalMs: 2300 },
};

// Rules' changes, LLM fixes, and what was recorded (pairs and unfixed words).
assert.deepEqual(summary(log), { rules: 3, llm: 1, recorded: 2 });
const quiet: ApplyLog = {
  ...log,
  rules: [],
  llm: { kind: "notSent" },
  learned: [],
  unfixed: [],
};
assert.deepEqual(summary(quiet), { rules: 0, llm: 0, recorded: 0 });
// A pair the record turns away (too long, say) isn't counted as recorded.
assert.deepEqual(summary({ ...log, learned: [], unfixed: [] }), {
  rules: 3,
  llm: 1,
  recorded: 0,
});

// The pasted text marks what the rules and the LLM wrote.
assert.deepEqual(segments("Claude CodeでuseAuthを見て", pastedMarks(log)), [
  { text: "Claude Code", kind: "rule" },
  { text: "で" },
  { text: "useAuth", kind: "llm" },
  { text: "を見て" },
]);
// The heard text marks what was replaced, corrected and removed.
assert.deepEqual(segments(log.heard, heardMarks(log)), [
  { text: "えー", kind: "gone" },
  { text: "、" },
  { text: "クロードコード", kind: "rule" },
  { text: "で" },
  { text: "ユーズオース", kind: "llm" },
  { text: "を見て" },
]);
// Only as many occurrences as were changed, and a longer word first.
assert.deepEqual(
  segments("user と user と user", [{ word: "user", kind: "rule", times: 2 }]),
  [
    { text: "user", kind: "rule" },
    { text: " と " },
    { text: "user", kind: "rule" },
    { text: " と user" },
  ],
);
assert.deepEqual(
  segments("useAuthTest", [
    { word: "use", kind: "rule", times: 1 },
    { word: "useAuth", kind: "llm", times: 1 },
  ]),
  [{ text: "useAuth", kind: "llm" }, { text: "Test" }],
);
assert.deepEqual(segments("", pastedMarks(log)), []);

// Where a rule came from.
assert.deepEqual(layer(log.rules[0]), { kind: "standard", genre: "ai" });
assert.deepEqual(layer(log.rules[1]), {
  kind: "user",
  file: "replacements.csv",
  line: 4,
});

// Apps by the names people know.
assert.equal(appName("WindowsTerminal.exe"), "Windows Terminal");
assert.equal(appName("Code.exe"), "VS Code");
assert.equal(appName("someapp.EXE"), "someapp");
assert.equal(appName(null), null);

// What's left after transcription and the LLM.
assert.deepEqual(times(log), {
  total: 2300,
  transcribe: 700,
  llm: 1400,
  other: 200,
});
assert.equal(
  times({ ...log, timings: { transcribeMs: 700, llmMs: null, totalMs: null } })
    .other,
  null,
);

console.log("apply log: ok");
