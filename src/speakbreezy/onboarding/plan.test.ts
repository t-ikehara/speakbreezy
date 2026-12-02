// Standalone assert check (no JS unit-test runner in this repo). Run with:
//   bun src/speakbreezy/onboarding/plan.test.ts
import assert from "node:assert";
import { MAX_RESUMES, nextStep, resumeStep, type Plan } from "./plan";

const plan: Plan = { standard: "turbo", standIn: "small", resumes: 0 };
const disk =
  (...ids: string[]) =>
  (id: string) =>
    ids.includes(id);

// No plan: nothing to do.
assert.deepStrictEqual(nextStep(null, { current: "", onDisk: disk() }), {
  kind: "none",
});

// Nothing on disk yet: wait.
assert.deepStrictEqual(nextStep(plan, { current: "", onDisk: disk() }), {
  kind: "none",
});

// The stand-in lands first: use it, keep the plan.
assert.deepStrictEqual(nextStep(plan, { current: "", onDisk: disk("small") }), {
  kind: "select",
  id: "small",
  done: false,
});

// The standard model lands while the stand-in is in use: switch.
assert.deepStrictEqual(
  nextStep(plan, { current: "small", onDisk: disk("small", "turbo") }),
  { kind: "select", id: "turbo", done: true },
);

// The standard model lands first, nothing selected: use it.
assert.deepStrictEqual(nextStep(plan, { current: "", onDisk: disk("turbo") }), {
  kind: "select",
  id: "turbo",
  done: true,
});

// Already on the standard model: the plan is over.
assert.deepStrictEqual(
  nextStep(plan, { current: "turbo", onDisk: disk("turbo") }),
  { kind: "finish" },
);

// The user picked another model that's on disk: drop the plan.
assert.deepStrictEqual(
  nextStep(plan, { current: "parakeet", onDisk: disk("parakeet", "small") }),
  { kind: "drop" },
);

// A selected model that isn't on disk is not the user's pick: keep waiting.
assert.deepStrictEqual(
  nextStep(plan, { current: "parakeet", onDisk: disk() }),
  { kind: "none" },
);

// Without a stand-in, only the standard model is used.
assert.deepStrictEqual(
  nextStep({ ...plan, standIn: null }, { current: "", onDisk: disk("small") }),
  { kind: "none" },
);

// Relaunch: resume what's missing.
assert.deepStrictEqual(resumeStep(plan, disk()), {
  kind: "resume",
  ids: ["turbo", "small"],
});
assert.deepStrictEqual(resumeStep(plan, disk("small")), {
  kind: "resume",
  ids: ["turbo"],
});
assert.deepStrictEqual(resumeStep(plan, disk("turbo")), { kind: "none" });
assert.deepStrictEqual(resumeStep(null, disk()), { kind: "none" });

// Too many relaunches without the standard model: give up.
assert.deepStrictEqual(resumeStep({ ...plan, resumes: MAX_RESUMES }, disk()), {
  kind: "drop",
});

console.log("plan: ok");
