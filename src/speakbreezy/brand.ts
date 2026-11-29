import tauriConfig from "../../src-tauri/tauri.conf.json";

/**
 * The app's display name. `productName` in `src-tauri/tauri.conf.json` is the
 * only place it is written; Rust reads the same value via `package_info().name`.
 */
export const APP_NAME: string = tauriConfig.productName;

/** The upstream name that the translation files still use. */
export const UPSTREAM_NAME = "Handy";

export const SOURCE_CODE_URL = "https://github.com/t-ikehara/speakbreezy";

/** Swaps the upstream name for ours in a translated string. */
export const brandText = (value: string): string =>
  value.split(UPSTREAM_NAME).join(APP_NAME);
