// Standalone assert check (no JS unit-test runner in this repo). Run with:
//   bun src/speakbreezy/brand.test.ts
import assert from "node:assert";
import i18next from "i18next";
import tauriConfig from "../../src-tauri/tauri.conf.json";
import en from "../i18n/locales/en/translation.json";
import ja from "../i18n/locales/ja/translation.json";
import { APP_NAME, brandText } from "./brand";
import { brandTranslations } from "./i18nBrand";

assert.strictEqual(APP_NAME, tauriConfig.productName);
assert.notStrictEqual(APP_NAME, "Handy");

assert.strictEqual(
  brandText("Start Handy when I log in"),
  `Start ${APP_NAME} when I log in`,
);
assert.strictEqual(
  brandText("New in Handy v{{version}}, Handy's notes"),
  `New in ${APP_NAME} v{{version}}, ${APP_NAME}'s notes`,
);
assert.strictEqual(brandText("No name here"), "No name here");

const i18n = i18next.createInstance();
await i18n.init({
  resources: {
    en: { translation: brandTranslations(en) },
    ja: { translation: brandTranslations(ja) },
  },
  lng: "en",
  fallbackLng: "en",
  interpolation: { escapeValue: false },
});

// Every string the UI can show, in each language, comes out without "Handy".
const keys = (node: unknown, prefix = ""): string[] =>
  node && typeof node === "object"
    ? Object.entries(node).flatMap(([k, v]) =>
        keys(v, prefix ? `${prefix}.${k}` : k),
      )
    : [prefix];

for (const lng of ["en", "ja"]) {
  for (const key of keys(lng === "en" ? en : ja)) {
    const text = i18n.t(key, { lng, version: "1.0", count: 1 });
    assert.ok(!text.includes("Handy"), `${lng} ${key}: ${text}`);
  }
}

assert.strictEqual(
  i18n.t("onboarding.done.atLogin", { lng: "en" }),
  `Start ${APP_NAME} when I log in`,
);

// Values put into a string (paths, error details) are shown as they are.
assert.strictEqual(
  i18n.t("settings.models.deleteAskActive", {
    lng: "en",
    name: "C:\\Handy\\model.gguf",
  }),
  `Delete C:\\Handy\\model.gguf? ${APP_NAME} can’t transcribe until you pick another.`,
);

console.log("brand.test.ts: ok");
