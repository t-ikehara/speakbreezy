import React from "react";
import { useTranslation } from "react-i18next";
import { Switch } from "@/components/ui/Switch";
import { Band, Note, Row, Section } from "../settings/parts";
import { examples } from "./list";
import { useStandardList } from "./useStandardList";

const KEY = "speakbreezy.standard";

/**
 * First-run setup: which genres of the standard list to use, chosen once
 * (02-architecture.md, "保存場所"). Each switch saves at once.
 */
export const GenreChecks: React.FC<{ preview: boolean }> = ({ preview }) => {
  const { t } = useTranslation();
  const { list, busy, loadFailed, saveFailed, set } = useStandardList(preview);
  const loadBand = loadFailed ? (
    <div className="mt-5">
      <Band mark="fail" title={t(`${KEY}.loadFailedTitle`)}>
        <p className="mt-0.5 text-sb-caption">{loadFailed}</p>
      </Band>
    </div>
  ) : null;
  if (!list) return loadBand;
  return (
    <>
      {loadBand}
      <Section title={t(`${KEY}.genresTitle`)}>
        {list.genres.map((g) => {
          const name = t(`${KEY}.genres.${g.id}`);
          return (
            <Row
              key={g.id}
              title={name}
              description={
                g.terms.length > 0
                  ? t(`${KEY}.examples`, {
                      terms: examples(g).join(t(`${KEY}.separator`)),
                    })
                  : undefined
              }
              right={
                <Switch
                  checked={g.on}
                  disabled={busy}
                  onChange={(on) => void set("genre", g.id, on)}
                  ariaLabel={t(`${KEY}.genreLabel`, { name })}
                />
              }
            />
          );
        })}
      </Section>
      {saveFailed && (
        <div className="mt-2">
          <Band mark="fail" title={t(`${KEY}.saveFailedTitle`)}>
            <p className="mt-0.5 text-sb-caption">{saveFailed}</p>
          </Band>
        </div>
      )}
      <Note>{t(`${KEY}.genresNote`)}</Note>
    </>
  );
};
