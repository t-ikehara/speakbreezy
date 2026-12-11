import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import {
  commands,
  type ApplyLog,
  type HistoryEntry,
  type LearnedList,
  type LlmLog,
  type PasteLog,
  type UnfixedList,
} from "@/bindings";
import { Button } from "@/components/ui/Button";
import { Input } from "@/components/ui/Input";
import { Mark } from "../settings/marks";
import { Band, TextButton } from "../settings/parts";
import { describeRegistered, type Said } from "../settings/UnfixedList";
import {
  appName,
  heardMarks,
  layer,
  pastedMarks,
  seconds,
  segments,
  summary,
  times,
  type MarkKind,
} from "./applyLog";

const KEY = "speakbreezy.history.log";
const LEARNED = "speakbreezy.settings.rules.learned";
const UNFIXED = "speakbreezy.settings.rules.unfixed";
const STANDARD = "speakbreezy.standard";

/** Which text an entry shows. */
export type TextView = "pasted" | "heard";

/** Opens the replacement rules page, from a rule's line in the log. */
export const GoToRules = createContext<(() => void) | null>(null);

/** Whether the log is open and which text it shows, for one entry. */
export function useApplyLogView() {
  const [open, setOpen] = useState(false);
  const [view, setView] = useState<TextView>("pasted");
  return { open, setOpen, view: open ? view : "pasted", setView };
}

/** What was pasted (the LLM's correction when there was one), or heard. */
export function shownText(entry: HistoryEntry, view: TextView): string {
  if (view === "heard" && entry.apply_log) return entry.apply_log.heard;
  return entry.post_processed_text ?? entry.transcription_text;
}

const MARK_CLASS: Record<MarkKind, string> = {
  rule: "border-b-2 border-solid border-ink-2",
  llm: "border-b-2 border-dotted border-accent",
  gone: "text-ink-3 line-through",
};

/** The entry's text, with the changed parts marked while the log is open. */
export const EntryText: React.FC<{
  entry: HistoryEntry;
  view: TextView;
  marked: boolean;
}> = ({ entry, view, marked }) => {
  const text = shownText(entry, view);
  const log = entry.apply_log;
  if (!marked || !log) return <>{text}</>;
  const marks = view === "heard" ? heardMarks(log) : pastedMarks(log);
  return (
    <>
      {segments(text, marks).map((s, i) =>
        s.kind ? (
          <mark
            key={i}
            className={`bg-transparent text-inherit not-italic ${MARK_CLASS[s.kind]}`}
          >
            {s.text}
          </mark>
        ) : (
          <React.Fragment key={i}>{s.text}</React.Fragment>
        ),
      )}
    </>
  );
};

/** One labelled row of the log. */
const LogRow: React.FC<{ label: string; children: React.ReactNode }> = ({
  label,
  children,
}) => (
  <div className="flex gap-3 py-1.5">
    <div className="w-28 shrink-0 text-ink-2">{label}</div>
    <div className="min-w-0 flex-1 space-y-1">{children}</div>
  </div>
);

/** A line of a row, with a note under it and an action on the right. */
const Line: React.FC<{
  children: React.ReactNode;
  note?: React.ReactNode;
  action?: React.ReactNode;
  dim?: boolean;
}> = ({ children, note, action, dim }) => (
  <div className="flex items-start gap-3">
    <div className={`min-w-0 flex-1 break-words ${dim ? "text-ink-2" : ""}`}>
      {children}
      {note && <span className="block text-sb-caption text-ink-2">{note}</span>}
    </div>
    {action}
  </div>
);

/** The words of a list, joined the way the language joins them. */
function useJoin() {
  const { t } = useTranslation();
  return (words: string[]) => words.join(t(`${KEY}.listSeparator`));
}

