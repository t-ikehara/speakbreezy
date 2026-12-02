import React from "react";

interface InputProps extends React.InputHTMLAttributes<HTMLInputElement> {
  variant?: "default" | "compact";
}

export const Input: React.FC<InputProps> = ({
  className = "",
  variant = "default",
  disabled,
  ...props
}) => {
  const baseClasses =
    "min-h-8 px-2.5 text-sb-body bg-ctl border border-line-strong border-b-2 rounded-ctl text-start transition-colors duration-150 placeholder:text-ink-3";

  const interactiveClasses = disabled
    ? "cursor-not-allowed border-dashed bg-transparent text-ink-3"
    : "hover:bg-wash focus:outline-none focus:border-b-accent";

  const variantClasses = {
    default: "py-1.5",
    compact: "py-1",
  } as const;

  return (
    <input
      className={`${baseClasses} ${variantClasses[variant]} ${interactiveClasses} ${className}`}
      disabled={disabled}
      {...props}
    />
  );
};
