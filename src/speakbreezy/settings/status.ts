// The app's state as the settings window shows it: one value for the home
// title, the line above each page, the nav marks and the tray menu
// (mocks/settings-v3.html). Built from the model store and the active notices.
import { useTranslation } from "react-i18next";
import type { NoticeCode } from "@/bindings";
import { useModelStore } from "@/stores/modelStore";
import { useNoticeStore } from "@/stores/noticeStore";
import type { MarkKind } from "./marks";
import type { SettingsPage } from "./pages";

export type StatusKind =
  | "ok"
  | "noModel"
  | "downloadingUsable"
  | "downloadingUnusable"
  | "noMic"
  | "micDenied"
  | "llmFailed"
  | "rulesSkipped";

export interface Status {
  kind: StatusKind;
  mark: MarkKind;
  /** Where the fix is, when there is one. */
  page?: SettingsPage;
  /** The model in use, or null when none is. */
  modelName: string | null;
  /** The download in progress, if any. */
  download?: { name: string; downloadedMb: number; totalMb: number };
}

/** Failures first, then a download that blocks use, then warnings. */
const NOTICE_STATUS: [NoticeCode, StatusKind][] = [
  ["NoMicrophone", "noMic"],
  ["MicPermissionDenied", "micDenied"],
  ["PostProcessFailed", "llmFailed"],
  ["ReplacementsSkipped", "rulesSkipped"],
];

const MARK: Record<StatusKind, MarkKind> = {
  ok: "ok",
  noModel: "fail",
  downloadingUsable: "busy",
  downloadingUnusable: "busy",
  noMic: "fail",
  micDenied: "fail",
  llmFailed: "warn",
  rulesSkipped: "warn",
};

const PAGE: Partial<Record<StatusKind, SettingsPage>> = {
  noModel: "model",
  downloadingUnusable: "model",
  noMic: "mic",
  micDenied: "mic",
  llmFailed: "llm",
  rulesSkipped: "rules",
};

const toMb = (bytes: number) => Math.round(bytes / 1_000_000);

export const useStatus = (): Status => {
  const models = useModelStore((s) => s.models);
  const current = useModelStore((s) => s.currentModel);
  const downloading = useModelStore((s) => s.downloadingModels);
  const progress = useModelStore((s) => s.downloadProgress);
  const notices = useNoticeStore((s) => s.notices);

  const model = models.find((m) => m.id === current && m.is_downloaded);
  const downloadId = Object.keys(downloading)[0];
  const downloadInfo = models.find((m) => m.id === downloadId);
  const p = downloadId ? progress[downloadId] : undefined;
  const download = downloadInfo
    ? {
        name: downloadInfo.name,
        downloadedMb: p ? toMb(p.downloaded) : 0,
        totalMb: p?.total ? toMb(p.total) : downloadInfo.size_mb,
      }
    : undefined;

  const codes = new Set(notices.map((n) => n.code));
  const fromNotice = NOTICE_STATUS.find(([code]) => codes.has(code))?.[1];

  const kind: StatusKind = !model
    ? download
      ? "downloadingUnusable"
      : "noModel"
    : (fromNotice ?? (download ? "downloadingUsable" : "ok"));

  return {
    kind,
    mark: MARK[kind],
    page: PAGE[kind],
    modelName: model?.name ?? null,
    download,
  };
};

/** The status's title: long for the home page, short for the line above pages. */
export const useStatusText = (status: Status) => {
  const { t } = useTranslation();
  const k = `speakbreezy.settings.status.${status.kind}`;
  const vars = {
    name: status.download?.name ?? "",
    done: status.download?.downloadedMb ?? 0,
    total: status.download?.totalMb ?? 0,
  };
  return {
    title: t(`${k}.title`),
    short: t(`${k}.short`, { defaultValue: t(`${k}.title`) }),
    body: t(`${k}.body`, vars),
    action: status.page ? t(`${k}.action`) : undefined,
  };
};
