import React from "react";

interface TextareaProps
  extends React.TextareaHTMLAttributes<HTMLTextAreaElement> {
  variant?: "default" | "compact";
}

// SpeakBreezy: forwards its ref, so a dialog can focus it first.
export const Textarea = React.forwardRef<HTMLTextAreaElement, TextareaProps>(
  ({ className = "", variant = "default", ...props }, ref) => {
    const baseClasses =
      "px-2.5 py-1.5 text-sb-body bg-ctl border border-line-strong border-b-2 rounded-ctl text-start transition-colors duration-150 placeholder:text-ink-3 hover:bg-wash focus:outline-none focus:border-b-accent resize-y";

    const variantClasses = {
      default: "px-3 py-2 min-h-[100px]",
      compact: "px-2 py-1 min-h-[80px]",
    };

    return (
      <textarea
        ref={ref}
        className={`${baseClasses} ${variantClasses[variant]} ${className}`}
        {...props}
      />
    );
  },
);
Textarea.displayName = "Textarea";
