/** The standard list as the backend sends it (`speakbreezy::standard`). */
export interface Rule {
  from: string;
  to: string;
  on: boolean;
}
export interface Term {
  term: string;
  on: boolean;
}
export interface Genre {
  id: string;
  on: boolean;
  rules: Rule[];
  terms: Term[];
}
export interface List {
  genres: Genre[];
}
export type ItemKind = "genre" | "rule" | "term";

/** How many items take effect (their genre and they are on), of all. */
export function counts(list: List): { on: number; total: number } {
  let on = 0;
  let total = 0;
  for (const g of list.genres) {
    const items = [...g.rules, ...g.terms];
    total += items.length;
    if (g.on) on += items.filter((i) => i.on).length;
  }
  return { on, total };
}

/** A few of a genre's terms, to show what it is about. */
export function examples(genre: Genre, max = 3): string[] {
  return genre.terms.slice(0, max).map((t) => t.term);
}

/**
 * The list with one genre, rule or term turned on or off, as the backend
 * would answer (for the onboarding preview, which saves nothing). A rule or
 * term turns on or off wherever it appears, since what is off is kept by key.
 */
export function withItem(
  list: List,
  kind: ItemKind,
  key: string,
  on: boolean,
): List {
  return {
    genres: list.genres.map((g) => ({
      ...g,
      on: kind === "genre" && g.id === key ? on : g.on,
      rules: g.rules.map((r) =>
        kind === "rule" && r.from === key ? { ...r, on } : r,
      ),
      terms: g.terms.map((t) =>
        kind === "term" && t.term === key ? { ...t, on } : t,
      ),
    })),
  };
}
