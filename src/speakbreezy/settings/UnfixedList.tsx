import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { TFunction } from "i18next";
import {
  commands,
  type Registered,
  type UnfixedList as List,
} from "@/bindings";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { Band, Row } from "./parts";

const KEY = "speakbreezy.settings.rules.unfixed";
const BULK = "speakbreezy.settings.rules.bulk";

/** What reading the record gave, or why it couldn't. */
type Loaded =
  | { kind: "loading" }
  | { kind: "ok"; list: List }
  | { kind: "failed"; message: string };

/** What the last registration said, shown above the list. */
export type Said = {
  mark: "ok" | "warn" | "fail";
  title: string;
  detail?: string;
};

/** What registering `word` did, in words. */
export function describeRegistered(
  t: TFunction,
  word: string,
  done: Registered,
): Said {
  const { result, listed } = done;
  const [rejected] = result.rejected;
  if (rejected) {
    return {
      mark: "fail",
      title: t(`${KEY}.rejected`, { word }),
      detail: t(`${BULK}.reasons.${rejected.reason}`),
    };
  }
  if (result.keptRules.length > 0) {
    return {
      mark: "warn",
      title: t(`${KEY}.kept`, { word }),
      detail:
        result.addedTerms > 0
          ? t(`${KEY}.keptTermAdded`, { terms: result.addedTerms })
          : undefined,
    };
  }
  const title =
    result.addedRules + result.addedTerms > 0
      ? t(`${KEY}.registered`, {
          word,
          rules: result.addedRules,
          terms: result.addedTerms,
        })
      : t(`${KEY}.already`, { word });
  return listed
    ? { mark: "warn", title, detail: t(`${KEY}.stillListed`) }
    : { mark: "ok", title };
}

/**
 * Settings › Replacement rules: the words the LLM left as they were, most
 * often first, each with a field for how it should be written.
 */
export const UnfixedList: React.FC = () => {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [loaded, setLoaded] = useState<Loaded>({ kind: "loading" });
  const [spellings, setSpellings] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState<string | null>(null);
  const [said, setSaid] = useState<Said | null>(null);

  const load = useCallback(async () => {
    try {
      const result = await commands.unfixedWords();
      setLoaded(
        result.status === "ok"
          ? { kind: "ok", list: result.data }
          : {
              kind: "failed",
              message: t(`${KEY}.errors.${result.error.kind}`, result.error),
            },
      );
    } catch (e) {
      setLoaded({ kind: "failed", message: String(e) });
    }
  }, [t]);

  useEffect(() => {
    void load();
  }, [load]);

  const openList = () => {
    setSaid(null);
    setOpen(true);
    void load();
  };

  const register = async (word: string) => {
    const spelling = (spellings[word] ?? "").trim();
    if (spelling === "" || busy !== null) return;
    setBusy(word);
    setSaid(null);
    try {
      const result = await commands.registerUnfixedWord(word, spelling);
      if (result.status === "ok") {
        setSaid(describeRegistered(t, word, result.data));
        if (!result.data.listed) {
          setSpellings(({ [word]: _, ...rest }) => rest);
        }
      } else {
        setSaid({
          mark: "fail",
          title: t(`${KEY}.registerFailedTitle`),
          detail: t(`${BULK}.errors.${result.error.kind}`, result.error),
        });
      }
    } catch (e) {
      setSaid({
        mark: "fail",
        title: t(`${KEY}.registerFailedTitle`),
        detail: String(e),
      });
    } finally {
      setBusy(null);
      await load();
    }
  };

  const entries = loaded.kind === "ok" ? loaded.list.entries : [];

  return (
    <>
      <Row
        title={t(`${KEY}.title`)}
        description={t(`${KEY}.detail`)}
        right={
          <>
            {loaded.kind === "ok" && (
              <span className="text-sb-caption text-ink-2">
                {t(`${KEY}.summary`, { count: entries.length })}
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
        onOpenChange={(next) => busy === null && setOpen(next)}
        title={t(`${KEY}.dialogTitle`)}
        closeLabel={t(`${KEY}.close`)}
        dismissible={busy === null}
        footer={
          <Button
            variant="primary"
            onClick={() => setOpen(false)}
            disabled={busy !== null}
          >
            {t(`${KEY}.close`)}
          </Button>
        }
        className="max-w-xl"
        contentFades={false}
      >
        <div className="space-y-3 text-sb-body">
          <p className="text-ink-2">{t(`${KEY}.help`)}</p>
          {said && (
            <div role="status">
              <Band mark={said.mark} title={said.title}>
                {said.detail && (
                  <p className="mt-0.5 text-sb-caption">{said.detail}</p>
                )}
              </Band>
            </div>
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
                const spelling = spellings[e.word] ?? "";
                return (
                  <li
                    key={e.word}
                    className="flex items-center gap-3 px-3 py-2"
                  >
                    <div className="min-w-0 flex-1">
                      <p className="truncate">{e.word}</p>
                      <p className="text-sb-caption text-ink-2">
                        {t(`${KEY}.seen`, { count: e.count, last: e.last })}
                      </p>
                    </div>
                    <Input
                      value={spelling}
                      onChange={(ev) =>
                        setSpellings((s) => ({
                          ...s,
                          [e.word]: ev.target.value,
                        }))
                      }
                      onKeyDown={(ev) => {
                        if (ev.key === "Enter") {
                          ev.preventDefault();
                          void register(e.word);
                        }
                      }}
                      placeholder={t(`${KEY}.placeholder`)}
                      aria-label={t(`${KEY}.spellingLabel`, { word: e.word })}
                      disabled={busy !== null}
                      spellCheck={false}
                      className="w-40"
                    />
                    <Button
                      variant="outline"
                      size="sm"
                      disabled={busy !== null || spelling.trim() === ""}
                      onClick={() => void register(e.word)}
                      aria-label={t(`${KEY}.registerLabel`, { word: e.word })}
                    >
                      {busy === e.word
                        ? t(`${KEY}.registering`)
                        : t(`${KEY}.register`)}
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
