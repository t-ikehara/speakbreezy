import assert from "node:assert/strict";
import { counts, examples, withItem, type List } from "./list";

const list: List = {
  genres: [
    {
      id: "basics",
      on: true,
      rules: [{ from: "スクリプツ", to: "scripts", on: true }],
      terms: [
        { term: "GitHub", on: true },
        { term: "GitHub Actions", on: false },
        { term: "package.json", on: true },
        { term: "scripts", on: true },
      ],
    },
    {
      id: "ai",
      on: false,
      rules: [{ from: "クロードコード", to: "Claude Code", on: true }],
      terms: [{ term: "Claude Code", on: true }],
    },
  ],
  problems: [],
};

// An item counts only when it and its genre are on.
assert.deepEqual(counts(list), { on: 4, total: 7 });
assert.deepEqual(counts({ genres: [], problems: [] }), { on: 0, total: 0 });

// The first terms show what a genre is about.
assert.deepEqual(examples(list.genres[0]), [
  "GitHub",
  "GitHub Actions",
  "package.json",
]);
assert.deepEqual(examples(list.genres[1]), ["Claude Code"]);

// Turning a genre on leaves its items as they were.
const aiOn = withItem(list, "genre", "ai", true);
assert.equal(aiOn.genres[1].on, true);
assert.deepEqual(counts(aiOn), { on: 6, total: 7 });
assert.equal(list.genres[1].on, false, "the list itself is not changed");
assert.deepEqual(
  withItem({ ...list, problems: ["x: not found"] }, "genre", "ai", true)
    .problems,
  ["x: not found"],
  "what couldn't be read stays",
);

// A rule or term turns off by its key, in whichever genre holds it.
const off = withItem(list, "term", "GitHub", false);
assert.equal(off.genres[0].terms[0].on, false);
assert.equal(off.genres[0].terms[2].on, true);
const ruleOff = withItem(list, "rule", "スクリプツ", false);
assert.equal(ruleOff.genres[0].rules[0].on, false);
assert.equal(ruleOff.genres[1].rules[0].on, true);
// A term key doesn't touch a rule with the same text.
const sameText = withItem(list, "term", "スクリプツ", false);
assert.equal(sameText.genres[0].rules[0].on, true);

console.log("standard list: ok");
