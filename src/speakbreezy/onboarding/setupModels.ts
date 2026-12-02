// First run's models (mocks/settings-v3.html, 04-decisions 2026-12-02): when
// no model is selected, the standard model downloads from the first screen,
// with a stand-in to try with first (a model already on disk, or the small
// one). The plan is saved, so the app (not only the setup screens) uses the
// stand-in as soon as it can, switches to the standard model when it lands,
// and resumes the downloads after a relaunch. What to do next is plan.ts.
import { useEffect, useRef, useState } from "react";
import { create } from "zustand";
import { useModelCatalog } from "@/hooks/useModelCatalog";
import { useSettings } from "@/hooks/useSettings";
import { downloadStateOf } from "@/lib/models/downloadState";
import { suggestedLanguages } from "@/lib/utils/languageSuggestions";
import { useModelStore } from "@/stores/modelStore";
import { DEFAULT_MODEL_ID } from "../models";
import { nextStep, resumeStep, type Plan } from "./plan";

/** The quick one to try with first (catalog id). */
const SMALL_ID = "whisper-small";

const PLAN_KEY = "speakbreezy.setupModels";

const MAX_SELECT_TRIES = 3;

const readPlan = (): Plan | null => {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(PLAN_KEY) ?? "null");
    if (!v || typeof v !== "object") return null;
    const p = v as Record<string, unknown>;
    if (typeof p.standard !== "string") return null;
    return {
      standard: p.standard,
      standIn: typeof p.standIn === "string" ? p.standIn : null,
      resumes: typeof p.resumes === "number" ? p.resumes : 0,
    };
  } catch {
    return null;
  }
};

/** The plan, saved across launches; components re-render when it changes. */
const usePlan = create<{ plan: Plan | null }>()(() => ({ plan: readPlan() }));

const setPlan = (plan: Plan | null) => {
  usePlan.setState({ plan });
  try {
    if (plan) localStorage.setItem(PLAN_KEY, JSON.stringify(plan));
    else localStorage.removeItem(PLAN_KEY);
  } catch {
    // storage unavailable: the plan lasts until the app closes
  }
};

/** Downloads that failed this session, so the screens can offer a retry. */
const useFailed = create<{ ids: Record<string, true> }>()(() => ({ ids: {} }));

/** Forget the plan (Debug › run setup again). */
export const clearSetupPlan = () => {
  setPlan(null);
  useFailed.setState({ ids: {} });
};

const onDiskNow = (id: string) =>
  useModelStore.getState().models.some((m) => m.id === id && m.is_downloaded);

const download = (id: string) => {
  if (useModelStore.getState().downloadingModels[id] || onDiskNow(id)) return;
  useFailed.setState((s) => {
    const ids = { ...s.ids };
    delete ids[id];
    return { ids };
  });
  useModelStore
    .getState()
    .downloadModel(id)
    .then((ok) => {
      if (!ok && !onDiskNow(id))
        useFailed.setState((s) => ({ ids: { ...s.ids, [id]: true } }));
    });
};

/**
 * Carries out the plan for as long as the app runs. Drops it if the user
 * picks another model or cancels the standard model's download.
 */
