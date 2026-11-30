import React, { useRef, useState } from "react";
import { useTranslation } from "src/i18n/react";

export function NoteLine({
  negative = false,
  children,
}: {
  negative?: boolean;
  children?: React.ReactNode;
}) {
  return (
    <p
      aria-live="polite"
      className={`mt-2 min-h-5 text-meta leading-snug ${negative ? "text-danger" : "text-content-secondary"}`}
    >
      {children}
    </p>
  );
}

export function PasswordField({
  value,
  onChange,
  label,
  placeholder,
  invalid = false,
  autoComplete = "new-password",
  autoFocus = true,
  disabled,
}: {
  value: string;
  onChange: (v: string) => void;
  label: string;
  placeholder?: string;
  invalid?: boolean;
  autoComplete?: string;
  autoFocus?: boolean;
  disabled?: boolean;
}) {
  const { t } = useTranslation();
  const [shown, setShown] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  return (
    <div
      className={`h-12 flex items-center gap-2 pl-4 pr-1.5 rounded-xl bg-surface-input transition-shadow ${
        invalid ? "ring-1 ring-danger" : "focus-within:ring-1 focus-within:ring-content-muted/50"
      }`}
    >
      <input
        ref={input}
        type={shown ? "text" : "password"}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        placeholder={placeholder ?? label}
        aria-label={label}
        aria-invalid={invalid}
        autoComplete={autoComplete}
        spellCheck={false}
        autoFocus={autoFocus}
        disabled={disabled}
        className="flex-1 min-w-0 bg-transparent text-body text-content placeholder:text-content-muted outline-none disabled:opacity-60"
      />
      <button
        type="button"
        onClick={() => {
          setShown((v) => !v);
          input.current?.focus();
        }}
        aria-pressed={shown}
        disabled={disabled}
        className="h-9 px-3 rounded-lg text-meta font-semibold text-content-muted hover:text-content hover:bg-surface-highlight transition-colors cursor-pointer disabled:opacity-40"
      >
        {shown ? t("addWallet.hide") : t("addWallet.show")}
      </button>
    </div>
  );
}

export const middleCut = (address: string, head = 10, tail = 8) =>
  address.length > head + tail + 3
    ? `${address.slice(0, head)}...${address.slice(-tail)}`
    : address;
