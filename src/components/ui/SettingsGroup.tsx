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
    <div className="space-y-1.5">
      {title && (
        <div className="flex items-baseline gap-2">
          <h2 className="text-sb-body font-semibold">{title}</h2>
          {description && (
            <p className="text-sb-caption text-ink-2">{description}</p>
          )}
        </div>
      )}
      {/* SpeakBreezy: one card, rows divided by rules (mocks/settings-v3.html). */}
      <div className="divide-y divide-line rounded-ctl border border-card-line bg-card">
        {children}
      </div>
    </div>
  );
};
