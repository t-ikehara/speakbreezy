import React, { useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type BulkAddResult } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { Textarea } from "@/components/ui/Textarea";
import { Band, Row } from "./parts";

/** What adding did, or why it couldn't. */
type Outcome =
  | { kind: "added"; result: BulkAddResult; lines: string[] }
  | { kind: "failed"; message: string };

const KEY = "speakbreezy.settings.rules.bulk";

/** Lines of the paste, by number, with what to say about each. */
const LineList: React.FC<{
  title: string;
  items: { line: number; text: string; reason?: string }[];
}> = ({ title, items }) => {
  const { t } = useTranslation();
  return (
    <div>
      <p>{title}</p>
      <ul className="mt-1 max-h-40 space-y-1.5 overflow-y-auto">
        {items.map(({ line, text, reason }) => (
          <li key={line}>
            <div className="flex gap-2">
              <span className="shrink-0 text-ink-2">
                {t(`${KEY}.lineNumber`, { line })}
              </span>
              <span className="min-w-0 truncate">{text}</span>
            </div>
            {reason && (
              <div className="text-sb-caption text-ink-2">{reason}</div>
            )}
          </li>
        ))}
      </ul>
    </div>
  );
};

const BulkAddResultView: React.FC<{
  result: BulkAddResult;
  lines: string[];
}> = ({ result, lines }) => {
  const { t } = useTranslation();
  const lineText = (line: number) => (lines[line - 1] ?? "").trim();
  const addedAny = result.addedTerms > 0 || result.addedRules > 0;
  return (
    <div className="space-y-3 text-sb-body" role="status">
      <div>
        <p className="font-semibold">
          {addedAny
            ? t(`${KEY}.added`, {
                terms: result.addedTerms,
                rules: result.addedRules,
              })
            : t(`${KEY}.addedNothing`)}
        </p>
        {addedAny && (
          <div className="mt-1 flex items-start gap-3">
            <p className="min-w-0 flex-1 text-sb-caption text-ink-2">
              {t(`${KEY}.where`)}
            </p>
            <Button
              variant="outline"
              size="sm"
              onClick={() => commands.openAppDataDir()}
            >
              {t(`${KEY}.openFolder`)}
            </Button>
          </div>
        )}
      </div>
      {result.hintsOverCap > 0 && (
        <Band mark="warn" title={t(`${KEY}.overCapTitle`)}>
          <p className="mt-0.5 text-sb-caption">
            {t(`${KEY}.overCap`, { count: result.hintsOverCap })}
          </p>
        </Band>
      )}
      {result.rejected.length > 0 && (
        <LineList
          title={t(`${KEY}.rejected`, { count: result.rejected.length })}
          items={result.rejected.map(({ line, reason }) => ({
            line,
            text: lineText(line),
            reason: t(`${KEY}.reasons.${reason}`),
          }))}
        />
      )}
      {result.keptRules.length > 0 && (
        <LineList
          title={t(`${KEY}.kept`, { count: result.keptRules.length })}
          items={result.keptRules.map((line) => ({
            line,
            text: lineText(line),
          }))}
        />
      )}
      {result.already > 0 && (
        <p className="text-ink-2">
          {t(`${KEY}.already`, { count: result.already })}
        </p>
      )}
    </div>
  );
};