const RulesRow: React.FC<{ log: ApplyLog }> = ({ log }) => {
  const { t } = useTranslation();
  const goToRules = useContext(GoToRules);
  const quoted = log.fillers.map((f) => t(`${KEY}.quoted`, { word: f }));
  return (
    <LogRow label={t(`${KEY}.rows.rules`)}>
      {log.rules.length === 0 && log.fillers.length === 0 && (
        <Line dim>{t(`${KEY}.none`)}</Line>
      )}
      {log.rules.map((hit, i) => {
        const where = layer(hit);
        const [first] = hit.changes;
        const pair = t(`${KEY}.pair`, {
          from: first?.before ?? hit.from,
          to: first?.after ?? hit.to,
        });
        return (
          <Line
            key={i}
            note={
              where.kind === "standard"
                ? t(`${KEY}.layerStandard`, {
                    genre: t(`${STANDARD}.genres.${where.genre}`, {
                      defaultValue: where.genre,
                    }),
                  })
                : t(
                    where.kind === "user"
                      ? `${KEY}.layerUser`
                      : `${KEY}.layerOther`,
                    { file: where.file, line: where.line },
                  )
            }
            action={
              where.kind === "standard" ? (
                goToRules && (
                  <TextButton onClick={goToRules}>
                    {t(`${KEY}.standardList`)}
                  </TextButton>
                )
              ) : (
                <TextButton onClick={() => void commands.openAppDataDir()}>
                  {t(`${KEY}.openFolder`)}
                </TextButton>
              )
            }
          >
            {pair}
            {hit.changes.length > 1 &&
              t(`${KEY}.places`, { count: hit.changes.length })}
          </Line>
        );
      })}
      {quoted.length > 0 && (
        <Line dim>{t(`${KEY}.fillers`, { words: quoted.join("") })}</Line>
      )}
    </LogRow>
  );
};

function sentLine(
  t: (key: string, options?: Record<string, unknown>) => string,
  llm: Extract<LlmLog, { kind: "sent" }>,
  join: (words: string[]) => string,
): string {
  const words = join(llm.suspects);
  if (llm.result.kind === "corrected") {
    return words
      ? t(`${KEY}.llmSent`, { words })
      : t(`${KEY}.llmSentNoSuspects`);
  }
  const { reason, status } = llm.result;
  if (reason === "timeout") return t(`${KEY}.failed.timeout`, { words });
  if (reason === "status" && (status === 401 || status === 403)) {
    return t(`${KEY}.failed.key`);
  }
  return t(`${KEY}.failed.${reason}`, { status });
}

const LlmRow: React.FC<{ llm: LlmLog }> = ({ llm }) => {
  const { t } = useTranslation();
  const join = useJoin();
  if (llm.kind !== "sent") {
    return (
      <LogRow label={t(`${KEY}.rows.llm`)}>
        <Line>{t(`${KEY}.llm.${llm.kind}`)}</Line>
      </LogRow>
    );
  }
  const result = llm.result;
  return (
    <LogRow label={t(`${KEY}.rows.llm`)}>
      <Line>{sentLine(t, llm, join)}</Line>
      {result.kind === "corrected" && (
        <>
          {result.applied.map((p, i) => (
            <Line key={`a${i}`} note={t(`${KEY}.applied`)}>
              {t(`${KEY}.pair`, p)}
            </Line>
          ))}
          {result.rejected.map((p, i) => (
            <Line key={`r${i}`} note={t(`${KEY}.rejected.${p.reason}`)} dim>
              {t(`${KEY}.pair`, p)}
            </Line>
          ))}
          {result.applied.length === 0 && result.rejected.length === 0 && (
            <Line dim>{t(`${KEY}.nothingFixed`)}</Line>
          )}
        </>
      )}
    </LogRow>
  );
};

