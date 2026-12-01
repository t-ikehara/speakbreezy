// Which face the recording pill shows (mocks/overlay-v5.html).
import type { Notice } from "@/bindings";
import type { WaveState } from "./wave";

export type PillState = WaveState | "copied" | "error" | "warning";

export type SessionState =
  | "recording"
  | "transcribing"
  | "processing"
  | "notice";

export function pillStateOf(
  state: SessionState,
  captureReady: boolean,
  notice: Pick<Notice, "code" | "level"> | null,
): PillState {
  if (notice) {
    // The one notice the user acts on right away: the text is on the clipboard.
    if (notice.code === "PasteTargetChanged") return "copied";
    return notice.level === "error" ? "error" : "warning";
  }
  if (state === "transcribing") return "stt";
  if (state === "processing") return "llm";
  // The mic counts as live only once its first samples arrive.
  return captureReady ? "rec" : "prep";
}

export const showsMessage = (s: PillState) =>
  s === "copied" || s === "error" || s === "warning";

/** Only while recording does the pill wear the mode's color. */
export const isLive = (s: PillState) => s === "rec";
