import React from "react";
import { useTranslation } from "react-i18next";
import { ApiKeyField } from "@/components/settings/PostProcessingSettingsApi/ApiKeyField";
import { ToggleSwitch } from "@/components/ui/ToggleSwitch";
import { useSettings } from "@/hooks/useSettings";
import { Row } from "./parts";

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
      <Row
        title={t(`${KEY}.keyTitle`)}
        description={hasKey ? t(`${KEY}.keyDetail`) : t(`${KEY}.noKey`)}
        right={
          <ApiKeyField
            value={apiKey}
            onBlur={(value) => {
              if (value.trim() !== apiKey.trim()) {
                void updatePostProcessApiKey(PROVIDER_ID, value.trim());
              }
            }}
            disabled={isUpdating(`post_process_api_key:${PROVIDER_ID}`)}
            placeholder={t(`${KEY}.keyPlaceholder`)}
            className="min-w-[240px]"
          />
        }
      />
    </>
  );
};
