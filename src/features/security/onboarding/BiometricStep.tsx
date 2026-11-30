import { useTranslation } from "src/i18n/react";
import { isWindowsHello } from "src/features/security/onboarding/biometricLabel";
import { Btn, Ic, PATHS, StepPane } from "src/features/security/onboarding/ui";

export default function BiometricStep({
  method,
  busy,
  error,
  onUse,
  onSkip,
}: {
  method: string;
  busy: boolean;
  error: string;
  onUse: () => void;
  onSkip: () => void;
}) {
  const { t } = useTranslation();
  return (
    <StepPane
      center
      hero={
        <div className="hero">
          <Ic d={isWindowsHello() ? PATHS.face : PATHS.finger} size={52} stroke={1.5} />
        </div>
      }
      title={t("addWallet.biometricTitle", { method })}
      foot={
        <div className="pair">
          <Btn kind="sec" onClick={onSkip} disabled={busy}>
            {t("addWallet.notNow")}
          </Btn>
          <Btn onClick={onUse} busy={busy} disabled={busy}>
            {t("addWallet.useBiometric", { method })}
          </Btn>
        </div>
      }
    >
      <p className="note neg" aria-live="polite">
        {error}
      </p>
    </StepPane>
  );
}
