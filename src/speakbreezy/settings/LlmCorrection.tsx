import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { ApiKeyField } from "@/components/settings/PostProcessingSettingsApi/ApiKeyField";
import { ToggleSwitch } from "@/components/ui/ToggleSwitch";
import { useSettings } from "@/hooks/useSettings";
import { useSettingsStore } from "@/stores/settingsStore";
import { Mark } from "./marks";

const KEY = "speakbreezy.settings.llm";
/** Upstream's Anthropic provider holds the key (`speakbreezy::llm::PROVIDER_ID`). */
const PROVIDER_ID = "anthropic";

const storedKey = () =>
  useSettingsStore.getState().settings?.post_process_api_keys?.[PROVIDER_ID] ??
  "";

/** Settings › LLM: correct misheard terms, and the Anthropic API key it needs. */
export const LlmCorrection: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating, updatePostProcessApiKey } =
    useSettings();
  const apiKey = getSetting("post_process_api_keys")?.[PROVIDER_ID] ?? "";
  const hasKey = apiKey.trim() !== "";
  const enabled = getSetting("llm_correction") ?? true;
  const [saved, setSaved] = useState<"saved" | "failed" | null>(null);

  const save = async (value: string) => {
    const next = value.trim();
    if (next === apiKey.trim()) {
      setSaved(null);
      return;
    }
    await updatePostProcessApiKey(PROVIDER_ID, next);
    // The store drops the command's error, so read back what was kept.
    setSaved(storedKey().trim() === next ? "saved" : "failed");
  };

  return (
    <>
      <ToggleSwitch
        checked={enabled}
        onChange={(on) => updateSetting("llm_correction", on)}
        isUpdating={isUpdating("llm_correction")}
        label={t(`${KEY}.correctTitle`)}
        description={t(`${KEY}.correctDetail`)}
        descriptionMode="inline"
        grouped={true}
      />
      {/* The key is long, so its field gets its own line under the text. */}
      <div className="flex flex-col gap-2 px-3.5 py-2.5">
        <div>
          <p>{t(`${KEY}.keyTitle`)}</p>
          {hasKey || !enabled ? (
            <p className="text-sb-caption text-ink-2">
              {t(`${KEY}.keyDetail`)}
            </p>
          ) : (
            <p className="mt-0.5 flex gap-1.5">
              <Mark kind="warn" />
              {t(`${KEY}.noKey`)}
            </p>
          )}
        </div>
        <div className="flex">
          <ApiKeyField
            value={apiKey}
            onBlur={(value) => void save(value)}
            disabled={isUpdating(`post_process_api_key:${PROVIDER_ID}`)}
            placeholder={t(`${KEY}.keyPlaceholder`)}
          />
        </div>
        {saved && (
          <p className="flex gap-1.5 text-sb-caption" role="status">
            <Mark kind={saved === "saved" ? "ok" : "fail"} />
            {t(saved === "saved" ? `${KEY}.keySaved` : `${KEY}.keyNotSaved`)}
          </p>
        )}
      </div>
    </>
  );
};
