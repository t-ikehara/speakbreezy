import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import type { CatalogModel } from "@/lib/models/catalog";
import { DEFAULT_MODEL_ID, picksWithDefault } from "./models";

const all = () => true;
const roles = (picks: ReturnType<typeof picksWithDefault>) =>
  picks.map((p) => [p.model.id, p.role]);

// Japanese, with or without English: the default is the recommended pick.
for (const langs of [["ja"], ["ja", "en"], ["en"]]) {
  const picks = picksWithDefault(langs, all);
  assert.equal(picks[0].role, "pick");
  assert.equal(picks[0].model.id, DEFAULT_MODEL_ID, langs.join());
  assert.equal(picks.filter((p) => p.role === "pick").length, 1);
  assert.ok(!picks.some((p) => p.role === "accurate"), langs.join());
  assert.equal(new Set(picks.map((p) => p.model.id)).size, picks.length);
}

// The package's Faster pick stays beside it.
assert.deepEqual(roles(picksWithDefault(["ja"], all)), [
  [DEFAULT_MODEL_ID, "pick"],
  ["SenseVoiceSmall", "faster"],
]);

// The default can't be downloaded: the package's picks, unchanged.
const notDefault = (m: CatalogModel) => m.id !== DEFAULT_MODEL_ID;
const fallback = picksWithDefault(["ja"], notDefault);
assert.ok(fallback.length > 0);
assert.ok(!fallback.some((p) => p.model.id === DEFAULT_MODEL_ID));
assert.equal(fallback[0].role, "pick");

// The Rust side names the same model.
const rust = readFileSync(
  new URL("../../src-tauri/src/speakbreezy/mod.rs", import.meta.url),
  "utf8",
);
assert.ok(
  rust.includes(`pub const DEFAULT_MODEL: &str = "${DEFAULT_MODEL_ID}";`),
  "DEFAULT_MODEL in mod.rs differs from DEFAULT_MODEL_ID",
);

console.log("models: ok");
