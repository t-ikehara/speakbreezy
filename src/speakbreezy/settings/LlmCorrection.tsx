import React from "react";
import { useTranslation } from "react-i18next";
import { ApiKeyField } from "@/components/settings/PostProcessingSettingsApi/ApiKeyField";
import { ToggleSwitch } from "@/components/ui/ToggleSwitch";
import { useSettings } from "@/hooks/useSettings";

const KEY = "speakbreezy.settings.llm";
/** Upstream's Anthropic provider holds the key (`speakbreezy::llm::PROVIDER_ID`). */
const PROVIDER_ID = "anthropic";

/** Settings › LLM: correct misheard terms, and the Anthropic API key it needs. */
export const LlmCorrection: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating, updatePostProcessApiKey } =
    useSettings();
  const apiKey = getSetting("post_process_api_keys")?.[PROVIDER_ID] ?? "";
  const hasKey = apiKey.trim() !== "";

  return (
    <>
      <ToggleSwitch
        checked={getSetting("llm_correction") ?? true}
        onChange={(enabled) => updateSetting("llm_correction", enabled)}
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
          <p className="text-sb-caption text-ink-2">
            {hasKey ? t(`${KEY}.keyDetail`) : t(`${KEY}.noKey`)}
          </p>
        </div>
        <div className="flex">
          <ApiKeyField
            value={apiKey}
            onBlur={(value) => {
              if (value.trim() !== apiKey.trim()) {
                void updatePostProcessApiKey(PROVIDER_ID, value.trim());
              }
            }}
            disabled={isUpdating(`post_process_api_key:${PROVIDER_ID}`)}
            placeholder={t(`${KEY}.keyPlaceholder`)}
          />
        </div>
      </div>
    </>
  );
};