/** Settings › Replacement rules: add many words and corrections at once. */
export const BulkAdd: React.FC = () => {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [text, setText] = useState("");
  const [asHints, setAsHints] = useState(false);
  const [busy, setBusy] = useState(false);
  const [outcome, setOutcome] = useState<Outcome | null>(null);
  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const textareaId = useId();
  const noteId = useId();

  const startOver = () => {
    setText("");
    setAsHints(false);
    setOutcome(null);
  };

  /** Back to the input with only the lines that were left out. */
  const fixRejected = (result: BulkAddResult, lines: string[]) => {
    setText(result.rejected.map(({ line }) => lines[line - 1]).join("\n"));
    setOutcome(null);
  };

  const handleOpenChange = (next: boolean) => {
    if (busy) return;
    setOpen(next);
    if (!next) startOver();
  };

  const canAdd = !busy && text.trim() !== "";

  const handleAdd = async () => {
    if (!canAdd) return;
    setBusy(true);
    try {
      const result = await commands.bulkAddVocabulary(text, asHints);
      setOutcome(
        result.status === "ok"
          ? { kind: "added", result: result.data, lines: text.split("\n") }
          : {
              kind: "failed",
              message: t(`${KEY}.errors.${result.error.kind}`, result.error),
            },
      );
    } catch (e) {
      setOutcome({ kind: "failed", message: String(e) });
    } finally {
      setBusy(false);
    }
  };

  const footer =
    outcome?.kind === "added" ? (
      <>
        {outcome.result.rejected.length > 0 ? (
          <Button
            variant="secondary"
            onClick={() => fixRejected(outcome.result, outcome.lines)}
          >
            {t(`${KEY}.fixRejected`)}
          </Button>
        ) : (
          <Button variant="secondary" onClick={startOver}>
            {t(`${KEY}.addMore`)}
          </Button>
        )}
        {/* The add button is gone, so focus moves to what ends the dialog. */}
        <Button
          variant="primary"
          onClick={() => handleOpenChange(false)}
          autoFocus
        >
          {t(`${KEY}.close`)}
        </Button>
      </>
    ) : (
      <>
        <Button
          variant="secondary"
          onClick={() => handleOpenChange(false)}
          disabled={busy}
        >
          {t(`${KEY}.cancel`)}
        </Button>
        <Button variant="primary" onClick={handleAdd} disabled={!canAdd}>
          {busy ? t(`${KEY}.adding`) : t(`${KEY}.add`)}
        </Button>
      </>
    );

  return (
    <>
      <Row
        title={t(`${KEY}.title`)}
        description={t(`${KEY}.detail`)}
        right={
          <Button variant="outline" onClick={() => setOpen(true)}>
            {t(`${KEY}.open`)}
          </Button>
        }
      />
      <Dialog
        open={open}
        onOpenChange={handleOpenChange}
        title={t(`${KEY}.dialogTitle`)}
        closeLabel={t(`${KEY}.close`)}
        dismissible={!busy}
        closeOnBackdrop={false}
        initialFocusRef={textareaRef}
        footer={footer}
        className="max-w-xl"
        contentFades={false}
      >
        {outcome?.kind === "added" ? (
          <BulkAddResultView result={outcome.result} lines={outcome.lines} />
        ) : (
          <div className="space-y-3">
            <p className="text-sb-body text-ink-2">{t(`${KEY}.help`)}</p>
            <div>
              <label htmlFor={textareaId} className="sr-only">
                {t(`${KEY}.label`)}
              </label>
              {/* Back from the result, the input takes the focus again. */}
              <Textarea
                id={textareaId}
                ref={textareaRef}
                value={text}
                onChange={(e) => setText(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
                    e.preventDefault();
                    void handleAdd();
                  }
                }}
                placeholder={t(`${KEY}.placeholder`)}
                disabled={busy}
                spellCheck={false}
                autoFocus
                rows={10}
                className="w-full"
              />
            </div>
            <label className="flex cursor-pointer items-start gap-2 text-sb-body">
              <input
                type="checkbox"
                className="mt-1 size-4 shrink-0 accent-accent"
                checked={asHints}
                onChange={(e) => setAsHints(e.target.checked)}
                disabled={busy}
                aria-describedby={noteId}
              />
              <span>
                {t(`${KEY}.asHints`)}
                <span
                  id={noteId}
                  className="mt-0.5 block text-sb-caption text-ink-2"
                >
                  {t(`${KEY}.asHintsNote`)}
                </span>
              </span>
            </label>
            {outcome?.kind === "failed" && (
              <Band mark="fail" title={t(`${KEY}.failedTitle`)}>
                <p className="mt-0.5 text-sb-caption">{outcome.message}</p>
              </Band>
            )}
          </div>
        )}
      </Dialog>
    </>
  );
};
