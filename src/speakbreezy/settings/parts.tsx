// Pieces the SpeakBreezy settings pages share (mocks/settings-v3.html).
import React, { useState } from "react";
import { Icon, Mark, type IconName, type MarkKind } from "./marks";

/** The page's title: 28px, Display. */
export const PageTitle: React.FC<{ children: React.ReactNode }> = ({
  children,
}) => (
  <h1 className="mt-1 mb-4 font-sb-display text-sb-title font-semibold">
    {children}
  </h1>
);

/** A section: a heading and its card of rows. */
export const Section: React.FC<{
  title?: string;
  aside?: React.ReactNode;
  children: React.ReactNode;
}> = ({ title, aside, children }) => (
  <section className="mt-5 first-of-type:mt-0">
    {title && (
      <h2 className="mb-1.5 flex items-center gap-2 text-sb-body font-semibold">
        {title}
        {aside && (
          <span className="text-sb-caption font-normal text-ink-2">
            {aside}
          </span>
        )}
      </h2>
    )}
    <div className="divide-y divide-line rounded-ctl border border-card-line bg-card">
      {children}
    </div>
  </section>
);

/** A note under a section, in the quiet 12px text. */
export const Note: React.FC<{ children: React.ReactNode }> = ({ children }) => (
  <p className="mx-0.5 mt-1.5 text-sb-caption text-ink-2">{children}</p>
);

/** A row that states something, with what goes on its right. */
export const Row: React.FC<{
  title: React.ReactNode;
  description?: React.ReactNode;
  lead?: React.ReactNode;
  right?: React.ReactNode;
  /** Not built yet: the name is quiet and the right side says why. */
  off?: boolean;
}> = ({ title, description, lead, right, off }) => (
  <div className="flex min-h-12 items-center gap-3 px-3.5 py-2">
    {lead}
    <div className="min-w-0 flex-1">
      <p className={off ? "text-ink-3" : undefined}>{title}</p>
      {description && (
        <p className="text-sb-caption text-ink-2">{description}</p>
      )}
    </div>
    {right && (
      <div className="flex max-w-[62%] shrink-0 flex-wrap items-center justify-end gap-2 text-end">
        {right}
      </div>
    )}
  </div>
);

/** A row that goes to another page. */
export const LinkRow: React.FC<{
  icon?: IconName;
  lead?: React.ReactNode;
  title: React.ReactNode;
  description?: React.ReactNode;
  value?: React.ReactNode;
  onClick: () => void;
}> = ({ icon, lead, title, description, value, onClick }) => (
  <button
    type="button"
    onClick={onClick}
    className="flex min-h-12 w-full cursor-pointer items-center gap-3 px-3.5 py-2 text-start first:rounded-t-ctl last:rounded-b-ctl hover:bg-wash focus:outline-none focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent"
  >
    {icon && <Icon name={icon} />}
    {lead}
    <span className="min-w-0 flex-1">
      <span className="block">{title}</span>
      {description && (
        <span className="block text-sb-caption text-ink-2">{description}</span>
      )}
    </span>
    <span className="flex shrink-0 flex-wrap items-center justify-end gap-2 text-end">
      {value}
      <Icon name="chevronRight" size={12} />
    </span>
  </button>
);

/**
 * The folded "Details" at the end of a page, for settings rarely touched. The
 * summary names what's inside, so it can be found without opening it.
 */
export const Details: React.FC<{
  title: string;
  summary: string;
  children: React.ReactNode;
}> = ({ title, summary, children }) => {
  const [open, setOpen] = useState(false);
  return (
    <div>
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
        className="flex min-h-12 w-full cursor-pointer items-center gap-3 rounded-ctl px-3.5 py-2 text-start hover:bg-wash focus:outline-none focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent"
      >
        <span className="min-w-0 flex-1">
          <span className="block">{title}</span>
          <span className="block text-sb-caption text-ink-2">{summary}</span>
        </span>
        <span
          className={`transition-transform duration-[120ms] motion-reduce:transition-none ${open ? "rotate-180" : ""}`}
        >
          <Icon name="chevronDown" size={12} />
        </span>
      </button>
      {open && (
        <div className="divide-y divide-line border-t border-line ps-3.5">
          {children}
        </div>
      )}
    </div>
  );
};

/** A notice band at the top of a page: plain (in progress), warning or failure. */
export const Band: React.FC<{
  mark: MarkKind;
  title: string;
  children?: React.ReactNode;
  action?: React.ReactNode;
}> = ({ mark, title, children, action }) => {
  const tone =
    mark === "warn"
      ? "border-warn-line bg-warning-wash"
      : mark === "fail"
        ? "border-error bg-error-wash"
        : "border-line-strong bg-card";
  return (
    <div
      role={mark === "warn" || mark === "fail" ? "alert" : "status"}
      className={`mb-2 flex items-start gap-3 rounded-ctl border py-3 ps-3.5 pe-3 ${tone}`}
    >
      <Mark kind={mark} />
      <div className="min-w-0 flex-1">
        <p className="font-semibold">{title}</p>
        {children}
        {action && <div className="mt-2 flex flex-wrap gap-2">{action}</div>}
      </div>
    </div>
  );
};

/** A promise the app keeps: a lock and no switch. */
export const Pledge: React.FC<{
  children: React.ReactNode;
  detail?: React.ReactNode;
}> = ({ children, detail }) => (
  <li className="flex items-start gap-2.5 py-1">
    <span className="mt-0.5">
      <Mark kind="lock" />
    </span>
    <div>
      {children}
      {detail && (
        <span className="block text-sb-caption text-ink-2">{detail}</span>
      )}
    </div>
  </li>
);

export const Pledges: React.FC<{ children: React.ReactNode }> = ({
  children,
}) => <ul className="px-3.5 pt-1.5 pb-2">{children}</ul>;

/** "Not yet": a dashed tag for something planned. */
export const Soon: React.FC<{ children: React.ReactNode }> = ({ children }) => (
  <span className="inline-flex h-5 items-center whitespace-nowrap rounded-ctl border border-dashed border-line-strong px-1.5 text-sb-caption font-normal text-ink-2">
    {children}
  </span>
);

/** A text link in the wisteria. */
export const TextButton: React.FC<{
  onClick: () => void;
  children: React.ReactNode;
  /** For a button that shows and hides something. */
  expanded?: boolean;
}> = ({ onClick, children, expanded }) => (
  <button
    type="button"
    onClick={onClick}
    aria-expanded={expanded}
    className="cursor-pointer rounded-sm text-accent underline underline-offset-2 focus:outline-none focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent"
  >
    {children}
  </button>
);
