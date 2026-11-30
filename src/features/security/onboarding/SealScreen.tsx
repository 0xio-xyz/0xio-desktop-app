import { useRef, useState } from "react";
import { useTranslation } from "src/i18n/react";
import useMountEffect from "src/hooks/ui/useMountEffect";
import { Ic, PATHS } from "src/features/security/onboarding/ui";

export const SEAL_HOLD_MS = 1500;

/** Full red warning before a seal. Keep unsealed is the default; sealing takes a held press. */
export default function SealScreen({ onKeep, onSeal }: { onKeep: () => void; onSeal: () => void }) {
  const { t } = useTranslation();
  const keep = useRef<HTMLButtonElement>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [holding, setHolding] = useState(false);

  const release = () => {
    if (timer.current) clearTimeout(timer.current);
    timer.current = null;
    setHolding(false);
  };
  const press = () => {
    if (timer.current) return;
    setHolding(true);
    timer.current = setTimeout(() => {
      timer.current = null;
      setHolding(false);
      onSeal();
    }, SEAL_HOLD_MS);
  };

  useMountEffect(() => {
    keep.current?.focus({ preventScroll: true });
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        release();
        onKeep();
      }
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("pointerup", release);
    window.addEventListener("pointercancel", release);
    window.addEventListener("blur", release);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("pointerup", release);
      window.removeEventListener("pointercancel", release);
      window.removeEventListener("blur", release);
      if (timer.current) clearTimeout(timer.current);
    };
  });

  return (
    <div className="red" role="alertdialog" aria-modal="true" aria-labelledby="seal-title">
      <div className="col">
        <div className="hd">
          <button type="button" className="bk" onClick={onKeep}>
            <Ic d={PATHS.left} size={16} />
            <span>{t("common.back")}</span>
          </button>
          <span />
          <span />
        </div>
        <div className="pane">
          <h1 id="seal-title">{t("onboarding.sealTitle")}</h1>
          <div className="rtx">
            <p>{t("onboarding.sealOnce")}</p>
            <p>{t("onboarding.sealFinal")}</p>
            <p>
              <b>{t("onboarding.sealBackup")}</b>
            </p>
          </div>
        </div>
        <div className="foot">
          <div className="pair">
            <button ref={keep} type="button" className="btn keep" onClick={onKeep}>
              {t("onboarding.keepUnsealed")}
            </button>
            <button
              type="button"
              className={`btn sealh${holding ? " holding" : ""}`}
              aria-label={t("onboarding.holdToSealLabel")}
              onPointerDown={press}
              onPointerLeave={release}
              onKeyDown={(e) => {
                if ((e.key === " " || e.key === "Enter") && !e.repeat) {
                  e.preventDefault();
                  press();
                }
              }}
              onKeyUp={(e) => {
                if (e.key === " " || e.key === "Enter") release();
              }}
            >
              <span className="fill" />
              <span className="lbl">{t("onboarding.holdToSeal")}</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
