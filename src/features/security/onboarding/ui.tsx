import React, { useRef, useState, useSyncExternalStore } from "react";
import { useTranslation } from "src/i18n/react";
import { CAP } from "src/shared/ui/Mascot";

/** The setup's base unit in px, as in onboarding.css. */
const unitNow = () =>
  typeof window === "undefined"
    ? 14
    : Math.max(
        14,
        Math.min(17, Math.min(window.innerWidth * 0.0111111, window.innerHeight * 0.021)),
      );
const onResize = (cb: () => void) => {
  window.addEventListener("resize", cb);
  return () => window.removeEventListener("resize", cb);
};
export const useUnit = () => useSyncExternalStore(onResize, unitNow, unitNow);

export const reducedMotion = () =>
  typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

export function Mark({ size }: { size: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 100 100" role="img" aria-label="0xio">
      <path d={CAP} fill="var(--fg)" />
      <line
        x1="41"
        y1="72"
        x2="59"
        y2="28"
        stroke="var(--bg)"
        strokeWidth="12"
        strokeLinecap="round"
      />
    </svg>
  );
}

export const PATHS = {
  plus: "M5 12h14M12 5v14",
  down: "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M7 10l5 5 5-5M12 15V3",
  left: "m15 18-6-6 6-6",
  right: "m9 18 6-6-6-6",
  finger:
    "M12 10a2 2 0 0 0-2 2c0 1.02-.1 2.51-.26 4M14 13.12c0 2.38 0 6.38-1 8.88M17.29 21.02c.12-.6.43-2.3.5-3.02M2 12a10 10 0 0 1 18-6M2 16h.01M21.8 16c.2-2 .131-5.354 0-6M5 19.5C5.5 18 6 15 6 12a6 6 0 0 1 .34-2M8.65 22c.21-.66.45-1.32.57-2M9 6.8a6 6 0 0 1 9 5.2v2",
  face: "M3 7V5a2 2 0 0 1 2-2h2M17 3h2a2 2 0 0 1 2 2v2M21 17v2a2 2 0 0 1-2 2h-2M7 21H5a2 2 0 0 1-2-2v-2M8 14s1.5 2 4 2 4-2 4-2M9 9h.01M15 9h.01",
  lock: "M5 11h14a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a2 2 0 0 1 2-2zM7 11V7a5 5 0 0 1 10 0v4",
  spin: "M21 12a9 9 0 1 1-6.219-8.56",
  globe:
    "M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0M2 12h20M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z",
  circles: "M15 12a6 6 0 1 1-12 0 6 6 0 0 1 12 0M21 12a6 6 0 1 1-12 0 6 6 0 0 1 12 0",
  code: "m16 18 6-6-6-6M8 6l-6 6 6 6",
  phone: "M7 2h10a2 2 0 0 1 2 2v16a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2zM12 18h.01",
} as const;

export function Ic({ d, size, stroke = 2 }: { d: string; size: number; stroke?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={stroke}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={d} />
    </svg>
  );
}

export function Dots({ count, at }: { count: number; at: number }) {
  return (
    <span
      className="dots"
      role="progressbar"
      aria-valuemin={1}
      aria-valuemax={count}
      aria-valuenow={at + 1}
    >
      {Array.from({ length: count }, (_, i) => (
        <i key={i} className={i < at ? "dn" : i === at ? "on" : ""} />
      ))}
    </span>
  );
}

export function Header({ onBack, count, at }: { onBack?: () => void; count: number; at: number }) {
  const { t } = useTranslation();
  return (
    <div className="hd">
      {onBack ? (
        <button type="button" className="bk" onClick={onBack}>
          <Ic d={PATHS.left} size={16} />
          <span>{t("common.back")}</span>
        </button>
      ) : (
        <span />
      )}
      <Dots count={count} at={at} />
      <span />
    </div>
  );
}

export function Btn({
  kind = "pri",
  busy = false,
  className = "",
  children,
  ...rest
}: React.ButtonHTMLAttributes<HTMLButtonElement> & { kind?: "pri" | "sec"; busy?: boolean }) {
  return (
    <button type="button" className={`btn ${kind} ${className}`} aria-busy={busy} {...rest}>
      {busy ? (
        <>
          <span className="sp">
            <Ic d={PATHS.spin} size={16} />
          </span>
          <span className="inv">{children}</span>
        </>
      ) : (
        children
      )}
    </button>
  );
}

/** Title, body and footer of one step, as the board lays them out. */
export function StepPane({
  hero,
  title,
  center = false,
  children,
  foot,
  onSubmit,
}: {
  hero?: React.ReactNode;
  title: React.ReactNode;
  center?: boolean;
  children?: React.ReactNode;
  foot: React.ReactNode;
  onSubmit?: () => void;
}) {
  return (
    <>
      <div
        className={`pane in${center ? " ctr" : ""}`}
        onKeyDown={(e) => {
          if (!onSubmit || e.key !== "Enter" || e.nativeEvent.isComposing) return;
          if ((e.target as HTMLElement).tagName !== "INPUT") return;
          e.preventDefault();
          onSubmit();
        }}
      >
        {hero}
        <h1>{title}</h1>
        <div className="main">{children}</div>
      </div>
      <div className="foot">{foot}</div>
    </>
  );
}

export function SecretField({
  value,
  onChange,
  label,
  placeholder,
  invalid = false,
  disabled = false,
}: {
  value: string;
  onChange: (v: string) => void;
  label: string;
  placeholder: string;
  invalid?: boolean;
  disabled?: boolean;
}) {
  const { t } = useTranslation();
  const [shown, setShown] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  return (
    <div className={`fld${invalid ? " bad" : ""}`}>
      <input
        ref={input}
        type={shown ? "text" : "password"}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        placeholder={placeholder}
        aria-label={label}
        aria-invalid={invalid}
        autoComplete="new-password"
        spellCheck={false}
        autoFocus
        disabled={disabled}
      />
      <button
        type="button"
        className="eyeb"
        aria-pressed={shown}
        onClick={() => {
          setShown((v) => !v);
          input.current?.focus();
        }}
      >
        {shown ? t("addWallet.hide") : t("addWallet.show")}
      </button>
    </div>
  );
}

export function SwitchRow({
  icon,
  label,
  on,
  onToggle,
  buttonRef,
}: {
  icon: string;
  label: string;
  on: boolean;
  onToggle: () => void;
  buttonRef?: React.Ref<HTMLButtonElement>;
}) {
  return (
    <button
      ref={buttonRef}
      type="button"
      role="switch"
      aria-checked={on}
      className="sw"
      onClick={onToggle}
    >
      <span className="ti">
        <Ic d={icon} size={18} />
      </span>
      <span className="lb">{label}</span>
      <span className={`tg${on ? " on" : ""}`}>
        <i />
      </span>
    </button>
  );
}
