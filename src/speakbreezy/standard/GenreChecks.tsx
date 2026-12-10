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
  const { list, busy, failed, set } = useStandardList(preview);
  if (!list) return null;
  return (
    <>
      <Section title={t(`${KEY}.genresTitle`)}>
        {list.genres.map((g) => {
          const name = t(`${KEY}.genres.${g.id}`);
          return (
            <Row
              key={g.id}
              title={name}
              description={t(`${KEY}.examples`, {
                terms: examples(g).join(t(`${KEY}.separator`)),
              })}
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
      {failed && (
        <div className="mt-2">
          <Band mark="fail" title={t(`${KEY}.saveFailedTitle`)}>
            <p className="mt-0.5 text-sb-caption">{failed}</p>
          </Band>
        </div>
      )}
      <Note>{t(`${KEY}.genresNote`)}</Note>
    </>
  );
};
