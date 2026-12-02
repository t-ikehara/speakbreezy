// First run's models (mocks/settings-v3.html, 04-decisions 2026-12-02): the
// standard model and a small one download together from the first screen;
// the small one is used as soon as it lands, and the app switches to the
// standard one when it's done, even after setup has ended.
import { useEffect, useRef, useState } from "react";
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

/** Set while the small model stands in: { from, to } as the backend's model ids. */
const SWITCH_KEY = "speakbreezy.switchToStandard";

interface Switch {
  from: string;
  to: string;
}

const readSwitch = (): Switch | null => {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(SWITCH_KEY) ?? "null");
    if (
      v &&
      typeof v === "object" &&
      typeof (v as Switch).from === "string" &&
      typeof (v as Switch).to === "string"
    )
      return v as Switch;
  } catch {
    // unreadable: no switch
  }
  return null;
};

const writeSwitch = (s: Switch | null) => {
  try {
    if (s) localStorage.setItem(SWITCH_KEY, JSON.stringify(s));
    else localStorage.removeItem(SWITCH_KEY);
  } catch {
    // storage unavailable: the switch is just skipped
  }
};

export interface SetupModel {
  /** The backend's model id. */
  id: string;
  name: string;
  sizeMb: number;
  state: DownloadState["state"] | "failed";
  /** MiB so far and in all, while downloading. */
  doneMb: number;
  totalMb: number;
}

const MIB = 1024 * 1024;

/** The two models, their downloads, and which one to use. */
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
  const current = useModelStore((s) => s.currentModel);
  const [failed, setFailed] = useState<Record<string, true>>({});

  const infoOf = (catalogId: string) => {
    const model = catalog.offered.find((m) => m.id === catalogId);
    return model ? catalog.infoFor(model) : undefined;
  };
  const standardInfo = infoOf(DEFAULT_MODEL_ID);
  const smallInfo = infoOf(SMALL_ID);

  const describe = (
    info: ReturnType<typeof infoOf>,
  ): SetupModel | undefined => {
    if (!info) return undefined;
    const s = downloadStateOf(sources, info.id);
    return {
      id: info.id,
      name: info.name,
      sizeMb: info.size_mb,
      state: s.state === "none" && failed[info.id] ? "failed" : s.state,
      doneMb: s.state === "downloading" ? Math.round(s.downloaded / MIB) : 0,
      totalMb:
        s.state === "downloading" && s.total > 0
          ? Math.round(s.total / MIB)
          : info.size_mb,
    };
  };
  const standard = describe(standardInfo);
  // Not needed once the standard model is on disk.
  const small = standard?.state === "ready" ? undefined : describe(smallInfo);

  const download = (id: string) => {
    if (preview) return;
    setFailed((f) => {
      const next = { ...f };
      delete next[id];
      return next;
    });
    useModelStore
      .getState()
      .downloadModel(id)
      .then((ok) => {
        const done = useModelStore
          .getState()
          .models.some((m) => m.id === id && m.is_downloaded);
        if (!ok && !done) setFailed((f) => ({ ...f, [id]: true }));
      });
  };

  /** Starts whichever of the two isn't on disk or on its way. */
  const start = () => {
    for (const m of [standard, small]) {
      if (m && (m.state === "none" || m.state === "failed")) download(m.id);
    }
  };

  // Once the catalog is in: start both downloads.
  const started = useRef(false);
  useEffect(() => {
    if (preview || started.current || !standardInfo) return;
    started.current = true;
    start();
  }, [preview, standardInfo?.id]);

  // Use the small model as soon as it lands, unless a model is already usable.
  const currentReady = sources.models.some(
    (m) => m.id === current && m.is_downloaded,
  );
  useEffect(() => {
    if (preview || !small || small.state !== "ready" || !standard) return;
    if (standard.state === "ready" || currentReady) return;
    useModelStore.getState().selectModel(small.id);
    writeSwitch({ from: small.id, to: standard.id });
  }, [preview, small?.state, standard?.state, currentReady]);

  // The standard model first, or with nothing usable yet: use it.
  useEffect(() => {
    if (preview || standard?.state !== "ready" || currentReady) return;
    useModelStore.getState().selectModel(standard.id);
  }, [preview, standard?.state, currentReady]);
  useSwitchToStandard();

  return { standard, small, usable: currentReady, start, retry: download };
};

/**
 * Switches from the small model to the standard one when its download
 * finishes, during setup or after. Drops the switch if the user picked a
 * model of their own meanwhile.
 */
export const useSwitchToStandard = () => {
  const models = useModelStore((s) => s.models);
  const current = useModelStore((s) => s.currentModel);
  useEffect(() => {
    const pending = readSwitch();
    if (!pending) return;
    if (current && current !== pending.from && current !== pending.to) {
      writeSwitch(null);
      return;
    }
    const ready = models.some((m) => m.id === pending.to && m.is_downloaded);
    if (!ready) return;
    writeSwitch(null);
    if (current !== pending.to)
      useModelStore.getState().selectModel(pending.to);
  }, [models, current]);
};
