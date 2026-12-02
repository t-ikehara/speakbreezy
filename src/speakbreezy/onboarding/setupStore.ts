// Where first-run setup is, kept across a relaunch.
import { create } from "zustand";

export type SetupStep = "mic" | "model" | "key" | "try" | "taskbar";

export const SETUP_STEPS: SetupStep[] = [
  "mic",
  "model",
  "key",
  "try",
  "taskbar",
];

interface Persisted {
  step: SetupStep;
  /** macOS only: the permissions screen before the first step is done. */
  permissionsDone: boolean;
  /** Start at login: set on the last screen, saved when setup ends. */
  atLogin: boolean;
}

interface SetupState extends Persisted {
  /** Debug preview: nothing is saved. */
  preview: boolean;
  set: (patch: Partial<Persisted>) => void;
  reset: (preview: boolean) => void;
  /** Setup is over: forget it. */
  clear: () => void;
}

const STORAGE_KEY = "speakbreezy.setup";

const fresh = (): Persisted => ({
  step: "mic",
  permissionsDone: false,
  atLogin: true,
});

/** Saved progress, field by field: anything malformed starts fresh. */
const load = (): Persisted => {
  const base = fresh();
  try {
    const saved: unknown = JSON.parse(
      localStorage.getItem(STORAGE_KEY) ?? "null",
    );
    if (!saved || typeof saved !== "object") return base;
    const f = saved as Record<string, unknown>;
    return {
      step: SETUP_STEPS.includes(f.step as SetupStep)
        ? (f.step as SetupStep)
        : base.step,
      permissionsDone:
        typeof f.permissionsDone === "boolean"
          ? f.permissionsDone
          : base.permissionsDone,
      atLogin: typeof f.atLogin === "boolean" ? f.atLogin : base.atLogin,
    };
  } catch {
    return base;
  }
};

const save = (s: SetupState) => {
  if (s.preview) return;
  const persisted: Persisted = {
    step: s.step,
    permissionsDone: s.permissionsDone,
    atLogin: s.atLogin,
  };
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(persisted));
  } catch {
    // storage unavailable: a relaunch starts over
  }
};

export const useSetupStore = create<SetupState>()((set, get) => ({
  ...load(),
  preview: false,
  set: (patch) => {
    set(patch);
    save(get());
  },
  reset: (preview) => set({ ...(preview ? fresh() : load()), preview }),
  clear: () => {
    try {
      localStorage.removeItem(STORAGE_KEY);
    } catch {
      // ignore
    }
    set({ ...fresh(), preview: false });
  },
}));
