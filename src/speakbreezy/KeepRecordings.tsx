import React from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "@/components/ui/ToggleSwitch";
import { useSettings } from "@/hooks/useSettings";

interface KeepRecordingsProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

/** Keep each recording's audio, for a regression test set (U-17). Off by default. */
export const KeepRecordings: React.FC<KeepRecordingsProps> = React.memo(
  ({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const { getSetting, updateSetting, isUpdating } = useSettings();

    return (
      <ToggleSwitch
        checked={getSetting("keep_recordings") ?? false}
        onChange={(enabled) => updateSetting("keep_recordings", enabled)}
        isUpdating={isUpdating("keep_recordings")}
        label={t("settings.advanced.keepRecordings.label")}
        description={t("settings.advanced.keepRecordings.description")}
        descriptionMode={descriptionMode}
        grouped={grouped}
      />
    );
  },
);
