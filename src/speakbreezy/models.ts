import { catalog, modelMatchesLanguage } from "@handy-computer/models";
import {
  CURATED_ASR,
  picksFor,
  type CatalogModel,
  type PickRole,
} from "@/lib/models/catalog";

/** The speech model chosen in Phase 0. Same id as `DEFAULT_MODEL` in src-tauri/src/speakbreezy/mod.rs. */
export const DEFAULT_MODEL_ID = "whisper-large-v3-turbo";

export interface ModelPick {
  model: CatalogModel;
  role: PickRole;
}

/**
 * Onboarding's and the Models page's picks, with the default model as the
 * recommended one. The package's Faster pick stays; its best and most accurate
 * ones go, since Phase 0 found the default better on technical terms (spike
 * HD-064). The package's picks are kept when the default can't be offered or
 * misses one of the languages.
 */
export const picksWithDefault = (
  languages: string[],
  offered: (model: CatalogModel) => boolean,
): ModelPick[] => {
  const model = CURATED_ASR.find((m) => m.id === DEFAULT_MODEL_ID);
  if (
    !model ||
    !offered(model) ||
    !languages.every((l) => modelMatchesLanguage(model, l))
  )
    return picksFor(languages, offered);
  const faster = catalog
    .recommend(languages)
    .find(
      (r) =>
        r.model.id !== model.id && r.roles.includes("fast") && offered(r.model),
    );
  return [
    { model, role: "pick" },
    ...(faster ? [{ model: faster.model, role: "faster" as const }] : []),
  ];
};
