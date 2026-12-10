import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { Switch } from "@/components/ui/Switch";
import { counts } from "../standard/list";
import { useStandardList } from "../standard/useStandardList";
import { Band, Row } from "./parts";

const KEY = "speakbreezy.settings.rules.standardList";
const STANDARD = "speakbreezy.standard";

/**
 * Settings › Replacement rules: the standard list bundled with the app, with
 * a switch for each genre and each rule and term in it.
 */
export const StandardList: React.FC = () => {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const { list, busy, loadFailed, saveFailed, set, reload } = useStandardList();
  const total = list ? counts(list) : null;

  const openList = () => {
    setOpen(true);
    void reload();
  };

  return (
    <>
      <Row
        title={t("speakbreezy.settings.rules.standard")}
        description={t(`${KEY}.detail`)}
        right={
          <>
            {total && (
              <span className="text-sb-caption text-ink-2">
                {t(`${KEY}.summary`, total)}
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
          {loadFailed && (
            <Band mark="fail" title={t(`${STANDARD}.loadFailedTitle`)}>
              <p className="mt-0.5 text-sb-caption">{loadFailed}</p>
            </Band>
          )}
          {saveFailed && (
            <Band mark="fail" title={t(`${STANDARD}.saveFailedTitle`)}>
              <p className="mt-0.5 text-sb-caption">{saveFailed}</p>
            </Band>
          )}
          <div className="max-h-96 space-y-3 overflow-y-auto">
            {list?.genres.map((g) => {
              const name = t(`${STANDARD}.genres.${g.id}`);
              const items = [
                ...g.rules.map((r) => ({
                  kind: "rule" as const,
                  key: r.from,
                  label: t(`${KEY}.pair`, { from: r.from, to: r.to }),
                  on: r.on,
                })),
                ...g.terms.map((term) => ({
                  kind: "term" as const,
                  key: term.term,
                  label: term.term,
                  on: term.on,
                })),
              ];
              return (
                <section
                  key={g.id}
                  className="rounded-ctl border border-card-line"
                >
                  <div className="flex items-center gap-3 px-3 py-2">
                    <h3 className="min-w-0 flex-1 font-semibold">{name}</h3>
                    <Switch
                      checked={g.on}
                      disabled={busy}
                      onChange={(on) => void set("genre", g.id, on)}
                      ariaLabel={t(`${STANDARD}.genreLabel`, { name })}
                    />
                  </div>
                  {!g.on && (
                    <p className="px-3 pb-2 text-sb-caption text-ink-2">
                      {t(`${KEY}.genreOff`)}
                    </p>
                  )}
                  {items.length > 0 && (
                    <ul className="divide-y divide-line border-t border-line">
                      {items.map((item) => (
                        <li
                          key={`${item.kind}\u0000${item.key}`}
                          className="flex items-center gap-3 px-3 py-1.5"
                        >
                          <div className="min-w-0 flex-1">
                            <p
                              className={`truncate ${g.on ? "" : "text-ink-3"}`}
                            >
                              {item.label}
                            </p>
                            <p className="text-sb-caption text-ink-2">
                              {t(`${KEY}.kind.${item.kind}`)}
                            </p>
                          </div>
                          <Switch
                            checked={item.on}
                            disabled={busy}
                            onChange={(on) => void set(item.kind, item.key, on)}
                            ariaLabel={t(`${KEY}.itemLabel`, {
                              item: item.label,
                            })}
                          />
                        </li>
                      ))}
                    </ul>
                  )}
                </section>
              );
            })}
          </div>
        </div>
      </Dialog>
    </>
  );
};
