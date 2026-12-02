// What setup's model plan does next, as a pure function (plan.test.ts).

/** The backend's model ids: `standard` to get; `standIn` is used until it lands. */
export interface Plan {
  standard: string;
  standIn: string | null;
  /** Launches that resumed the downloads; past MAX_RESUMES the plan is dropped. */
  resumes: number;
}

export const MAX_RESUMES = 5;

export interface ModelsNow {
  /** The selected model, or "" for none. */
  current: string;
  onDisk: (id: string) => boolean;
}

export type PlanStep =
  | { kind: "none" }
  /** The user picked a model of their own: forget the plan. */
  | { kind: "drop" }
  /** Use this model; `done` ends the plan once it's selected. */
  | { kind: "select"; id: string; done: boolean }
  /** The standard model is in use: end the plan (and stop the stand-in's download). */
  | { kind: "finish" };

export const nextStep = (plan: Plan | null, now: ModelsNow): PlanStep => {
  if (!plan) return { kind: "none" };
  const { current, onDisk } = now;
  const currentUsable = !!current && onDisk(current);
  if (currentUsable && current !== plan.standard && current !== plan.standIn) {
    return { kind: "drop" };
  }
  if (onDisk(plan.standard)) {
    return current === plan.standard
      ? { kind: "finish" }
      : { kind: "select", id: plan.standard, done: true };
  }
  if (!currentUsable && plan.standIn && onDisk(plan.standIn)) {
    return { kind: "select", id: plan.standIn, done: false };
  }
  return { kind: "none" };
};

/** On a launch: what to download again, or drop the plan after too many tries. */
export const resumeStep = (
  plan: Plan | null,
  onDisk: (id: string) => boolean,
): { kind: "none" } | { kind: "drop" } | { kind: "resume"; ids: string[] } => {
  if (!plan || onDisk(plan.standard)) return { kind: "none" };
  if (plan.resumes >= MAX_RESUMES) return { kind: "drop" };
  const ids = [plan.standard];
  if (plan.standIn && !onDisk(plan.standIn)) ids.push(plan.standIn);
  return { kind: "resume", ids };
};
