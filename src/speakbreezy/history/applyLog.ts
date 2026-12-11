import type { ApplyLog, RuleHit } from "@/bindings";

/** How a changed part of the text is marked. */
export type MarkKind = "rule" | "llm" | "gone";

/** A run of the text, marked when a rule, the LLM or filler removal made it. */
export type Segment = { text: string; kind?: MarkKind };

/** A word to mark, at most `times` times. */
export type Mark = { word: string; kind: MarkKind; times: number };

/**
 * The text cut into runs, each mark taking its first free occurrences,
 * longest words first so a short one doesn't split a longer one.
 */
export function segments(text: string, marks: Mark[]): Segment[] {
  const taken: { start: number; end: number; kind: MarkKind }[] = [];
  const sorted = [...marks]
    .filter((m) => m.word.length > 0 && m.times > 0)
    .sort((a, b) => b.word.length - a.word.length);
  for (const mark of sorted) {
    let left = mark.times;
    let from = 0;
    while (left > 0) {
      const start = text.indexOf(mark.word, from);
      if (start < 0) break;
      const end = start + mark.word.length;
      from = start + 1;
      if (taken.some((t) => start < t.end && t.start < end)) continue;
      taken.push({ start, end, kind: mark.kind });
      left -= 1;
    }
  }
  taken.sort((a, b) => a.start - b.start);
  const out: Segment[] = [];
  let at = 0;
  for (const t of taken) {
    if (t.start > at) out.push({ text: text.slice(at, t.start) });
    out.push({ text: text.slice(t.start, t.end), kind: t.kind });
    at = t.end;
  }
  if (at < text.length) out.push({ text: text.slice(at) });
  return out;
}

function count<T>(items: T[], key: (item: T) => string): Map<string, number> {
  const counts = new Map<string, number>();
  for (const item of items) {
    const k = key(item);
    counts.set(k, (counts.get(k) ?? 0) + 1);
  }
  return counts;
}

function toMarks(counts: Map<string, number>, kind: MarkKind): Mark[] {
  return [...counts].map(([word, times]) => ({ word, kind, times }));
}

const changes = (log: ApplyLog) => log.rules.flatMap((r) => r.changes);

const applied = (log: ApplyLog) =>
  log.llm.kind === "sent" && log.llm.result.kind === "corrected"
    ? log.llm.result.applied
    : [];

/** What to mark in the text that was pasted. */
export function pastedMarks(log: ApplyLog): Mark[] {
  return [
    ...toMarks(
      count(changes(log), (c) => c.after),
      "rule",
    ),
    ...toMarks(
      count(applied(log), (p) => p.to),
      "llm",
    ),
  ];
}

/** What to mark in the text as it was heard. */
export function heardMarks(log: ApplyLog): Mark[] {
  return [
    ...toMarks(
      count(changes(log), (c) => c.before),
      "rule",
    ),
    ...toMarks(
      count(applied(log), (p) => p.from),
      "llm",
    ),
    ...toMarks(
      count(log.fillers, (f) => f),
      "gone",
    ),
  ];
}

/** The closed summary: rules' changes, LLM fixes, and what was recorded
 * (the pairs the record takes and the words left uncorrected). */
export function summary(log: ApplyLog): {
  rules: number;
  llm: number;
  recorded: number;
} {
  const fixed = applied(log).length;
  return {
    rules: changes(log).length,
    llm: fixed,
    recorded: log.learned.length + log.unfixed.length,
  };
}

/** Where a rule came from, as the history names it. */
export type Layer =
  | { kind: "user"; file: string; line: number }
  | { kind: "standard"; genre: string }
  | { kind: "other"; file: string; line: number };

export function layer(hit: RuleHit): Layer {
  const standard = /^standard\/([^/]+)\//.exec(hit.file);
  if (standard) return { kind: "standard", genre: standard[1] };
  const user = /^user\/(.+)$/.exec(hit.file);
  if (user) return { kind: "user", file: user[1], line: hit.line };
  return { kind: "other", file: hit.file, line: hit.line };
}

const APPS: Record<string, string> = {
  code: "VS Code",
  windowsterminal: "Windows Terminal",
  msedge: "Edge",
  chrome: "Chrome",
  firefox: "Firefox",
  slack: "Slack",
  explorer: "Explorer",
  notepad: "Notepad",
  cursor: "Cursor",
  powershell: "PowerShell",
  pwsh: "PowerShell",
  cmd: "Command Prompt",
};

/** A process's name as people know the app, or its file name without .exe. */
export function appName(process: string | null): string | null {
  if (!process) return null;
  const base = process.replace(/\.exe$/i, "");
  return APPS[base.toLowerCase()] ?? base;
}

/** The times in milliseconds: the parts and what's left over. */
export function times(log: ApplyLog): {
  total: number | null;
  transcribe: number;
  llm: number | null;
  other: number | null;
} {
  const { transcribeMs, llmMs, totalMs } = log.timings;
  const other =
    totalMs === null
      ? null
      : Math.max(0, totalMs - transcribeMs - (llmMs ?? 0));
  return {
    total: totalMs,
    transcribe: transcribeMs,
    llm: llmMs,
    other,
  };
}

/** Seconds with one decimal. */
export const seconds = (ms: number) => (ms / 1000).toFixed(1);
