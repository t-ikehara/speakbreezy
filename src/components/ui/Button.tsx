import React from "react";

interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?:
    | "primary"
    | "primary-soft"
    | "secondary"
    | "outline"
    | "warning"
    | "danger"
    | "danger-ghost"
    | "ghost";
  size?: "sm" | "md" | "lg";
}

export const Button: React.FC<ButtonProps> = ({
  children,
  className = "",
  variant = "primary",
  size = "md",
  ...props
}) => {
  // SpeakBreezy: Windows 11's buttons in our palette (mocks/settings-v3.html).
  const baseClasses =
    "inline-flex items-center justify-center gap-2 whitespace-nowrap rounded-ctl border transition-colors focus:outline-none focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent disabled:cursor-not-allowed disabled:border-dashed disabled:bg-transparent disabled:text-ink-3 cursor-pointer";

  const variantClasses = {
    primary:
      "font-semibold text-on-accent bg-accent border-accent hover:bg-accent-hover hover:border-accent-hover",
    "primary-soft": "text-text bg-sel border-transparent hover:bg-wash",
    secondary: "text-text bg-ctl border-line-strong hover:bg-wash",
    outline: "text-text bg-ctl border-line-strong hover:bg-wash",
    warning: "text-text bg-ctl border-line-strong hover:bg-wash",
    danger:
      "font-semibold text-on-accent bg-error border-error hover:bg-error/85",
    "danger-ghost":
      "text-error border-transparent hover:bg-error-wash focus:bg-error-wash",
    ghost: "text-current border-transparent hover:bg-wash",
  };

  const sizeClasses = {
    sm: "min-h-8 px-3 py-[5px] text-sb-body",
    md: "min-h-8 px-3 py-[5px] text-sb-body",
    lg: "min-h-10 px-4 py-2 text-sb-body",
  };

  return (
    <button
      className={`${baseClasses} ${variantClasses[variant]} ${sizeClasses[size]} ${className}`}
      {...props}
    >
      {children}
    </button>
  );
};
