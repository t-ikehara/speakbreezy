// First run's models (mocks/settings-v3.html, 04-decisions 2026-12-02): when
// no model is usable, the standard model and a small one download together
// from the first screen. The plan is saved, so the app (not only the setup
// screens) uses the small one as soon as it lands, switches to the standard
// one when it's done, and resumes the downloads after a relaunch.
import { useEffect, useRef } from "react";
import { create } from "zustand";
import { useModelCatalog } from "@/hooks/useModelCatalog";
import { useSettings } from "@/hooks/useSettings";
import {
  downloadStateOf,
  type DownloadState,
} from "@/lib/models/downloadState";
import { suggestedLanguages } from "@/lib/utils/languageSuggestions";
import { useModelStore } from "@/stores/modelStore";
import { DEFAULT_MODEL_ID } from "../models";

/** The quick one to try with first (catalog id). */
const SMALL_ID = "whisper-small";

const PLAN_KEY = "speakbreezy.setupModels";

/** The backend's model ids to get; `small` stands in until `standard` lands. */
interface Plan {
  standard: string;
  small: string | null;
}

const readPlan = (): Plan | null => {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(PLAN_KEY) ?? "null");
    if (!v || typeof v !== "object") return null;
    const p = v as Record<string, unknown>;
    if (typeof p.standard !== "string") return null;
    return {
      standard: p.standard,
      small: typeof p.small === "string" ? p.small : null,
    };
  } catch {
    return null;
  }
};

const writePlan = (plan: Plan | null) => {
  try {
    if (plan) localStorage.setItem(PLAN_KEY, JSON.stringify(plan));
    else localStorage.removeItem(PLAN_KEY);
  } catch {
    // storage unavailable: the app just won't switch by itself
  }
};

/** Forget the plan (Debug › run setup again). */
export const clearSetupPlan = () => writePlan(null);

/** Downloads that stopped this session, so the screens can offer a retry. */
const useFailed = create<{ ids: Record<string, true> }>()(() => ({ ids: {} }));

const download = (id: string) => {
  const { downloadingModels, models } = useModelStore.getState();
  if (
    downloadingModels[id] ||
    models.some((m) => m.id === id && m.is_downloaded)
  )
    return;
  useFailed.setState((s) => {
    const ids = { ...s.ids };
    delete ids[id];
    return { ids };
  });
  useModelStore
    .getState()
    .downloadModel(id)
    .then((ok) => {
      const done = useModelStore
        .getState()
        .models.some((m) => m.id === id && m.is_downloaded);
      if (!ok && !done)
        useFailed.setState((s) => ({ ids: { ...s.ids, [id]: true } }));
    });
};

/**
 * Carries out the plan for as long as the app runs: uses whichever planned
 * model is on disk, moves to the standard one when it lands, and resumes the
 * downloads after a relaunch. Drops the plan if the user picks another model.
 */
export const useSetupPlan = () => {
  const initialized = useModelStore((s) => s.initialized);
  const models = useModelStore((s) => s.models);
  const current = useModelStore((s) => s.currentModel);

  // After a relaunch, pick the downloads up where they stopped.
  const resumed = useRef(false);
  useEffect(() => {
    if (!initialized || resumed.current) return;
    resumed.current = true;
    const plan = readPlan();
    if (!plan) return;
    const onDisk = (id: string) =>
      models.some((m) => m.id === id && m.is_downloaded);
    if (onDisk(plan.standard)) return;
    download(plan.standard);
    if (plan.small) download(plan.small);
  }, [initialized]);

  useEffect(() => {
    if (!initialized) return;
    const plan = readPlan();
    if (!plan) return;
    const onDisk = (id: string | null) =>
      !!id && models.some((m) => m.id === id && m.is_downloaded);
    const store = useModelStore.getState();
    if (
      onDisk(current) &&
      current !== plan.standard &&
      current !== plan.small
    ) {
      writePlan(null);
      return;
    }
    if (onDisk(plan.standard)) {
      writePlan(null);
      if (current !== plan.standard) store.selectModel(plan.standard);
      // The small one isn't needed any more.
      if (plan.small && store.downloadingModels[plan.small])
        store.cancelDownload(plan.small);
      return;
    }
    if (!onDisk(current) && onDisk(plan.small)) store.selectModel(plan.small!);
  }, [initialized, models, current]);
};

export interface SetupModel {
  /** The backend's model id. */
  id: string;
  name: string;
  state: DownloadState["state"] | "failed";
  /** MiB so far and in all. */
  doneMb: number;
  totalMb: number;
}

const MIB = 1024 * 1024;

/**
 * What the setup screens show: a model already usable when setup began
 * ("have"), or the two planned downloads ("plan").
 */
export const useSetupModels = (preview: boolean) => {
  const { getSetting } = useSettings();
  const spoken = getSetting("spoken_languages");
  const catalog = useModelCatalog(
    spoken?.length ? spoken : suggestedLanguages(),
  );
  const sources = {
    models: useModelStore((s) => s.models),
    downloadingModels: useModelStore((s) => s.downloadingModels),
    verifyingModels: useModelStore((s) => s.verifyingModels),
    downloadProgress: useModelStore((s) => s.downloadProgress),
  };
  const initialized = useModelStore((s) => s.initialized);
  const current = useModelStore((s) => s.currentModel);
  const failed = useFailed((s) => s.ids);

  const infoOf = (catalogId: string) => {
    const model = catalog.offered.find((m) => m.id === catalogId);
    return model ? catalog.infoFor(model) : undefined;
  };
  const standardInfo = infoOf(DEFAULT_MODEL_ID);
  const smallInfo = infoOf(SMALL_ID);
  const currentInfo = sources.models.find(
    (m) => m.id === current && m.is_downloaded,
  );

  const describe = (
    info: ReturnType<typeof infoOf>,
  ): SetupModel | undefined => {
    if (!info) return undefined;
    const s = downloadStateOf(sources, info.id);
    const state = s.state === "none" && failed[info.id] ? "failed" : s.state;
    const totalMb =
      s.state === "downloading" && s.total > 0
        ? Math.round(s.total / MIB)
        : info.size_mb;
    return {
      id: info.id,
      name: info.name,
      state,
      doneMb:
        s.state === "downloading"
          ? Math.round(s.downloaded / MIB)
          : state === "ready" || state === "checking"
            ? totalMb
            : Math.round(info.partial_size / MIB),
      totalMb,
    };
  };

  // Decided once, when the models are known: was a model usable already?
  const mode = useRef<"have" | "plan" | null>(null);
  if (mode.current === null && initialized && standardInfo) {
    mode.current = currentInfo ? "have" : "plan";
  }

  // Start the plan (never in a preview).
  const started = useRef(false);
  useEffect(() => {
    if (preview || started.current || mode.current !== "plan" || !standardInfo)
      return;
    started.current = true;
    const small =
      smallInfo && !standardInfo.is_downloaded ? smallInfo.id : null;
    writePlan({ standard: standardInfo.id, small });
    download(standardInfo.id);
    if (small) download(small);
  }, [preview, mode.current, standardInfo?.id]);

  const standard = describe(standardInfo);
  const small = standard?.state === "ready" ? undefined : describe(smallInfo);

  return {
    mode: mode.current,
    /** The model in use when setup began ("have"). */
    haveName: currentInfo?.name ?? null,
    standard,
    small,
    usable: !!currentInfo,
    /** Starts again whatever stopped. */
    retry: () => {
      if (preview) return;
      for (const m of [standard, small]) {
        if (m?.state === "failed" || m?.state === "none") download(m.id);
      }
    },
  };
};
