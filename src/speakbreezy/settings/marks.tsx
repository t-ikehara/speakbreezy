// The settings window's icons, state marks and mode chips (mocks/settings-v3.html).
// SVG, so they don't depend on Segoe Fluent Icons being installed.
import React from "react";
import { useTranslation } from "react-i18next";

const ICONS = {
  home: <path d="M2.5 7.5 8 2.5l5.5 5v6H10v-4H6v4H2.5z" />,
  history: (
    <>
      <circle cx="8" cy="8" r="5.75" />
      <path d="M8 4.8V8l2.3 1.4" />
    </>
  ),
  keyboard: (
    <>
      <rect x="1.5" y="4" width="13" height="8" rx="1.5" />
      <path d="M4 6.6h.01M6.7 6.6h.01M9.3 6.6h.01M12 6.6h.01M4 9.4h.01M12 9.4h.01M6.4 9.4h3.2" />
    </>
  ),
  mic: (
    <>
      <rect x="6" y="1.5" width="4" height="7.5" rx="2" />
      <path d="M3.5 7.5a4.5 4.5 0 0 0 9 0M8 12v2.5M5.5 14.5h5" />
    </>
  ),
  globe: (
    <>
      <circle cx="8" cy="8" r="5.75" />
      <path d="M2.3 8h11.4M8 2.3c-2.3 2-2.3 9.4 0 11.4M8 2.3c2.3 2 2.3 9.4 0 11.4" />
    </>
  ),
  swap: (
    <path d="M2.5 5.5h10M10 3l2.5 2.5L10 8M13.5 10.5h-10M6 8l-2.5 2.5L6 13" />
  ),
  send: (
    <path d="M2 4.5h6.5M2 8h4M2 11.5h6.5M9.5 10.5l4.2-4.2M10.2 6h3.8v3.8" />
  ),
  paste: (
    <>
      <rect x="3" y="3" width="10" height="11" rx="1.5" />
      <path d="M6 3V1.8h4V3M5.5 7.5h5M5.5 10.5h3" />
    </>
  ),
  gear: (
    <>
      <circle cx="8" cy="8" r="2.2" />
      <path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4" />
    </>
  ),
  modes: (
    <>
      <path d="M2.5 4h4M9.5 4h4M2.5 8h7M12.5 8h1M2.5 12h2M7.5 12h6" />
      <circle cx="8" cy="4" r="1.5" />
      <circle cx="11" cy="8" r="1.5" />
      <circle cx="6" cy="12" r="1.5" />
    </>
  ),
  plus: <path d="M8 3v10M3 8h10" />,
  trash: (
    <path d="M2.5 4.5h11M6 4.5V3h4v1.5M4 4.5l.7 9h6.6l.7-9M6.7 7v4.5M9.3 7v4.5" />
  ),
  wrench: (
    <path d="M10.5 2.5a3 3 0 0 0-3 4l-5 5 2 2 5-5a3 3 0 0 0 4-3l-2 1.5L10 5.5z" />
  ),
  chevronRight: <path d="M6 3.5 10.5 8 6 12.5" />,
  chevronDown: <path d="M3.5 6 8 10.5 12.5 6" />,
  open: <path d="M9 2.5h4.5V7M13.5 2.5l-6 6M11.5 9.5v4h-9v-9h4" />,
} as const;

export type IconName = keyof typeof ICONS;

/** A 16px line icon (1.3 stroke) in the text color. */
export const Icon: React.FC<{ name: IconName; size?: 12 | 16 }> = ({
  name,
  size = 16,
}) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 16 16"
    aria-hidden="true"
    className="shrink-0"
    fill="none"
    stroke="currentColor"
    strokeWidth={1.3}
    strokeLinecap="round"
    strokeLinejoin="round"
  >
    {ICONS[name]}
  </svg>
);

export type MarkKind =
  | "ok"
  | "busy"
  | "warn"
  | "fail"
  | "lock"
  | "yes"
  | "no"
  | "copied";

