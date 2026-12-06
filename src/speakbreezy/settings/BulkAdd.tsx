import React, { useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type BulkAddResult } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { Textarea } from "@/components/ui/Textarea";
import { Row } from "./parts";

/** What adding did, or why it couldn't. */
type Outcome =
  | { kind: "added"; result: BulkAddResult }
  | { kind: "failed"; error: string };

const BulkAddResultView: React.FC<{ result: BulkAddResult }> = ({ result }) => {
  const { t } = useTranslation();
  return (
    <div className="space-y-2 text-sb-body" role="status">
      <p>
        {t("speakbreezy.settings.rules.bulk.added", {
          terms: result.addedTerms,
          rules: result.addedRules,
        })}
      </p>
      {result.already > 0 && (
        <p className="text-ink-2">
          {t("speakbreezy.settings.rules.bulk.already", {
            count: result.already,
          })}
        </p>
      )}
      {result.rejected.length > 0 && (
        <div>
          <p>
            {t("speakbreezy.settings.rules.bulk.rejected", {
              count: result.rejected.length,
            })}
          </p>
          <ul className="mt-1 space-y-0.5 text-ink-2">
            {result.rejected.map(({ line, reason }) => (
              <li key={line}>
                {t("speakbreezy.settings.rules.bulk.line", {
                  line,
                  reason: t(
                    `speakbreezy.settings.rules.bulk.reasons.${reason}`,
                  ),
                })}
              </li>
            ))}
          </ul>
        </div>
      )}
      {result.hintsOverCap > 0 && (
        <p className="rounded-ctl border border-warn-line bg-warning-wash px-2.5 py-1.5">
          {t("speakbreezy.settings.rules.bulk.overCap", {
            count: result.hintsOverCap,
          })}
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

  const handleOpenChange = (next: boolean) => {
    if (busy) return;
    setOpen(next);
    if (!next) startOver();
  };

  const handleAdd = async () => {
    setBusy(true);
    try {
      const result = await commands.bulkAddVocabulary(text, asHints);
      setOutcome(
        result.status === "ok"
          ? { kind: "added", result: result.data }
          : { kind: "failed", error: result.error },
      );
    } catch (e) {
      setOutcome({ kind: "failed", error: String(e) });
    } finally {
      setBusy(false);
    }
  };

  const added = outcome?.kind === "added";
  const footer = added ? (
    <>
      <Button variant="secondary" onClick={startOver}>
        {t("speakbreezy.settings.rules.bulk.addMore")}
      </Button>
      <Button variant="primary" onClick={() => handleOpenChange(false)}>
        {t("speakbreezy.settings.rules.bulk.close")}
      </Button>
    </>
  ) : (
    <>
      <Button
        variant="secondary"
        onClick={() => handleOpenChange(false)}
        disabled={busy}
      >
        {t("speakbreezy.settings.rules.bulk.cancel")}
      </Button>
      <Button
        variant="primary"
        onClick={handleAdd}
        disabled={busy || text.trim() === ""}
      >
        {busy
          ? t("speakbreezy.settings.rules.bulk.adding")
          : t("speakbreezy.settings.rules.bulk.add")}
      </Button>
    </>
  );

  return (
    <>
      <Row
        title={t("speakbreezy.settings.rules.bulk.title")}
        description={t("speakbreezy.settings.rules.bulk.detail")}
        right={
          <Button variant="outline" onClick={() => setOpen(true)}>
            {t("speakbreezy.settings.rules.bulk.open")}
          </Button>
        }
      />
      <Dialog
        open={open}
        onOpenChange={handleOpenChange}
        title={t("speakbreezy.settings.rules.bulk.dialogTitle")}
        closeLabel={t("speakbreezy.settings.rules.bulk.close")}
        dismissible={!busy}
        closeOnBackdrop={false}
        initialFocusRef={textareaRef}
        footer={footer}
        className="max-w-xl"
        contentFades={false}
      >
        {outcome?.kind === "added" ? (
          <BulkAddResultView result={outcome.result} />
        ) : (
          <div className="space-y-3">
            <p className="text-sb-body text-ink-2">
              {t("speakbreezy.settings.rules.bulk.help")}
            </p>
            <div>
              <label htmlFor={textareaId} className="sr-only">
                {t("speakbreezy.settings.rules.bulk.label")}
              </label>
              <Textarea
                id={textareaId}
                ref={textareaRef}
                value={text}
                onChange={(e) => setText(e.target.value)}
                placeholder={t("speakbreezy.settings.rules.bulk.placeholder")}
                disabled={busy}
                spellCheck={false}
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
                {t("speakbreezy.settings.rules.bulk.asHints")}
                <span
                  id={noteId}
                  className="mt-0.5 block text-sb-caption text-ink-2"
                >
                  {t("speakbreezy.settings.rules.bulk.asHintsNote")}
                </span>
              </span>
            </label>
            {outcome?.kind === "failed" && (
              <p
                className="rounded-ctl border border-error bg-error-wash px-2.5 py-1.5 text-sb-body"
                role="alert"
              >
                {t("speakbreezy.settings.rules.bulk.failed", {
                  error: outcome.error,
                })}
              </p>
            )}
          </div>
        )}
      </Dialog>
    </>
  );
};
