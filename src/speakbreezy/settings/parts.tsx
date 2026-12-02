// Small pieces the SpeakBreezy settings pages share (mocks/settings-v2.html).
import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { ChevronRight } from "lucide-react";

/** A page's title, with an optional control on its right. */
export const PageTitle: React.FC<{
  title: string;
  lead?: string;
  right?: React.ReactNode;
}> = ({ title, lead, right }) => (
  <header className="space-y-0.5">
    <div className="flex items-center gap-3">
      <h1 className="text-xl font-semibold tracking-tight">{title}</h1>
      {right && <div className="ms-auto flex items-center gap-2">{right}</div>}
    </div>
    {lead && <p className="text-sm text-ink-2">{lead}</p>}
  </header>
);

/** A row that only states something (no setting behind it). */
export const InfoRow: React.FC<{
  title: string;
  description?: string;
  icon?: React.ReactNode;
  right?: React.ReactNode;
}> = ({ title, description, icon, right }) => (
  <div className="flex items-center gap-3 min-h-11 py-1.5">
    {icon && (
      <span className="grid place-items-center size-6 shrink-0 rounded-md bg-wash text-ink-2">
        {icon}
      </span>
    )}
    <div className="min-w-0 flex-1">
      <h3 className="text-sm font-medium">{title}</h3>
      {description && <p className="text-xs text-ink-3">{description}</p>}
    </div>
    {right && <div className="shrink-0">{right}</div>}
  </div>
);

/** A small grey label, such as "Coming soon". */
export const Tag: React.FC<{ children: React.ReactNode }> = ({ children }) => (
  <span className="rounded-full bg-wash px-2 py-0.5 text-xs text-ink-2">
    {children}
  </span>
);

/**
 * The folded "More" at the end of a page, for settings rarely touched. The
 * summary names what's inside, so it can be found without opening it.
 */
export const Details: React.FC<{
  summary: string;
  children: React.ReactNode;
}> = ({ summary, children }) => {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  return (
    <div className="border-b border-line">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
        className="flex w-full items-center gap-2 py-3 text-sm text-ink-2 cursor-pointer focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary rounded"
      >
        <ChevronRight
          size={14}
          className={`transition-transform ${open ? "rotate-90" : ""}`}
        />
        {t("speakbreezy.settings.more")}
        {!open && (
          <span className="ms-auto truncate text-xs text-ink-3">{summary}</span>
        )}
      </button>
      {open && <div className="divide-y divide-line pb-1">{children}</div>}
    </div>
  );
};

/** A notice band at the top of a page or under a row. */
export const StateBand: React.FC<{
  level: "warning" | "error" | "info";
  title: string;
  body?: string;
  action?: React.ReactNode;
}> = ({ level, title, body, action }) => {
  const tone =
    level === "warning"
      ? "bg-warning-wash text-warning"
      : level === "error"
        ? "bg-error-wash text-error"
        : "bg-wash text-text";
  return (
    <div
      role={level === "info" ? "status" : "alert"}
      className={`flex items-start gap-3 rounded-md px-3 py-2.5 text-sm ${tone}`}
    >
      <div className="min-w-0 flex-1">
        <p className="font-semibold">{title}</p>
        {body && <p className="text-ink-2">{body}</p>}
      </div>
      {action && <div className="self-center shrink-0">{action}</div>}
    </div>
  );
};
