import type { PostProcessorModule } from "i18next";
import { brandText } from "./brand";

/**
 * Shows our app name wherever the translation files say "Handy", so the 29
 * locale files stay identical to upstream and merge cleanly.
 */
export const brandPostProcessor: PostProcessorModule = {
  type: "postProcessor",
  name: "brand",
  process: (value: string) => brandText(value),
};
