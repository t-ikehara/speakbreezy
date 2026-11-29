import { brandText } from "./brand";

/**
 * Returns a copy of a translation tree with "Handy" swapped for our app name.
 * Done on load rather than at display time, so values put into a string
 * (paths, error details, model names) are shown as they are. The 29 locale
 * files stay identical to upstream and merge cleanly.
 */
export const brandTranslations = <T>(tree: T): T => {
  if (typeof tree === "string") {
    return brandText(tree) as T;
  }
  if (Array.isArray(tree)) {
    return tree.map(brandTranslations) as T;
  }
  if (tree && typeof tree === "object") {
    return Object.fromEntries(
      Object.entries(tree).map(([key, value]) => [
        key,
        brandTranslations(value),
      ]),
    ) as T;
  }
  return tree;
};
