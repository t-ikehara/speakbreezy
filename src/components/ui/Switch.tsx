import React from "react";
import { useTranslation } from "react-i18next";

interface SwitchProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  /** Names the switch for assistive tech when no visible label points at it. */
  ariaLabel?: string;
  /** The id of a visible label that names the switch. */
  ariaLabelledBy?: string;
}

/** The on/off switch on its own; ToggleSwitch puts it in a settings row. */
export const Switch: React.FC<SwitchProps> = ({
  checked,
  onChange,
  disabled = false,
  ariaLabel,
  ariaLabelledBy,
}) => {
  const { t } = useTranslation();
  return (
    <label
      className={`flex items-center gap-2.5 text-sb-body ${disabled ? "cursor-not-allowed text-ink-3" : "cursor-pointer"}`}
    >
      {/* SpeakBreezy: Windows 11's switch, with its state written beside it (mocks/settings-v3.html). */}
      <span aria-hidden="true" className="min-w-[2em] text-end">
        {checked ? t("speakbreezy.settings.on") : t("speakbreezy.settings.off")}
      </span>
      <input
        type="checkbox"
        aria-label={ariaLabel}
        aria-labelledby={ariaLabelledBy}
        value=""
        className="sr-only peer"
        checked={checked}
        disabled={disabled}
        onChange={(e) => onChange(e.target.checked)}
      />
      <div className="relative h-5 w-10 shrink-0 rounded-full border border-line-strong bg-ctl peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-accent after:absolute after:start-[3px] after:top-[3px] after:size-3 after:rounded-full after:bg-ink-2 after:transition-[inset-inline-start] after:duration-[120ms] after:content-[''] peer-checked:border-accent peer-checked:bg-accent peer-checked:after:start-[23px] peer-checked:after:bg-on-accent peer-disabled:border-dashed peer-disabled:opacity-60 motion-reduce:after:transition-none"></div>
    </label>
  );
};
