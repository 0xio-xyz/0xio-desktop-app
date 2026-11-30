import { useRef, useState } from "react";
import { Trans, useTranslation } from "src/i18n/react";
import useMountEffect from "src/hooks/ui/useMountEffect";
import { walletBridge } from "src/services/wallet/walletBridge";
import { Btn, StepPane } from "src/features/security/onboarding/ui";

const MASK = (i: number) => `${2.2 + ((i * 37) % 5) * 0.55}em`;

/** The phrase shows only while held; I wrote them down waits until it was shown once. */
export default function PhraseStep({
  walletId,
  password,
  onDone,
}: {
  walletId: string;
  password: string;
  onDone: () => Promise<void>;
}) {
  const { t } = useTranslation();
  const [words, setWords] = useState<string[] | null>(null);
  const [shown, setShown] = useState(false);
  const [seen, setSeen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const alive = useRef(true);

  useMountEffect(() => {
    alive.current = true;
    walletBridge
      .exportMnemonic(walletId, password)
      .then((list) => {
        if (alive.current) setWords(list);
      })
      .catch(() => {
        if (alive.current) setError(t("backup.readFailed"));
      });
    const hide = () => setShown(false);
    window.addEventListener("pointerup", hide);
    window.addEventListener("pointercancel", hide);
    window.addEventListener("blur", hide);
    return () => {
      alive.current = false;
      window.removeEventListener("pointerup", hide);
      window.removeEventListener("pointercancel", hide);
      window.removeEventListener("blur", hide);
      void walletBridge.endReveal().catch(() => {});
    };
  });

  const hold = () => {
    if (!words) return;
    setShown(true);
    setSeen(true);
  };
  const keyHold = (e: React.KeyboardEvent) => {
    if ((e.key === " " || e.key === "Enter") && !e.repeat) {
      e.preventDefault();
      hold();
    }
  };
  const keyRelease = (e: React.KeyboardEvent) => {
    if (e.key === " " || e.key === "Enter") setShown(false);
  };

  const done = async () => {
    if (busy || !seen) return;
    setBusy(true);
    setError("");
    try {
      await onDone();
    } catch {
      if (alive.current) {
        setError(t("backup.saveFailed"));
        setBusy(false);
      }
    }
  };

  const count = words?.length ?? 12;
  return (
    <StepPane
      title={t("secret.phrase")}
      foot={
        <div className="pair">
          <Btn
            kind="sec"
            disabled={!words}
            onPointerDown={hold}
            onKeyDown={keyHold}
            onKeyUp={keyRelease}
            onClick={(e) => e.preventDefault()}
          >
            {t("onboarding.holdToShow")}
          </Btn>
          <Btn onClick={() => void done()} disabled={!seen} busy={busy}>
            {t("backup.wrote")}
          </Btn>
        </div>
      }
    >
      <div
        className="grid"
        data-testid="phrase-grid"
        role="button"
        tabIndex={0}
        aria-label={t("onboarding.holdToShow")}
        onPointerDown={hold}
        onKeyDown={keyHold}
        onKeyUp={keyRelease}
      >
        {Array.from({ length: count }, (_, i) => (
          <span key={i} className="cell">
            <small>{i + 1}</small>
            {shown && words ? <b>{words[i]}</b> : <em style={{ width: MASK(i) }} />}
          </span>
        ))}
      </div>
      <div className="risk">
        <Trans i18nKey="onboarding.phraseRisk" components={{ b: <b /> }} />
      </div>
      <p className="note neg" aria-live="polite">
        {error}
      </p>
    </StepPane>
  );
}