const MARKS: Record<MarkKind, React.ReactNode> = {
  ok: (
    <>
      <circle cx="12" cy="12" r="10" fill="var(--color-text)" />
      <path
        d="m7.2 12.4 3.2 3.2 6.4-6.8"
        fill="none"
        stroke="var(--color-background)"
        strokeWidth="2.2"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </>
  ),
  busy: (
    <>
      <circle
        cx="12"
        cy="12"
        r="9"
        fill="none"
        stroke="var(--color-line-strong)"
        strokeWidth="3"
      />
      <path
        className="origin-center animate-spin motion-reduce:animate-none [animation-duration:1.6s]"
        d="M12 3a9 9 0 0 1 9 9"
        fill="none"
        stroke="var(--color-text)"
        strokeWidth="3"
        strokeLinecap="round"
      />
    </>
  ),
  warn: (
    <>
      <path
        d="M12 2.5 22.5 21h-21z"
        fill="var(--sb-warn-mark)"
        stroke="var(--sb-warn-edge)"
        strokeWidth="1.5"
        strokeLinejoin="round"
      />
      <path
        d="M12 9v5.5"
        stroke="#1b1b1b"
        strokeWidth="2.2"
        strokeLinecap="round"
      />
      <circle cx="12" cy="17.6" r="1.3" fill="#1b1b1b" />
    </>
  ),
  fail: (
    <>
      <path
        d="M7.9 2h8.2L22 7.9v8.2L16.1 22H7.9L2 16.1V7.9z"
        fill="var(--color-error)"
      />
      <path
        d="m8.2 8.2 7.6 7.6m0-7.6-7.6 7.6"
        stroke="var(--color-on-ui)"
        strokeWidth="2.2"
        strokeLinecap="round"
      />
    </>
  ),
  lock: (
    <>
      <rect
        x="4.5"
        y="10.5"
        width="15"
        height="11"
        rx="2"
        fill="var(--color-text)"
      />
      <path
        d="M8 10.5V7.5a4 4 0 0 1 8 0v3"
        fill="none"
        stroke="var(--color-text)"
        strokeWidth="2.2"
      />
    </>
  ),
  yes: (
    <path
      d="m5 12.5 4.5 4.5L19 7"
      fill="none"
      stroke="var(--color-text)"
      strokeWidth="2.6"
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  ),
  no: (
    <>
      <circle
        cx="12"
        cy="12"
        r="9"
        fill="none"
        stroke="var(--color-text)"
        strokeWidth="2.2"
      />
      <path
        d="m5.8 5.8 12.4 12.4"
        stroke="var(--color-text)"
        strokeWidth="2.2"
      />
    </>
  ),
  copied: (
    <>
      <rect
        x="8"
        y="8"
        width="12"
        height="13"
        rx="2"
        fill="none"
        stroke="var(--color-text)"
        strokeWidth="2.2"
      />
      <path
        d="M15.5 4.5h-9a2 2 0 0 0-2 2v10"
        fill="none"
        stroke="var(--color-text)"
        strokeWidth="2.2"
        strokeLinecap="round"
      />
    </>
  ),
};

/**
 * A state mark that differs in shape, not only color: ink circle and check
 * (ready), broken ring (in progress), yellow triangle (warning), red octagon
 * (failed), lock (a promise that can't be changed).
 */
export const Mark: React.FC<{
  kind: MarkKind;
  size?: 16 | 40;
  /** Read out when the mark stands for something the text doesn't say. */
  label?: string;
}> = ({ kind, size = 16, label }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 24 24"
    className="shrink-0"
    {...(label
      ? { role: "img", "aria-label": label }
      : { "aria-hidden": true })}
  >
    {MARKS[kind]}
  </svg>
);

export type Mode = "text" | "cmd" | "shell";

const MODE_COLOR: Record<Mode, string> = {
  text: "text-mode-text",
  cmd: "text-mode-cmd",
  shell: "text-mode-shell",
};

/** What the ! shell mode puts in front of the text: a character, not a word. */
const BANG = "!";

const ModeGlyph: React.FC<{ mode: Mode }> = ({ mode }) => {
  if (mode === "shell") {
    // The "!" the mode types, in the terminal's monospace: not a warning sign.
    return (
      <span
        aria-hidden="true"
        className="inline-flex h-3 items-end gap-px font-sb-mono text-[12px] leading-3"
      >
        {BANG}
        <i className="mb-px block h-px w-1.5 bg-current" />
      </span>
    );
  }
  return (
    <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
      <path
        d={
          mode === "text"
            ? "M2.7 1.8h6.6a1.5 1.5 0 0 1 1.5 1.5v5.4a1.5 1.5 0 0 1-1.5 1.5H2.7a1.5 1.5 0 0 1-1.5-1.5V3.3a1.5 1.5 0 0 1 1.5-1.5zM3.6 4.9h4.8M3.6 7.3h2.8"
            : "M1.5 2.5 5 6 1.5 9.5M6.5 10h4"
        }
        fill="none"
        stroke="currentColor"
        strokeWidth="1.7"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
};

const useModeName = (mode: Mode) => {
  const { t } = useTranslation();
  return t(`speakbreezy.settings.mode.${mode}`);
};

/** The large mode capsule (glyph and name), only on the Keys page. */
export const ModeCapsule: React.FC<{ mode: Mode }> = ({ mode }) => (
  <span
    className={`inline-flex h-6 shrink-0 items-center gap-1.5 whitespace-nowrap rounded-full border border-chip-line bg-pill ps-2 pe-2.5 text-sb-caption font-semibold ${MODE_COLOR[mode]}`}
  >
    <ModeGlyph mode={mode} />
    {useModeName(mode)}
  </span>
);

/** The small mode chip (glyph only), beside ordinary text. */
export const ModeChip: React.FC<{ mode: Mode }> = ({ mode }) => {
  const { t } = useTranslation();
  const name = useModeName(mode);
  return (
    <span
      role="img"
      aria-label={t("speakbreezy.settings.mode.label", { name })}
      className={`inline-flex h-[18px] min-w-[26px] shrink-0 items-center justify-center rounded-full border border-chip-line bg-pill px-1.5 ${MODE_COLOR[mode]}`}
    >
      <ModeGlyph mode={mode} />
    </span>
  );
};

/** A key as a keycap. */
export const KeyCap: React.FC<{
  children: React.ReactNode;
  small?: boolean;
}> = ({ children, small }) => (
  <kbd
    className={`inline-flex items-center justify-center whitespace-nowrap rounded-ctl border border-line-strong border-b-2 bg-card font-sb text-sb-caption font-semibold ${
      small ? "h-5 min-w-[22px] px-1.5" : "h-[26px] min-w-7 px-2"
    }`}
  >
    {children}
  </kbd>
);
