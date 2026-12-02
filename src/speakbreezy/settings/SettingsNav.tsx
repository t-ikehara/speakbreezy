// The settings window's table of contents: page names, each with its current
// value under it, and the app's state at the bottom (mocks/settings-v2.html).
import React from "react";
import { useTranslation } from "react-i18next";
import { useOsType } from "@/hooks/useOsType";
import { useSettings } from "@/hooks/useSettings";
import { useModelStore } from "@/stores/modelStore";
import { formatKeyCombination } from "@/lib/utils/keyboard";
import { BrandMascot } from "@/speakbreezy/BrandMark";
import { APP_NAME } from "@/speakbreezy/brand";

export type SettingsPage =
  | "keys"
  | "voice"
  | "models"
  | "words"
  | "llm"
  | "command"
  | "paste"
  | "history"
  | "app"
  | "debug";

/** The page the table of contents marks: the models list sits under Voice. */
const navPage = (page: SettingsPage): SettingsPage =>
  page === "models" ? "voice" : page;

const PASTE_LABELS: Record<string, string> = {
  ctrl_v: "Ctrl+V",
  ctrl_shift_v: "Ctrl+Shift+V",
  shift_insert: "Shift+Insert",
};

interface Entry {
  page: SettingsPage;
  label: string;
  value?: string;
}

export const SettingsNav: React.FC<{
  page: SettingsPage;
  onPage: (page: SettingsPage) => void;
}> = ({ page, onPage }) => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const osType = useOsType();
  const { currentModel, models } = useModelStore();
  const modelName = models.find((m) => m.id === currentModel)?.name;

  const binding = getSetting("bindings")?.transcribe?.current_binding ?? "";
  const pasteMethod = getSetting("paste_method") ?? "ctrl_v";
  const retention = getSetting("recording_retention_period");
  const pasteValue =
    PASTE_LABELS[pasteMethod] ??
    t(
      `settings.advanced.pasteMethod.options.${
        pasteMethod === "external_script" ? "externalScript" : pasteMethod
      }`,
    );
  const retentionValue =
    retention && retention !== "preserve_limit"
      ? t(`settings.debug.recordingRetention.${retention}`)
      : undefined;

  const main: Entry[] = [
    {
      page: "keys",
      label: t("speakbreezy.settings.nav.keys"),
      value: binding ? formatKeyCombination(binding, osType) : undefined,
    },
    {
      page: "voice",
      label: t("speakbreezy.settings.nav.voice"),
      value: modelName,
    },
    { page: "words", label: t("speakbreezy.settings.nav.words") },
    {
      page: "llm",
      label: t("speakbreezy.settings.nav.llm"),
      value: getSetting("post_process_enabled")
        ? t("speakbreezy.settings.on")
        : t("speakbreezy.settings.off"),
    },
    {
      page: "command",
      label: t("speakbreezy.settings.nav.command"),
      value: t("speakbreezy.settings.soon"),
    },
    {
      page: "paste",
      label: t("speakbreezy.settings.nav.paste"),
      value: pasteValue,
    },
    {
      page: "history",
      label: t("speakbreezy.settings.nav.history"),
      value: retentionValue,
    },
  ];
  const bottom: Entry[] = [
    ...(getSetting("debug_mode")
      ? [{ page: "debug" as const, label: t("sidebar.debug") }]
      : []),
    { page: "app", label: t("speakbreezy.settings.nav.app") },
  ];
  const marked = navPage(page);

  const item = (e: Entry) => {
    const on = e.page === marked;
    return (
      <button
        key={e.page}
        type="button"
        aria-current={on ? "page" : undefined}
        onClick={() => onPage(e.page)}
        className={`relative flex w-full min-h-10 flex-col justify-center rounded-md px-3 py-1 text-start text-sm cursor-pointer focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary ${
          on
            ? "bg-wash font-semibold text-text before:absolute before:start-0 before:top-2.5 before:h-[18px] before:w-[3px] before:rounded-full before:bg-background-ui"
            : "text-ink-2 hover:bg-wash"
        }`}
      >
        {e.label}
        {e.value && (
          <span className="truncate text-xs font-normal text-ink-3">
            {e.value}
          </span>
        )}
      </button>
    );
  };

  return (
    <nav className="flex h-full w-48 shrink-0 flex-col gap-0.5 border-e border-line px-2 pb-3">
      <div className="flex items-center gap-2 px-3 py-4">
        <BrandMascot className="size-6" />
        <span className="text-sm font-semibold">{APP_NAME}</span>
      </div>
      {main.map(item)}
      <div className="flex-1" />
      {bottom.map(item)}
      <div className="mt-2 border-t border-line px-3 pt-2.5 text-xs leading-relaxed text-ink-3">
        <p className="flex items-center gap-1.5 font-medium text-ink-2">
          <span className="size-1.5 rounded-full bg-ink-3" />
          {modelName
            ? t("speakbreezy.settings.ready")
            : t("speakbreezy.settings.noModel")}
        </p>
      </div>
    </nav>
  );
};