const HintsRow: React.FC<{ log: ApplyLog }> = ({ log }) => {
  const { t } = useTranslation();
  const join = useJoin();
  const [shown, setShown] = useState(false);
  const { words, dropped, inText } = log.hints;
  if (words.length === 0) {
    return (
      <LogRow label={t(`${KEY}.rows.hints`)}>
        <Line dim>{t(`${KEY}.hintsNone`)}</Line>
      </LogRow>
    );
  }
  const passed = words.filter((w) => !dropped.includes(w));
  const head =
    dropped.length === 0
      ? t(`${KEY}.hintsAll`, { count: words.length })
      : t(`${KEY}.hintsSome`, { count: words.length, passed: passed.length });
  const tail =
    inText.length > 0
      ? t(`${KEY}.hintsInText`, { words: join(inText) })
      : t(`${KEY}.hintsNotInText`);
  return (
    <LogRow label={t(`${KEY}.rows.hints`)}>
      <Line
        action={
          <TextButton onClick={() => setShown((s) => !s)} expanded={shown}>
            {shown ? t(`${KEY}.hintsHide`) : t(`${KEY}.hintsShow`)}
          </TextButton>
        }
      >
        {head}
        {tail}
      </Line>
      {dropped.length > 0 && (
        <div className="flex items-start gap-1.5">
          <span className="mt-0.5">
            <Mark kind="warn" />
          </span>
          <span className="text-sb-caption">
            {t(`${KEY}.hintsDropped`, { words: join(dropped) })}
          </span>
        </div>
      )}
      {shown && (
        <Line dim note={t(`${KEY}.hintsPassedNote`)}>
          {join(passed)}
        </Line>
      )}
    </LogRow>
  );
};

function pasteLine(
  t: (key: string, options?: Record<string, unknown>) => string,
  paste: PasteLog,
): string {
  const app = (process: string | null) =>
    appName(process) ?? t(`${KEY}.unknownApp`);
  switch (paste.kind) {
    case "pasted": {
      const where = paste.process
        ? t(`${KEY}.paste.pasted`, { app: app(paste.process) })
        : t(`${KEY}.paste.pastedSomewhere`);
      return paste.joined > 0
        ? where + t(`${KEY}.paste.joined`, { count: paste.joined })
        : where;
    }
    case "copied":
      return paste.started || paste.now
        ? t(`${KEY}.paste.copied`, {
            started: app(paste.started),
            now: app(paste.now),
          })
        : t(`${KEY}.paste.copiedMoved`);
    default:
      return t(`${KEY}.paste.${paste.kind}`);
  }
}

/** What the time runs to: the paste, the copy, or the end. */
function timeTo(paste: PasteLog): "paste" | "copy" | "end" {
  if (paste.kind === "pasted") return "paste";
  if (paste.kind === "copied" || paste.kind === "skipped") return "copy";
  return "end";
}

const TimeLine: React.FC<{ log: ApplyLog }> = ({ log }) => {
  const { t } = useTranslation();
  const time = times(log);
  const parts = [t(`${KEY}.part.transcribe`, { s: seconds(time.transcribe) })];
  if (time.llm !== null) {
    parts.push(t(`${KEY}.part.llm`, { s: seconds(time.llm) }));
  }
  if (time.other !== null) {
    parts.push(t(`${KEY}.part.other`, { s: seconds(time.other) }));
  }
  const joined = parts.join(t(`${KEY}.listSeparator`));
  const text =
    time.total === null
      ? joined
      : t(`${KEY}.timeTo.${timeTo(log.paste)}`, {
          total: seconds(time.total),
          parts: joined,
        });
  return <p className="text-sb-caption text-ink-2">{text}</p>;
};

/** The learned pairs and unfixed words as the record has them now. */
type Records = {
  learned:
    | { kind: "loading" }
    | { kind: "ok"; list: LearnedList }
    | { kind: "failed" };
  unfixed:
    | { kind: "loading" }
    | { kind: "ok"; list: UnfixedList }
    | { kind: "failed" };
};

/**
 * Reads the record when the log changes (the learned pairs are written
 * while the text is pasted) and when the window comes back to the front.
 */
