// Mode colors as "r, g, b". The command mode comes in Phase 3.
export const MODE_COLOR = {
  text: "94, 200, 242",
  custom: "231, 166, 216",
} as const;

export type Mode = keyof typeof MODE_COLOR;

/** The event the backend sends before a recording's pill is shown. */
export const MODE_EVENT = "speakbreezy-overlay-mode";

/** The mode a `MODE_EVENT` names; anything else reads as text mode. */
export const modeOf = (payload: unknown): Mode =>
  payload === "custom" ? "custom" : "text";
