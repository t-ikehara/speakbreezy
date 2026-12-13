// The app's state as the settings window shows it: one value for the home
// title and the line above each page, and a mark for each page with
// something to fix (mocks/settings-v3.html). Built from the model store and
// the active notices.
import { useTranslation } from "react-i18next";
import type { NoticeCode } from "@/bindings";
import { BYTES_PER_MB } from "@/lib/utils/format";
import { useModelStore } from "@/stores/modelStore";
import { useNoticeStore } from "@/stores/noticeStore";
import type { MarkKind } from "./marks";
import type { SettingsPage } from "./pages";

export type StatusKind =
  | "checking"
  | "ok"
  | "noModel"
  | "modelFailed"
  | "downloadingUsable"
  | "downloadingUnusable"
  | "noMic"
  | "micDenied"
  | "llmFailed"
  | "customFailed"
  | "rulesSkipped";

export interface Status {
  kind: StatusKind;
  mark: MarkKind;
  /** Where the fix is, when there is one. */
  page?: SettingsPage;
  /** A mark for every page with something on it, not only the main one. */
  pageMarks: Partial<Record<SettingsPage, MarkKind>>;
  /** The model in use, or null when none is. */
  modelName: string | null;
  /** The download in progress, if any. */
  download?: { name: string; downloadedMb: number; totalMb: number };
}

/** Notices that set the state, failures before warnings. */
const NOTICE_STATUS: [NoticeCode, StatusKind][] = [
  ["ModelLoadFailed", "modelFailed"],
  ["NoMicrophone", "noMic"],
  ["MicPermissionDenied", "micDenied"],
  ["LlmCorrectionFailed", "llmFailed"],
  ["PostProcessFailed", "customFailed"],
  ["ReplacementsSkipped", "rulesSkipped"],
];

const MARK: Record<StatusKind, MarkKind> = {
  checking: "busy",
  ok: "ok",
  noModel: "fail",
  modelFailed: "fail",
  downloadingUsable: "busy",
  downloadingUnusable: "busy",
  noMic: "fail",
  micDenied: "fail",
  llmFailed: "warn",
  customFailed: "warn",
  rulesSkipped: "warn",
};

const PAGE: Partial<Record<StatusKind, SettingsPage>> = {
  noModel: "model",
  modelFailed: "model",
  downloadingUnusable: "model",
  noMic: "mic",
  micDenied: "mic",
  llmFailed: "llm",
  customFailed: "custom",
  rulesSkipped: "rules",
};

const toMb = (bytes: number) => Math.round(bytes / BYTES_PER_MB);

export const useStatus = (): Status => {
  const initialized = useModelStore((s) => s.initialized);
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
  const fromNotices = NOTICE_STATUS.filter(([code]) => codes.has(code)).map(
    ([, kind]) => kind,
  );

  const kind: StatusKind = !initialized
    ? "checking"
    : !model
      ? download
        ? "downloadingUnusable"
        : "noModel"
      : (fromNotices[0] ?? (download ? "downloadingUsable" : "ok"));

  const pageMarks: Status["pageMarks"] = {};
  const markPage = (k: StatusKind) => {
    const page = PAGE[k];
    if (page && !pageMarks[page]) pageMarks[page] = MARK[k];
  };
  markPage(kind);
  fromNotices.forEach(markPage);
  if (download && !pageMarks.model) pageMarks.model = "busy";

  return {
    kind,
    mark: MARK[kind],
    page: PAGE[kind],
    pageMarks,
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