function useRecords(stamp: string) {
  const [records, setRecords] = useState<Records>({
    learned: { kind: "loading" },
    unfixed: { kind: "loading" },
  });
  const load = useCallback(async () => {
    const [learned, unfixed] = await Promise.all([
      commands.learnedCorrections().catch(() => null),
      commands.unfixedWords().catch(() => null),
    ]);
    setRecords({
      learned:
        learned?.status === "ok"
          ? { kind: "ok", list: learned.data }
          : { kind: "failed" },
      unfixed:
        unfixed?.status === "ok"
          ? { kind: "ok", list: unfixed.data }
          : { kind: "failed" },
    });
  }, []);
  useEffect(() => {
    void load();
  }, [load, stamp]);
  useEffect(() => {
    const onFocus = () => void load();
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [load]);
  return { records, reload: load };
}

const LearnedLine: React.FC<{
  from: string;
  to: string;
  learned: Records["learned"];
  removedNow: boolean;
  busy: boolean;
  removing: boolean;
  onRemove: () => void;
}> = ({ from, to, learned, removedNow, busy, removing, onRemove }) => {
  const { t } = useTranslation();
  const goToRules = useContext(GoToRules);
  const pair = t(`${KEY}.pair`, { from, to });
  if (learned.kind !== "ok") {
    return (
      <Line
        note={
          learned.kind === "loading"
            ? t(`${KEY}.loading`)
            : t(`${KEY}.learnedUnreadable`)
        }
        action={
          learned.kind === "failed" &&
          goToRules && (
            <TextButton onClick={goToRules}>{t(`${KEY}.openList`)}</TextButton>
          )
        }
      >
        {pair}
      </Line>
    );
  }
  const entry = learned.list.entries.find(
    (e) => e.from === from && e.to === to,
  );
  if (entry) {
    return (
      <Line
        note={t(`${KEY}.seen`, {
          count: entry.count,
          status: t(`${LEARNED}.status.${entry.status}`),
        })}
        action={
          <Button
            variant="outline"
            size="sm"
            disabled={busy}
            onClick={onRemove}
            aria-label={t(`${LEARNED}.removeLabel`, { from, to })}
          >
            {removing ? t(`${LEARNED}.removing`) : t(`${LEARNED}.remove`)}
          </Button>
        }
      >
        {pair}
      </Line>
    );
  }
  const removed = learned.list.removed.some(
    (p) => p.from === from && p.to === to,
  );
  return (
    <Line
      dim
      note={
        removed
          ? t(removedNow ? `${KEY}.learnedRemovedNow` : `${KEY}.learnedRemoved`)
          : t(`${KEY}.learnedMissing`)
      }
    >
      {pair}
    </Line>
  );
};

const UnfixedLine: React.FC<{
  word: string;
  unfixed: Records["unfixed"];
  busy: boolean;
  onRegistered: () => Promise<void>;
}> = ({ word, unfixed, busy, onRegistered }) => {
  const { t } = useTranslation();
  const [fixing, setFixing] = useState(false);
  const [spelling, setSpelling] = useState("");
  const [registering, setRegistering] = useState(false);
  const [said, setSaid] = useState<Said | null>(null);

  const register = async () => {
    const value = spelling.trim();
    if (value === "" || registering) return;
    setRegistering(true);
    setSaid(null);
    try {
      const result = await commands.registerUnfixedWord(word, value);
      if (result.status === "ok") {
        setSaid(describeRegistered(t, word, result.data));
        if (!result.data.listed) setFixing(false);
      } else {
        setSaid({
          mark: "fail",
          title: t(`${UNFIXED}.registerFailedTitle`),
          detail: t(
            `speakbreezy.settings.rules.bulk.errors.${result.error.kind}`,
            result.error,
          ),
        });
      }
    } catch (e) {
      setSaid({
        mark: "fail",
        title: t(`${UNFIXED}.registerFailedTitle`),
        detail: String(e),
      });
    } finally {
      setRegistering(false);
      await onRegistered();
    }
  };

  const entry =
    unfixed.kind === "ok"
      ? unfixed.list.entries.find((e) => e.word === word)
      : undefined;
  const note =
    unfixed.kind === "loading"
      ? t(`${KEY}.loading`)
      : unfixed.kind === "failed"
        ? t(`${KEY}.unfixedUnreadable`)
        : entry
          ? t(`${KEY}.unfixedCount`, { count: entry.count })
          : t(`${KEY}.unfixedMissing`);
  return (
    <div className="space-y-1.5">
      <Line
        note={note}
        action={
          entry &&
          !fixing && (
            <Button
              variant="outline"
              size="sm"
              disabled={busy}
              onClick={() => setFixing(true)}
            >
              {t(`${KEY}.fix`)}
            </Button>
          )
        }
      >
        {word}
      </Line>
      {fixing && (
        <div className="flex items-center gap-2">
          <Input
            value={spelling}
            onChange={(e) => setSpelling(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                void register();
              }
            }}
            placeholder={t(`${UNFIXED}.placeholder`)}
            aria-label={t(`${UNFIXED}.spellingLabel`, { word })}
            disabled={registering}
            spellCheck={false}
            className="w-40"
          />
          <Button
            variant="outline"
            size="sm"
            disabled={registering || spelling.trim() === ""}
            onClick={() => void register()}
            aria-label={t(`${UNFIXED}.registerLabel`, { word })}
          >
            {registering
              ? t(`${UNFIXED}.registering`)
              : t(`${UNFIXED}.register`)}
          </Button>
        </div>
      )}
      {said && (
        <div role="status">
          <Band mark={said.mark} title={said.title}>
            {said.detail && (
              <p className="mt-0.5 text-sb-caption">{said.detail}</p>
            )}
          </Band>
        </div>
      )}
    </div>
  );
};

