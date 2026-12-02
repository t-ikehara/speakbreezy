import React from "react";

interface SettingsGroupProps {
  title?: string;
  description?: string;
  children: React.ReactNode;
}

export const SettingsGroup: React.FC<SettingsGroupProps> = ({
  title,
  description,
  children,
}) => {
  return (
    <div className="space-y-1">
      {title && (
        <div>
          <h2 className="text-xs font-semibold text-ink-3 tracking-wide">
            {title}
          </h2>
          {description && (
            <p className="text-xs text-ink-3 mt-1">{description}</p>
          )}
        </div>
      )}
      {/* SpeakBreezy: rows divided by rules, no box (mocks/settings-v2.html). */}
      <div className="divide-y divide-line border-b border-line">
        {children}
      </div>
    </div>
  );
};
