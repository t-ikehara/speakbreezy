// Regenerates the app icons and tray icons from the logo, "a breath"
// (mocks/logo-b.html, 04-decisions 2026-12-02): one thick stroke rising to
// the upper right, starting heavy and ending light.
// Run: bun scripts/speakbreezy/generate-icons.ts
//
// The tray PNGs overwrite upstream's files under the same names, so tray.rs
// needs no changes.
import {
  copyFileSync,
  mkdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { markPath, type MarkSpec } from "../../src/speakbreezy/logoPath";

/** The app icon per size: the mark's box, its weights, the plate's corner. */
const APP: Record<number, MarkSpec & { r: number }> = {
  16: { box: [2, 4, 14, 12], wL: 3.5, wR: 2, r: 3 },
  24: { box: [3, 7, 21, 17], wL: 4.5, wR: 2.5, r: 5 },
  32: { box: [4, 9, 28, 23], wL: 6, wR: 3.5, r: 7 },
  48: { box: [6, 14, 42, 34], wL: 9, wR: 5, r: 10 },
  256: { box: [32, 72, 224, 184], wL: 48, wR: 28, r: 56 },
};
const PLATE = "#6C5C7F";

/** The tray mark at 64px: the 32px drawing doubled (Windows scales it down). */
const TRAY: MarkSpec = { box: [4, 16, 60, 48], wL: 16, wR: 8 };
const TRAY_SIZE = 64;

const svg = (size: number, body: string) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 ${size} ${size}">${body}</svg>\n`;

const appIcon = (size: number) => {
  const spec =
    APP[size] ??
    (() => {
      const k = size / 32;
      const a = APP[32];
      return {
        box: a.box.map((v) => v * k) as MarkSpec["box"],
        wL: a.wL * k,
        wR: a.wR * k,
        r: a.r * k,
      };
    })();
  return svg(
    size,
    `<rect width="${size}" height="${size}" rx="${spec.r}" fill="${PLATE}"/>` +
      `<path d="${markPath(spec)}" fill="#FFFFFF"/>`,
  );
};

/** The warning triangle in the bottom-right 7/16, cut out of the mark first. */
const warningBadge = (s: number, dark: boolean) => {
  const k = s / 16;
  const n = (v: number) => Math.round(v * k * 2) / 2;
  const tri = `M${n(12.5)} ${n(9)}L${n(16)} ${n(15.5)}L${n(9)} ${n(15.5)}Z`;
  const yellow = dark ? "#FFC83D" : "#E8A600";
  return {
    cut: `<path d="${tri}" stroke="#000" stroke-width="${2 * k}" stroke-linejoin="round"/>`,
    draw:
      `<path d="${tri}" fill="${yellow}" stroke="${yellow}" stroke-width="${0.8 * k}" stroke-linejoin="round"/>` +
      `<rect x="${n(12)}" y="${n(11)}" width="${n(1)}" height="${n(2.5)}" fill="#1B1B1B"/>` +
      `<rect x="${n(12)}" y="${n(14)}" width="${n(1)}" height="${n(1)}" fill="#1B1B1B"/>`,
  };
};

/** Recording: a filled dot in the mark's color, in the warning's corner. */
const recordingBadge = (s: number, fill: string) => {
  const k = s / 16;
  return {
    cut: `<circle cx="${12.5 * k}" cy="${12.5 * k}" r="${4 * k}" fill="#000"/>`,
    draw: `<circle cx="${12.5 * k}" cy="${12.5 * k}" r="${3 * k}" fill="${fill}"/>`,
  };
};

type Badge = false | "warning-dark" | "warning-light" | "recording";

/** The fill is the taskbar's text color: white on a dark one, black on a light one. */
const trayIcon = (fill: string, badge: Badge) => {
  const s = TRAY_SIZE;
  const d = markPath(TRAY);
  if (!badge) return svg(s, `<path d="${d}" fill="${fill}"/>`);
  const b =
    badge === "recording"
      ? recordingBadge(s, fill)
      : warningBadge(s, badge === "warning-dark");
  return svg(
    s,
    `<mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="${s}" height="${s}">` +
      `<rect width="${s}" height="${s}" fill="#fff"/>${b.cut}</mask>` +
      `<path d="${d}" fill="${fill}" mask="url(#m)"/>${b.draw}`,
  );
};

const root = join(import.meta.dir, "..", "..");
const sourceDir = join(root, "src-tauri", "icons", "source");
const icons = join(root, "src-tauri", "icons");
const resources = join(root, "src-tauri", "resources");
mkdirSync(sourceDir, { recursive: true });

const tauri = (args: string[]) => {
  const result = Bun.spawnSync(
    [process.execPath, "run", "tauri", "icon", ...args],
    { cwd: root, stdout: "inherit", stderr: "inherit" },
  );
  if (result.exitCode !== 0) {
    throw new Error(`tauri icon ${args.join(" ")} failed`);
  }
};

// Inside the repo (git-ignored build output), not the OS temp folder.
const work = join(root, "src-tauri", "target", "speakbreezy-icons");
/** Rasterizes an SVG file to one PNG of the given size. */
const rasterize = (source: string, size: number): Buffer => {
  rmSync(work, { recursive: true, force: true });
  tauri([source, "-o", work, "-p", String(size)]);
  const png = readFileSync(join(work, `${size}x${size}.png`));
  rmSync(work, { recursive: true, force: true });
  return png;
};

// Every platform's icon from the 1024px drawing.
const appSource = join(sourceDir, "app-icon.svg");
writeFileSync(appSource, appIcon(1024));
tauri([appSource, "-o", icons]);

// Windows' .ico again, from the drawing made for each size, so 16 to 48
// keep their own weights instead of a scaled-down 1024.
const icoSizes = [16, 24, 32, 48, 256];
const pngs = icoSizes.map((size) => {
  const file = join(sourceDir, `app-icon-${size}.svg`);
  writeFileSync(file, appIcon(size));
  return rasterize(file, size);
});
const header = Buffer.alloc(6 + 16 * pngs.length);
header.writeUInt16LE(0, 0);
header.writeUInt16LE(1, 2);
header.writeUInt16LE(pngs.length, 4);
let offset = header.length;
pngs.forEach((png, i) => {
  const size = icoSizes[i];
  const at = 6 + 16 * i;
  header.writeUInt8(size >= 256 ? 0 : size, at);
  header.writeUInt8(size >= 256 ? 0 : size, at + 1);
  header.writeUInt8(0, at + 2);
  header.writeUInt8(0, at + 3);
  header.writeUInt16LE(1, at + 4);
  header.writeUInt16LE(32, at + 6);
  header.writeUInt32LE(png.length, at + 8);
  header.writeUInt32LE(offset, at + 12);
  offset += png.length;
});
writeFileSync(join(icons, "icon.ico"), Buffer.concat([header, ...pngs]));

// Tray: white on a dark taskbar, black on a light one, the plate's color on
// Linux's "colored" theme. Recording adds a dot, so it shows even with the
// recording pill turned off; transcribing is short and keeps the idle picture.
const tray: Record<string, string> = {
  "tray_idle.svg": trayIcon("#FFFFFF", false),
  "tray_idle_dark.svg": trayIcon("#1B1B1B", false),
  "tray_idle_warning.svg": trayIcon("#FFFFFF", "warning-dark"),
  "tray_idle_warning_dark.svg": trayIcon("#1B1B1B", "warning-light"),
  "tray_recording.svg": trayIcon("#FFFFFF", "recording"),
  "tray_recording_dark.svg": trayIcon("#1B1B1B", "recording"),
  "handy.svg": trayIcon(PLATE, false),
  "handy_warning.svg": trayIcon(PLATE, "warning-light"),
  "recording.svg": trayIcon(PLATE, "recording"),
};
const sameAsIdle: Record<string, string> = {
  "tray_transcribing.png": "tray_idle.png",
  "tray_transcribing_dark.png": "tray_idle_dark.png",
  "transcribing.png": "handy.png",
};
for (const [name, content] of Object.entries(tray)) {
  const file = join(sourceDir, name);
  writeFileSync(file, content);
  writeFileSync(
    join(resources, name.replace(".svg", ".png")),
    rasterize(file, TRAY_SIZE),
  );
}
for (const [name, from] of Object.entries(sameAsIdle)) {
  copyFileSync(join(resources, from), join(resources, name));
}