const RecordedRows: React.FC<{ log: ApplyLog }> = ({ log }) => {
  const { t } = useTranslation();
  const { records, reload } = useRecords(
    `${log.paste.kind}:${log.timings.totalMs ?? ""}`,
  );
  const [removing, setRemoving] = useState<string | null>(null);
  const [removedNow, setRemovedNow] = useState<string[]>([]);
  const [removeFailed, setRemoveFailed] = useState<string | null>(null);

  const llm = log.llm;
  if (llm.kind !== "sent" || llm.result.kind !== "corrected") {
    return (
      <p className="text-ink-2">
        {llm.kind === "sent"
          ? t(`${KEY}.recordedNoAnswer`)
          : t(`${KEY}.recordedNotSent`)}
      </p>
    );
  }
  const learned = log.learned;

  const remove = async (from: string, to: string) => {
    const id = `${from}\u0000${to}`;
    setRemoving(id);
    setRemoveFailed(null);
    try {
      const result = await commands.removeLearnedCorrection(from, to);
      if (result.status === "ok") {
        setRemovedNow((r) => [...r, id]);
      } else {
        setRemoveFailed(
          t(`${LEARNED}.errors.${result.error.kind}`, result.error),
        );
      }
    } catch (e) {
      setRemoveFailed(String(e));
    } finally {
      setRemoving(null);
      await reload();
    }
  };

  return (
    <div className="divide-y divide-line">
      <LogRow label={t(`${KEY}.rows.learned`)}>
        {removeFailed && (
          <Band mark="fail" title={t(`${LEARNED}.removeFailedTitle`)}>
            <p className="mt-0.5 text-sb-caption">{removeFailed}</p>
          </Band>
        )}
        {learned.length === 0 && <Line dim>{t(`${KEY}.none`)}</Line>}
        {learned.map((p) => {
          const id = `${p.from}\u0000${p.to}`;
          return (
            <LearnedLine
              key={id}
              from={p.from}
              to={p.to}
              learned={records.learned}
              removedNow={removedNow.includes(id)}
              busy={removing !== null}
              removing={removing === id}
              onRemove={() => void remove(p.from, p.to)}
            />
          );
        })}
      </LogRow>
      <LogRow label={t(`${KEY}.rows.unfixed`)}>
        {log.unfixed.length === 0 && <Line dim>{t(`${KEY}.none`)}</Line>}
        {log.unfixed.map((word) => (
          <UnfixedLine
            key={word}
            word={word}
            unfixed={records.unfixed}
            busy={removing !== null}
            onRegistered={reload}
          />
        ))}
      </LogRow>
    </div>
  );
};

