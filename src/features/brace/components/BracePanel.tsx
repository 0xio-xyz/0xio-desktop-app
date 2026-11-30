import { useMemo, useState, type CSSProperties } from "react";
import { useTranslation } from "src/i18n/react";
import useMountEffect from "src/hooks/ui/useMountEffect";
import { qrDataUrl } from "src/lib/qr";
import Mascot from "src/shared/ui/Mascot";
import { Btn, Pair } from "src/shared/ui/look";
import { KV, PanelCaption, StatusPanel } from "src/features/settings/components/parts";
import type { BraceState } from "src/features/brace/hooks/useBrace";

function Steps({ at }: { at: number }) {
  return (
    <span aria-hidden="true" className="inline-flex items-center gap-1">
      {[0, 1, 2].map((i) => (
        <i
          key={i}
          className={`size-1.25 rounded-full transition-colors duration-200 ease-out motion-reduce:transition-none ${i <= at ? "bg-content" : "bg-content-muted/40"}`}
        />
      ))}
    </span>
  );
}

function useCountdown(seconds: number, onEnd: () => void) {
  const [left, setLeft] = useState(seconds);
  useMountEffect(() => {
    const started = Date.now();
    const timer = setInterval(() => {
      const rest = Math.max(0, seconds - Math.floor((Date.now() - started) / 1000));
      setLeft(rest);
      if (rest === 0) {
        clearInterval(timer);
        onEnd();
      }
    }, 1000);
    return () => clearInterval(timer);
  });
  return `${Math.floor(left / 60)}:${String(left % 60).padStart(2, "0")}`;
}

function QrStep({
  qr,
  seconds,
  onExpired,
  onCancel,
}: {
  qr: string;
  seconds: number;
  onExpired: () => void;
  onCancel: () => void;
}) {
  const { t } = useTranslation();
  const src = useMemo(
    () => qrDataUrl(qr, { level: "M", width: 440, margin: 1, dark: "#000000", light: "#ffffff" }),
    [qr],
  );
  const left = useCountdown(seconds, onExpired);
  return (
    <>
      <div className="mx-auto mt-4.5 rounded-[22px] bg-white p-3">
        <img
          src={src}
          alt={t("brace.qrLabel")}
          width={220}
          height={220}
          className="block size-55"
        />
      </div>
      <p className="mt-3 text-center text-meta text-content-muted tabular-nums">{left}</p>
      <div className="mt-2">
        <KV label={t("brace.reachableOver")} value={t("brace.wifi")} muted />
      </div>
      <Btn className="mt-3 w-full" size="sm" onClick={onCancel}>
        {t("common.cancel")}
      </Btn>
    </>
  );
}

function Waiting() {
  const { t } = useTranslation();
  return (
    <span
      className="inline-flex items-center justify-center gap-1.5 [&_.oxio-mascot]:[--mascot-body:currentColor]!"
      style={{ "--mascot-cut": "var(--color-content)" } as CSSProperties}
    >
      <Mascot id="brace-waiting" phase="ld" size={18} />
      {t("pairing.waiting")}
    </span>
  );
}

const BRACED_MS = 2500;

function BracedDone({ onDone }: { onDone: () => void }) {
  useMountEffect(() => {
    const timer = setTimeout(onDone, BRACED_MS);
    return () => clearTimeout(timer);
  });
  return null;
}

export default function BracePanel({ brace, onClose }: { brace: BraceState; onClose: () => void }) {
  const { t } = useTranslation();
  const { snap, qr, respond, openPairing } = brace;
  const pairing = snap?.pairing ?? null;
  const stage = pairing?.stage ?? "waiting";
  const step = stage === "waiting" ? 0 : stage === "braced" ? 2 : stage === "review" ? 2 : 1;

  return (
    <StatusPanel>
      <PanelCaption right={<Steps at={step} />}>{t("brace.bracePhone")}</PanelCaption>
      {stage === "waiting" && qr && (
        <QrStep
          key={qr}
          qr={qr}
          seconds={pairing?.expires_in ?? 120}
          onExpired={() => void openPairing()}
          onCancel={onClose}
        />
      )}
      {stage === "braced" && (
        <div className="flex flex-col items-center gap-2 py-8">
          <BracedDone onDone={onClose} />
          <Mascot id="brace-done" phase="ok" size={48} />
          <span className="text-lead font-semibold text-content">{t("brace.braced")}</span>
          <span className="inline-flex h-5.5 items-center rounded-full bg-surface-highlight px-2 text-[0.75rem] font-medium text-content-secondary">
            {t("brace.wifi")}
          </span>
        </div>
      )}
      {(stage === "code" || stage === "review" || stage === "stopped") && (
        <>
          <div className="mt-3.5 min-h-12">
            {pairing?.name && (
              <>
                <p className="text-meta font-medium text-content-secondary">
                  {t("brace.appOn", { name: pairing.name })}
                </p>
                <p className="mt-1 text-lead font-semibold text-content">
                  {t("brace.ask", { name: pairing.name })}
                </p>
              </>
            )}
          </div>
          <div
            className={`mt-3 rounded-2xl bg-surface-highlight px-4 py-3 transition-opacity duration-200 ${stage === "stopped" ? "opacity-50" : ""}`}
          >
            <p className="text-meta text-content-secondary">{t("pairing.code")}</p>
            <p
              className="mt-1 text-[1.75rem] font-mono tracking-[0.12em] text-content tabular-nums"
              data-testid="brace-code"
            >
              {pairing?.code ?? "000 000"}
            </p>
          </div>
          <div className="mt-2">
            <KV label={t("brace.canRead")} value={t("brace.privateBalance")} muted />
            <KV label={t("brace.canNever")} value={t("brace.signOrSpend")} muted />
            <KV label={t("brace.connection")} value={t("brace.wifi")} muted />
          </div>
          {stage === "stopped" ? (
            <>
              <p className="mt-2 text-center text-meta text-danger" role="alert">
                {t("brace.stopped")}
              </p>
              <Btn className="mt-3 w-full" size="sm" onClick={onClose}>
                {t("common.close")}
              </Btn>
            </>
          ) : (
            <Pair
              className="mt-4"
              left={
                <Btn
                  size="sm"
                  onClick={() => (stage === "review" ? void respond(false) : onClose())}
                >
                  {t("pairing.reject")}
                </Btn>
              }
              right={
                <Btn
                  size="sm"
                  weight="primary"
                  disabled={stage !== "review"}
                  onClick={() => void respond(true)}
                >
                  {stage === "review" ? t("brace.brace") : <Waiting />}
                </Btn>
              }
            />
          )}
        </>
      )}
    </StatusPanel>
  );
}
