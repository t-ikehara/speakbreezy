import { APP_NAME } from "./brand";
import { markPath } from "./logoPath";

// The logo, "a breath", on a 64×64 grid: the 32px tray drawing doubled. The
// app and tray icons are generated from the same outline
// (scripts/speakbreezy/generate-icons.ts).
const MARK = markPath({ box: [4, 16, 60, 48], wL: 16, wR: 8 });
// The app icon's plate, as in src-tauri/icons: 48px drawing scaled to 64.
const PLATE_MARK = markPath({ box: [8, 18.67, 56, 45.33], wL: 12, wR: 6.67 });

/** One-colour mark that follows the text colour (tray picture, file drop). */
export const BrandMark = ({
  width,
  height,
  className = "",
  fillClassName = "fill-text",
}: {
  width?: number | string;
  height?: number | string;
  className?: string;
  fillClassName?: string;
}) => (
  <svg
    width={width || 24}
    height={height || 24}
    viewBox="0 0 64 64"
    className={className}
    xmlns="http://www.w3.org/2000/svg"
    aria-hidden="true"
  >
    <path d={MARK} className={fillClassName} />
  </svg>
);

/** The app icon (wisteria plate, white mark), where upstream shows its mascot. */
export const BrandMascot = ({ className = "" }: { className?: string }) => (
  <svg
    viewBox="0 0 64 64"
    className={className}
    xmlns="http://www.w3.org/2000/svg"
    aria-hidden="true"
  >
    <rect width="64" height="64" rx="13.33" fill="#6C5C7F" />
    <path d={PLATE_MARK} fill="#FFFFFF" />
  </svg>
);

/** The app name as text, in place of upstream's drawn wordmark. */
export const BrandWordmark = ({
  width = 120,
  className = "",
}: {
  width?: number;
  height?: number;
  className?: string;
}) => (
  <span
    // Sized from the width upstream gives its wordmark (about 6 em for the name).
    style={{ width, fontSize: width / 6 }}
    className={`block font-semibold leading-tight tracking-tight text-text whitespace-nowrap ${className}`}
  >
    {APP_NAME}
  </span>
);
