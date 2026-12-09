import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type LearnedList as List } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { Band, Row } from "./parts";

const KEY = "speakbreezy.settings.rules.learned";

/** What reading the record gave, or why it couldn't. */
type Loaded =
  | { kind: "loading" }
  | { kind: "ok"; list: List }
  | { kind: "failed"; message: string };

/**
 * Settings › Replacement rules: the corrections learned from the LLM, for
 * now only recorded, each with whether it would become a rule and a way to
 * remove it.
 */
export const LearnedList: React.FC = () => {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [loaded, setLoaded] = useState<Loaded>({ kind: "loading" });
  const [removing, setRemoving] = useState<string | null>(null);
  const [removeFailed, setRemoveFailed] = useState<string | null>(null);

  const failure = useCallback(
    (error: { kind: string; file: string }) =>
      t(`${KEY}.errors.${error.kind}`, error),
    [t],
  );

  const load = useCallback(async () => {
    try {
      const result = await commands.learnedCorrections();
      setLoaded(
        result.status === "ok"
          ? { kind: "ok", list: result.data }
          : { kind: "failed", message: failure(result.error) },
      );
    } catch (e) {
      setLoaded({ kind: "failed", message: String(e) });
    }
  }, [failure]);

  useEffect(() => {
    void load();
  }, [load]);

  const openList = () => {
    setRemoveFailed(null);
    setOpen(true);
    void load();
  };

  const remove = async (from: string, to: string) => {
    const id = `${from}\u0000${to}`;
    setRemoving(id);
    setRemoveFailed(null);
    try {
      const result = await commands.removeLearnedCorrection(from, to);
      if (result.status === "error") setRemoveFailed(failure(result.error));
    } catch (e) {
      setRemoveFailed(String(e));
    } finally {
      setRemoving(null);
      await load();
    }
  };

  const entries = loaded.kind === "ok" ? loaded.list.entries : [];
  const candidates = entries.filter((e) => e.status === "candidate").length;

  return (
    <>
      <Row
        title={t(`${KEY}.title`)}
        description={t(`${KEY}.detail`)}
        right={
          <>
            {loaded.kind === "ok" && (
              <span className="text-sb-caption text-ink-2">
                {t(`${KEY}.summary`, { count: entries.length, candidates })}
              </span>
            )}
            <Button variant="outline" onClick={openList}>
              {t(`${KEY}.open`)}
            </Button>
          </>
        }
      />
      <Dialog
        open={open}
        onOpenChange={setOpen}
        title={t(`${KEY}.dialogTitle`)}
        closeLabel={t(`${KEY}.close`)}
        footer={
          <Button variant="primary" onClick={() => setOpen(false)}>
            {t(`${KEY}.close`)}
          </Button>
        }
        className="max-w-xl"
        contentFades={false}
      >
        <div className="space-y-3 text-sb-body">
          <p className="text-ink-2">{t(`${KEY}.help`)}</p>
          {removeFailed && (
            <Band mark="fail" title={t(`${KEY}.removeFailedTitle`)}>
              <p className="mt-0.5 text-sb-caption">{removeFailed}</p>
            </Band>
          )}
          {loaded.kind === "failed" && (
            <Band mark="fail" title={t(`${KEY}.loadFailedTitle`)}>
              <p className="mt-0.5 text-sb-caption">{loaded.message}</p>
            </Band>
          )}
          {loaded.kind === "ok" && entries.length === 0 && (
            <p>{t(`${KEY}.empty`)}</p>
          )}
          {entries.length > 0 && (
            <ul className="max-h-80 divide-y divide-line overflow-y-auto rounded-ctl border border-card-line">
              {entries.map((e) => {
                const id = `${e.from}\u0000${e.to}`;
                return (
                  <li key={id} className="flex items-center gap-3 px-3 py-2">
                    <div className="min-w-0 flex-1">
                      <p className="truncate">
                        {t(`${KEY}.pair`, { from: e.from, to: e.to })}
                      </p>
                      <p
                        className={`text-sb-caption ${e.status === "candidate" ? "text-ink" : "text-ink-2"}`}
                      >
                        {t(`${KEY}.seen`, {
                          count: e.count,
                          last: e.last,
                          status: t(`${KEY}.status.${e.status}`),
                        })}
                      </p>
                    </div>
                    <Button
                      variant="outline"
                      size="sm"
                      disabled={removing !== null}
                      onClick={() => void remove(e.from, e.to)}
                      aria-label={t(`${KEY}.removeLabel`, {
                        from: e.from,
                        to: e.to,
                      })}
                    >
                      {removing === id
                        ? t(`${KEY}.removing`)
                        : t(`${KEY}.remove`)}
                    </Button>
                  </li>
                );
              })}
            </ul>
          )}
          {loaded.kind === "ok" && loaded.list.skipped > 0 && (
            <p className="text-sb-caption text-ink-2">
              {t(`${KEY}.skipped`, { count: loaded.list.skipped })}
            </p>
          )}
        </div>
      </Dialog>
    </>
  );
};
