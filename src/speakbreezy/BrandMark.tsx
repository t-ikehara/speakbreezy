import { useId } from "react";
import { APP_NAME } from "./brand";

// A speech bubble with two breeze lines cut out of it, on a 64×64 grid.
// The same shapes are in `src-tauri/icons/source/*.svg`, which the app and
// tray icons are generated from.
export const BUBBLE_PATH =
  "M20 8H44A14 14 0 0 1 58 22V32A14 14 0 0 1 44 46H28L13 56L17 45.5A14 14 0 0 1 6 32V22A14 14 0 0 1 20 8Z";
export const BREEZE_PATHS = [
  "M15 23H37A5 5 0 1 0 32 18",
  "M15 31H45A5 5 0 1 1 40 36",
];

const BubbleMask = ({ id }: { id: string }) => (
  <mask id={id} maskUnits="userSpaceOnUse" x="0" y="0" width="64" height="64">
    <path d={BUBBLE_PATH} fill="#fff" />
    {BREEZE_PATHS.map((d) => (
      <path
        key={d}
        d={d}
        fill="none"
        stroke="#000"
        strokeWidth="4.5"
        strokeLinecap="round"
      />
    ))}
  </mask>
);

/** One-colour mark that follows the text colour (sidebar, file drop). */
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
}) => {
  const maskId = useId().replace(/:/g, "");
  return (
    <svg
      width={width || 24}
      height={height || 24}
      viewBox="0 0 64 64"
      className={className}
      xmlns="http://www.w3.org/2000/svg"
      aria-hidden="true"
    >
      <BubbleMask id={maskId} />
      <rect
        width="64"
        height="64"
        mask={`url(#${maskId})`}
        className={fillClassName}
      />
    </svg>
  );
};

/** The coloured mark used where upstream shows its mascot. */
export const BrandMascot = ({ className = "" }: { className?: string }) => {
  const maskId = useId().replace(/:/g, "");
  const gradientId = useId().replace(/:/g, "");
  return (
    <svg
      viewBox="0 0 64 64"
      className={className}
      xmlns="http://www.w3.org/2000/svg"
      aria-hidden="true"
    >
      <defs>
        <linearGradient id={gradientId} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#5EC8F2" />
          <stop offset="1" stopColor="#3A6FD8" />
        </linearGradient>
      </defs>
      <BubbleMask id={maskId} />
      <rect
        width="64"
        height="64"
        mask={`url(#${maskId})`}
        fill={`url(#${gradientId})`}
      />
    </svg>
  );
};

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