/** "Rules 2  LLM 1  Recorded 1", leaving out the zeros. */
function useSummary(log: ApplyLog): string {
  const { t } = useTranslation();
  const { rules, llm, recorded } = summary(log);
  const parts = [
    rules > 0 && t(`${KEY}.summary.rules`, { count: rules }),
    llm > 0 && t(`${KEY}.summary.llm`, { count: llm }),
    recorded > 0 && t(`${KEY}.summary.recorded`, { count: recorded }),
  ].filter((p): p is string => Boolean(p));
  return parts.length > 0
    ? parts.join(t(`${KEY}.summary.separator`))
    : t(`${KEY}.summary.none`);
}

const Summary: React.FC<{ log: ApplyLog }> = ({ log }) => (
  <>{useSummary(log)}</>
);

/**
 * Below a dictation in the history: a line that opens what each step did,
 * the text as pasted or as heard, and what was recorded from it.
 */
export const ApplyLogPanel: React.FC<{
  entry: HistoryEntry;
  open: boolean;
  onOpen: (open: boolean) => void;
  view: TextView;
  onView: (view: TextView) => void;
}> = ({ entry, open, onOpen, view, onView }) => {
  const { t } = useTranslation();
  // A file's entry has no dictation steps.
  if (entry.source_name) return null;
  const log = entry.apply_log;

  return (
    <div className="w-full text-sb-body not-italic">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => onOpen(!open)}
        className="cursor-pointer rounded-sm text-sb-caption text-ink-2 hover:text-text focus:outline-none focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent"
      >
        <span className="font-medium">{t(`${KEY}.open`)}</span>
        {log && (
          <span className="ms-2">
            <Summary log={log} />
          </span>
        )}
        <span aria-hidden="true" className="ms-1">
          {open ? "▴" : "▾"}
        </span>
      </button>
      {open && !log && <p className="mt-2 text-ink-2">{t(`${KEY}.noLog`)}</p>}
      {open && log && (
        <div className="mt-2 space-y-3">
          <div className="flex flex-wrap items-center gap-3">
            <div
              role="group"
              aria-label={t(`${KEY}.views`)}
              className="inline-flex rounded-ctl border border-line p-0.5"
            >
              {(["pasted", "heard"] as const).map((v) => (
                <button
                  key={v}
                  type="button"
                  aria-pressed={view === v}
                  onClick={() => onView(v)}
                  className={`cursor-pointer rounded-sm px-2.5 py-0.5 text-sb-caption focus:outline-none focus-visible:outline-2 focus-visible:outline-accent ${view === v ? "bg-wash font-medium text-text" : "text-ink-2"}`}
                >
                  {t(`${KEY}.${v}`)}
                </button>
              ))}
            </div>
            <span className="flex gap-3 text-sb-caption text-ink-2">
              <span>
                <mark
                  className={`bg-transparent text-inherit ${MARK_CLASS.rule}`}
                >
                  {"　　"}
                </mark>{" "}
                {t(`${KEY}.legend.rule`)}
              </span>
              <span>
                <mark
                  className={`bg-transparent text-inherit ${MARK_CLASS.llm}`}
                >
                  {"　　"}
                </mark>{" "}
                {t(`${KEY}.legend.llm`)}
              </span>
              {view === "heard" && log.fillers.length > 0 && (
                <span>
                  <mark className={`bg-transparent ${MARK_CLASS.gone}`}>
                    {t(`${KEY}.legend.goneSample`)}
                  </mark>{" "}
                  {t(`${KEY}.legend.gone`)}
                </span>
              )}
            </span>
          </div>

          <div>
            <h4 className="font-semibold">{t(`${KEY}.flow`)}</h4>
            <div className="divide-y divide-line">
              <RulesRow log={log} />
              <LlmRow llm={log.llm} />
              <HintsRow log={log} />
              <LogRow label={t(`${KEY}.rows.paste`)}>
                <Line>{pasteLine(t, log.paste)}</Line>
              </LogRow>
            </div>
            <TimeLine log={log} />
          </div>

          <div>
            <h4 className="font-semibold">{t(`${KEY}.recorded`)}</h4>
            <RecordedRows log={log} />
          </div>
        </div>
      )}
    </div>
  );
};