export const useSetupPlan = () => {
  const initialized = useModelStore((s) => s.initialized);
  const models = useModelStore((s) => s.models);
  const current = useModelStore((s) => s.currentModel);
  const downloading = useModelStore((s) => s.downloadingModels);
  const plan = usePlan((s) => s.plan);
  const failed = useFailed((s) => s.ids);
  /** Bumped to try a failed selection again (a model may have been loading). */
  const [retry, setRetry] = useState(0);
  const selecting = useRef(false);
  /** Failed selections per model; past MAX_SELECT_TRIES it stops trying this session. */
  const selectFails = useRef<Record<string, number>>({});

  // On a launch: pick the downloads up where they stopped, a few times at most.
  const resumed = useRef(false);
  useEffect(() => {
    if (!initialized || resumed.current) return;
    resumed.current = true;
    const step = resumeStep(readPlan(), onDiskNow);
    if (step.kind === "drop") setPlan(null);
    if (step.kind !== "resume") return;
    const saved = readPlan()!;
    setPlan({ ...saved, resumes: saved.resumes + 1 });
    step.ids.forEach(download);
  }, [initialized]);

  // A planned download that stopped without failing was cancelled by the user.
  const wasDownloading = useRef<Record<string, true>>({});
  useEffect(() => {
    const before = wasDownloading.current;
    wasDownloading.current = { ...downloading };
    if (!plan) return;
    for (const id of [plan.standard, plan.standIn]) {
      if (!id || !before[id] || downloading[id]) continue;
      // The download's result lands just after its flag clears.
      setTimeout(() => {
        const p = usePlan.getState().plan;
        if (!p || onDiskNow(id) || useFailed.getState().ids[id]) return;
        if (id === p.standard) setPlan(null);
        else if (id === p.standIn) setPlan({ ...p, standIn: null });
      }, 1000);
    }
  }, [downloading, plan]);

  // A stand-in deleted from disk by the user is not wanted: never get it again.
  const standInWasOnDisk = useRef(false);
  useEffect(() => {
    const onDisk =
      !!plan?.standIn &&
      models.some((m) => m.id === plan.standIn && m.is_downloaded);
    const was = standInWasOnDisk.current;
    standInWasOnDisk.current = onDisk;
    if (plan?.standIn && was && !onDisk && !downloading[plan.standIn])
      setPlan({ ...plan, standIn: null });
  }, [models, plan]);

  useEffect(() => {
    if (!initialized || selecting.current) return;
    const step = nextStep(plan, {
      current,
      onDisk: (id) => models.some((m) => m.id === id && m.is_downloaded),
    });
    const store = useModelStore.getState();
    if (step.kind === "drop") setPlan(null);
    if (step.kind === "finish" && plan) {
      setPlan(null);
      if (plan.standIn && store.downloadingModels[plan.standIn])
        store.cancelDownload(plan.standIn);
    }
    if (step.kind !== "select") return;
    // A model that keeps failing to load (each try raises a notice) is left alone.
    if ((selectFails.current[step.id] ?? 0) >= MAX_SELECT_TRIES) return;
    selecting.current = true;
    store.selectModel(step.id).then((ok) => {
      selecting.current = false;
      // Ends with "finish" on the next pass; a failure (a model may have been
      // loading) is tried again later.
      if (ok) return;
      selectFails.current[step.id] = (selectFails.current[step.id] ?? 0) + 1;
      setTimeout(() => setRetry((n) => n + 1), 3000);
    });
  }, [initialized, models, current, plan, failed, retry]);
};

export interface SetupModel {
  /** The backend's model id. */
  id: string;
  name: string;
  state: "none" | "downloading" | "checking" | "ready" | "failed";
  /** MiB so far and in all, while downloading. */
  doneMb: number;
  totalMb: number;
}

const MIB = 1024 * 1024;

/** What the setup screens show, and the start of the plan. */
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
  const plan = usePlan((s) => s.plan);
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

  // Decided once: with a model selected and on disk, there's nothing to get.
  const started = useRef(false);
  const [had, setHad] = useState<boolean | null>(null);
  useEffect(() => {
    if (started.current || !initialized || !standardInfo) return;
    started.current = true;
    if (plan) {
      setHad(false);
      return;
    }
    if (currentInfo) {
      setHad(true);
      return;
    }
    setHad(false);
    if (preview) return;
    const onDisk = sources.models.filter((m) => m.is_downloaded);
    const standIn = standardInfo.is_downloaded
      ? null
      : (onDisk.find((m) => m.id === smallInfo?.id)?.id ??
        onDisk[0]?.id ??
        smallInfo?.id ??
        null);
    setPlan({ standard: standardInfo.id, standIn, resumes: 0 });
    download(standardInfo.id);
    if (standIn) download(standIn);
  }, [initialized, standardInfo?.id]);

  const describe = (id: string | null | undefined): SetupModel | undefined => {
    const info = id ? sources.models.find((m) => m.id === id) : undefined;
    if (!info) return undefined;
    const s = downloadStateOf(sources, info.id);
    const totalMb =
      s.state === "downloading" && s.total > 0
        ? Math.round(s.total / MIB)
        : info.size_mb;
    return {
      id: info.id,
      name: info.name,
      state: s.state === "none" && failed[info.id] ? "failed" : s.state,
      doneMb:
        s.state === "downloading"
          ? Math.round(s.downloaded / MIB)
          : s.state === "ready" || s.state === "checking"
            ? totalMb
            : 0,
      totalMb,
    };
  };

  const standard = describe(plan?.standard ?? standardInfo?.id);
  const standIn =
    standard?.state === "ready" ? undefined : describe(plan?.standIn);

  /** What the model screen says. */
  const view: "have" | "small" | "standIn" | "one" | null =
    had === null
      ? null
      : had || (currentInfo && currentInfo.id === standard?.id)
        ? "have"
        : !standIn
          ? "one"
          : standIn.id === smallInfo?.id
            ? "small"
            : "standIn";

  return {
    view,
    /** The model in use, if any. */
    usingName: currentInfo?.name ?? null,
    standard,
    standIn,
    usable: !!currentInfo,
    /** Starts again whatever stopped. */
    retry: () => {
      if (preview) return;
      for (const m of [standard, standIn]) {
        if (m && (m.state === "failed" || m.state === "none")) download(m.id);
      }
    },
  };
};
