// Regenerates the app icons and tray icons from the logo drawn below.
// Run: bun scripts/speakbreezy/generate-icons.ts
//
// The tray PNGs overwrite upstream's files under the same names, so tray.rs
// needs no changes. The shapes match src/speakbreezy/BrandMark.tsx.
import { mkdirSync, copyFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";

const BUBBLE =
  "M20 8H44A14 14 0 0 1 58 22V32A14 14 0 0 1 44 46H28L13 56L17 45.5A14 14 0 0 1 6 32V22A14 14 0 0 1 20 8Z";
const BREEZE = ["M15 23H37A5 5 0 1 0 32 18", "M15 31H45A5 5 0 1 1 40 36"];
const GRADIENT = `<linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#5EC8F2"/><stop offset="1" stop-color="#3A6FD8"/></linearGradient>`;

const breezeCuts = BREEZE.map(
  (d) =>
    `<path d="${d}" fill="none" stroke="#000" stroke-width="4.5" stroke-linecap="round"/>`,
).join("");

// The bubble with the breeze lines cut out; `badge` also cuts room for a "!".
const bubbleMask = (badge: boolean) =>
  `<mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="64" height="64">` +
  `<path d="${BUBBLE}" fill="#fff"/>${breezeCuts}` +
  (badge ? `<circle cx="50" cy="50" r="14" fill="#000"/>` : "") +
  `</mask>`;

const badgeMark = (fill: string) =>
  `<mask id="b" maskUnits="userSpaceOnUse" x="0" y="0" width="64" height="64">` +
  `<circle cx="50" cy="50" r="11" fill="#fff"/>` +
  `<rect x="48.4" y="42.5" width="3.2" height="9" rx="1.6" fill="#000"/>` +
  `<circle cx="50" cy="55.3" r="1.9" fill="#000"/></mask>` +
  `<rect width="64" height="64" mask="url(#b)" fill="${fill}"/>`;

const svg = (body: string, size = 64) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 ${size} ${size}">${body}</svg>\n`;

const trayIcon = (fill: string, badgeFill?: string) =>
  svg(
    `<defs>${GRADIENT}${bubbleMask(!!badgeFill)}</defs>` +
      `<rect width="64" height="64" mask="url(#m)" fill="${fill}"/>` +
      (badgeFill ? badgeMark(badgeFill) : ""),
  );

const appIcon = svg(
  `<defs>${GRADIENT.replace('id="g"', 'id="bg"')}${bubbleMask(false)}</defs>` +
    `<rect x="48" y="48" width="928" height="928" rx="200" fill="url(#bg)"/>` +
    `<g transform="translate(176 176) scale(10.5)">` +
    `<rect width="64" height="64" mask="url(#m)" fill="#fff"/></g>`,
  1024,
);

const root = join(import.meta.dir, "..", "..");
const sourceDir = join(root, "src-tauri", "icons", "source");
const resources = join(root, "src-tauri", "resources");
mkdirSync(sourceDir, { recursive: true });

const sources: Record<string, string> = {
  "app-icon.svg": appIcon,
  // Dark taskbar: white. Light taskbar: black. Colored: the logo's blue.
  "tray_idle.svg": trayIcon("#fff"),
  "tray_idle_dark.svg": trayIcon("#000"),
  "tray_idle_warning.svg": trayIcon("#fff", "#fff"),
  "tray_idle_warning_dark.svg": trayIcon("#000", "#000"),
  "handy.svg": trayIcon("url(#g)"),
  "handy_warning.svg": trayIcon("url(#g)", "#F59E0B"),
};
for (const [name, content] of Object.entries(sources)) {
  writeFileSync(join(sourceDir, name), content);
}

const tauri = (args: string[]) => {
  const result = Bun.spawnSync(
    [process.execPath, "run", "tauri", "icon", ...args],
    {
      cwd: root,
      stdout: "inherit",
      stderr: "inherit",
    },
  );
  if (result.exitCode !== 0) {
    throw new Error(`tauri icon ${args.join(" ")} failed`);
  }
};

tauri([
  join(sourceDir, "app-icon.svg"),
  "-o",
  join(root, "src-tauri", "icons"),
]);

const work = join(tmpdir(), "speakbreezy-tray-icons");
for (const name of Object.keys(sources).filter((n) => n !== "app-icon.svg")) {
  rmSync(work, { recursive: true, force: true });
  tauri([join(sourceDir, name), "-o", work, "-p", "64"]);
  copyFileSync(
    join(work, "64x64.png"),
    join(resources, name.replace(".svg", ".png")),
  );
}
rmSync(work, { recursive: true, force: true });
