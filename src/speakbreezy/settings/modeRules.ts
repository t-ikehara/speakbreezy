// The custom mode page's rules (mocks/custom-modes.html). The backend checks
// the same in `speakbreezy::custom_modes::check_prompt`.

/** The LLM custom modes use: LLM correction's (`speakbreezy::llm::MODEL`). */
export const MODEL = "claude-haiku-5-5";

/** Where the transcript goes in a prompt. Without it, it never reaches the LLM. */
export const SLOT = "${output}";

/** What a new mode's prompt starts with, so the slot is never forgotten. */
export const NEW_PROMPT = `\n\n文：${SLOT}`;

export const hasSlot = (prompt: string) => prompt.includes(SLOT);

/** The prompt with the slot put on a line of its own at the end. */
export const withSlot = (prompt: string) =>
  `${prompt.replace(/\s+$/, "")}\n\n文：${SLOT}`;

/** Why a mode can't be saved, or `null` when it can. */
export const saveProblem = (
  name: string,
  prompt: string,
): "noSlot" | "noName" | null =>
  !hasSlot(prompt) ? "noSlot" : name.trim() === "" ? "noName" : null;

/** The prompt's first line that says something, to tell modes apart. */
export const summaryOf = (prompt: string) => {
  const lines = prompt
    .split("\n")
    .map((line) => line.trim())
    .filter(
      (line) =>
        line !== "" && !line.includes(SLOT) && !/^<\/?[\w-]+>$/.test(line),
    );
  // The trial modes open with the same sentence, so skip a shared opener.
  const opener = "次の文は音声入力で書き起こしたものです。";
  const first = lines[0] ?? "";
  return first.startsWith(opener) && first.length > opener.length
    ? first.slice(opener.length)
    : first;
};
