import { useTranslation } from "src/i18n/react";
import { Btn, SecretField, StepPane } from "src/features/security/onboarding/ui";
import { MIN_PASSWORD, strengthBars } from "src/features/security/onboarding/strength";

export default function PasswordStep({
  phase,
  value,
  onChange,
  first,
  busy,
  error = "",
  onNext,
}: {
  phase: "create" | "confirm";
  value: string;
  onChange: (v: string) => void;
  first: string;
  busy: boolean;
  error?: string;
  onNext: () => void;
}) {
  const { t } = useTranslation();
  const confirm = phase === "confirm";
  const bars = strengthBars(value);
  const mismatch = confirm && value.length > 0 && value.length >= first.length && value !== first;
  const ready = confirm ? value === first : value.length >= MIN_PASSWORD;
  const next = () => {
    if (ready && !busy) onNext();
  };
  const strengthWord = [
    t("addWallet.tooShort"),
    t("addWallet.strengthWeak"),
    t("addWallet.strengthFair"),
    t("addWallet.strengthGood"),
    t("addWallet.strengthStrong"),
  ][bars];
  const note =
    error || (confirm ? (mismatch ? t("addWallet.noMatch") : "") : value ? strengthWord : "");
  const label = confirm ? t("addWallet.passwordAgain") : t("addWallet.password");

  return (
    <StepPane
      title={confirm ? t("addWallet.againTitle") : t("addWallet.passwordTitle")}
      onSubmit={next}
      foot={
        <Btn onClick={next} disabled={!ready || busy} busy={busy}>
          {t("onboarding.continue")}
        </Btn>
      }
    >
      <SecretField
        key={phase}
        value={value}
        onChange={onChange}
        label={label}
        placeholder={confirm ? label : t("addWallet.passwordPlaceholder", { n: MIN_PASSWORD })}
        invalid={mismatch}
        disabled={busy}
      />
      <div className={`bars${confirm ? " hide" : ""}`} aria-hidden="true">
        {[1, 2, 3, 4].map((i) => (
          <i key={i} className={i <= bars ? "on" : ""} />
        ))}
      </div>
      <p className={`note${mismatch || error ? " neg" : ""}`} aria-live="polite">
        {note}
      </p>
    </StepPane>
  );
}
