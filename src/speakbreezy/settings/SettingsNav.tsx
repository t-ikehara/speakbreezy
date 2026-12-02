// The settings window's pages on the left, with a mark where something is
// wrong, and the one-line state above every page but home
// (mocks/settings-v3.html).
import React from "react";
import { useTranslation } from "react-i18next";
import { useOsType } from "@/hooks/useOsType";
import { useSettings } from "@/hooks/useSettings";
import { formatKeyCombination } from "@/lib/utils/keyboard";
import NoticeChip from "@/components/footer/NoticeChip";
import TranscriptionStatus from "@/components/footer/TranscriptionStatus";
import { Icon, KeyCap, Mark, type IconName } from "./marks";
import { TextButton } from "./parts";
import type { SettingsPage } from "./pages";
import { useStatus, useStatusText } from "./status";

const MAIN: [SettingsPage, IconName][] = [
  ["home", "home"],
  ["history", "history"],
  ["keys", "keyboard"],
  ["mic", "mic"],
  ["model", "globe"],
  ["rules", "swap"],
  ["llm", "send"],
  ["paste", "paste"],
];

export const SettingsNav: React.FC<{
  page: SettingsPage;
  onPage: (page: SettingsPage) => void;
}> = ({ page, onPage }) => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const status = useStatus();
  const bottom: [SettingsPage, IconName][] = [
    ...(getSetting("debug_mode")
      ? [["debug", "wrench"] as [SettingsPage, IconName]]
      : []),
    ["app", "gear"],
  ];

  const item = ([p, icon]: [SettingsPage, IconName]) => {
    const on = p === page;
    const marked = status.page === p && status.mark !== "ok";
    return (
      <button
        key={p}
        type="button"
        aria-current={on ? "page" : undefined}
        onClick={() => onPage(p)}
        className={`relative my-px flex h-9 w-full cursor-pointer items-center gap-3 rounded-ctl ps-3.5 pe-2 text-start focus:outline-none focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent ${
          on
            ? "bg-sel font-semibold before:absolute before:start-0 before:top-2.5 before:h-4 before:w-[3px] before:rounded-full before:bg-accent"
            : "hover:bg-wash"
        }`}
      >
        <Icon name={icon} />
        <span className="flex-1">
          {p === "debug"
            ? t("sidebar.debug")
            : t(`speakbreezy.settings.nav.${p}`)}
        </span>
        {marked && (
          <Mark
            kind={status.mark}
            label={t(`speakbreezy.settings.mark.${status.mark}`)}
          />
        )}
      </button>
    );
  };

  return (
    <nav
      aria-label={t("speakbreezy.settings.nav.label")}
      className="flex w-46 shrink-0 flex-col px-1 pt-1.5 pb-2"
    >
      {MAIN.map(item)}
      <div className="flex-1" />
      {bottom.map(item)}
    </nav>
  );
};

/** The state in one line: ready or not, the key, the model; and where to fix it. */
export const StatusLine: React.FC<{
  page: SettingsPage;
  onPage: (page: SettingsPage) => void;
  onShowHistory: () => void;
}> = ({ page, onPage, onShowHistory }) => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const osType = useOsType();
  const status = useStatus();
  const text = useStatusText(status);
  const binding = getSetting("bindings")?.transcribe?.current_binding ?? "";
  const model = status.download?.name ?? status.modelName;
  return (
    <div
      role="status"
      className="flex min-h-10 shrink-0 flex-wrap items-center gap-x-2.5 gap-y-1.5 border-b border-line bg-card px-5 py-1.5"
    >
      <Mark kind={status.mark} />
      <b className="font-semibold">{text.short}</b>
      {binding && (
        <KeyCap small>{formatKeyCombination(binding, osType)}</KeyCap>
      )}
      {model && <span>{model}</span>}
      <span className="flex-1" />
      <TranscriptionStatus onShowHistory={onShowHistory} />
      <NoticeChip />
      {status.page && status.page !== page && (
        <TextButton onClick={() => onPage(status.page!)}>
          {t("speakbreezy.settings.status.goFix")}
        </TextButton>
      )}
    </div>
  );
};
