import React, { useCallback, useRef, useState } from "react";
import { useNavigate } from "src/lib/router";
import { flushSync } from "react-dom";
import { useTranslation } from "src/i18n/react";
import { useWallet, type WalletData } from "src/contexts/useWallet";
import { walletBridge } from "src/services/wallet/walletBridge";
import { biometricService } from "src/services/wallet/biometricService";
import useMountEffect from "src/hooks/ui/useMountEffect";
import "src/css/onboarding.css";
import Story, { type SetupCard } from "src/features/security/onboarding/Story";
import ChooseStep from "src/features/security/onboarding/ChooseStep";
import SecretStep, { type FoundWallet } from "src/features/security/onboarding/SecretStep";
import PasswordStep from "src/features/security/onboarding/PasswordStep";
import PhraseStep from "src/features/security/onboarding/PhraseStep";
import BiometricStep from "src/features/security/onboarding/BiometricStep";
import ReadyStep from "src/features/security/onboarding/ReadyStep";
import SealScreen from "src/features/security/onboarding/SealScreen";
import { Header } from "src/features/security/onboarding/ui";
import { biometricLabel } from "src/features/security/onboarding/biometricLabel";
import { authErrorText } from "src/features/security/components/PhraseReveal";
import { logger } from "src/lib/logger";

type Flow = "choose" | "create" | "import";
type StepId = "secret" | "password" | "confirm" | "phrase" | "biometric" | "ready";

/** The wallet is saved on Confirm; every step after it is one way. */
function stepsFor(flow: Exclude<Flow, "choose">, biometric: boolean): StepId[] {
  const bio: StepId[] = biometric ? ["biometric"] : [];
  if (flow === "create") return ["password", "confirm", "phrase", ...bio, "ready"];
  return ["secret", "password", "confirm", ...bio, "ready"];
}

const messageOf = (err: unknown, fallback: string) =>
  err instanceof Error ? err.message : typeof err === "string" && err ? err : fallback;

export default function OnboardingScreen() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { wallets, setIsInitialized, setIsLocked, setWallets, setActiveWallet } = useWallet();
  const [flow, setFlow] = useState<Flow>("choose");
  const [at, setAt] = useState(0);
  const [password, setPassword] = useState("");
  const [again, setAgain] = useState("");
  const [secretText, setSecretText] = useState("");
  const [found, setFound] = useState<FoundWallet | null>(null);
  const [saved, setSaved] = useState<WalletData[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [biometric, setBiometric] = useState(false);
  const [bioOn, setBioOn] = useState(false);
  const [written, setWritten] = useState(false);
  const [sealPick, setSealPick] = useState(false);
  const [red, setRed] = useState(false);
  const passwordApplied = useRef(false);
  const sealSwitch = useRef<HTMLButtonElement>(null);
  const alive = useRef(true);
  const method = biometricLabel();

  useMountEffect(() => {
    alive.current = true;
    biometricService
      .isAvailable()
      .then((r) => {
        if (alive.current) setBiometric(r.available);
      })
      .catch(() => {});
    return () => {
      alive.current = false;
    };
  });

  const steps = flow === "choose" ? [] : stepsFor(flow, biometric);
  const step = steps[at];
  const savedWallet = saved?.find((w) => w.is_active) ?? saved?.[0] ?? null;

  const start = (next: Flow) => {
    setFlow(next);
    setAt(0);
    setPassword("");
    setAgain("");
    setSecretText("");
    setFound(null);
    setSaved(null);
    setError("");
    setBioOn(false);
    setWritten(false);
    setSealPick(false);
    setRed(false);
    passwordApplied.current = false;
  };

  const go = (to: number) => {
    setError("");
    setAt(to);
  };

  const finish = useCallback(
    (list: WalletData[]) => {
      flushSync(() => {
        setWallets(list);
        setActiveWallet(list.find((w) => w.is_active) || list[0]);
        setIsInitialized(true);
        setIsLocked(false);
      });
      navigate("/");
    },
    [setWallets, setActiveWallet, setIsInitialized, setIsLocked, navigate],
  );

  const save = async (): Promise<WalletData[]> => {
    let list = saved;
    if (!list) {
      if (flow === "create") {
        list = [await walletBridge.create(password, false)];
        logger.info("onboarding", "wallet created");
      } else if (found?.kind === "address") {
        list = [await walletBridge.importAddress(found.address)];
        logger.info("onboarding", "view-only wallet added");
      } else if (found?.kind === "phrase") {
        list = await walletBridge.importMnemonic(found.words, password);
        passwordApplied.current = true;
        logger.info("onboarding", "wallet imported from a recovery phrase");
      } else if (found?.kind === "key") {
        list = [await walletBridge.importPrivateKey(found.key, password)];
        passwordApplied.current = true;
        logger.info("onboarding", "wallet imported from a private key");
      } else {
        throw new Error(t("wallet.importFailed"));
      }
      if (flow === "create") passwordApplied.current = true;
      setSaved(list);
    }
    if (!passwordApplied.current) {
      await walletBridge.setPassword(password);
      passwordApplied.current = true;
    }
    return list;
  };

  const saveAndContinue = async () => {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      await save();
      if (alive.current) go(at + 1);
    } catch (err) {
      logger.warn("onboarding", "save failed");
      if (alive.current)
        setError(authErrorText(err, t) ?? messageOf(err, t("wallet.creationFailed")));
    } finally {
      if (alive.current) setBusy(false);
    }
  };

  const enableBiometric = async () => {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      await biometricService.enable(password);
      if (!alive.current) return;
      setBioOn(true);
      go(at + 1);
    } catch {
      if (alive.current) setError(t("addWallet.biometricFailed", { method }));
    } finally {
      if (alive.current) setBusy(false);
    }
  };

  const open = async () => {
    if (busy || !saved || !savedWallet) return;
    if (!sealPick) return finish(saved);
    setBusy(true);
    setError("");
    try {
      await walletBridge.sealWallet(savedWallet.id);
      logger.info("onboarding", "sealed: phrase and key export off");
      finish(
        saved.map((w) =>
          w.id === savedWallet.id ? { ...w, exportable: false, needs_backup: false } : w,
        ),
      );
    } catch (err) {
      if (alive.current) {
        setError(messageOf(err, t("backup.saveFailed")));
        setBusy(false);
      }
    }
  };

  const closeRed = (sealed: boolean) => {
    setRed(false);
    if (sealed) setSealPick(true);
    requestAnimationFrame(() => sealSwitch.current?.focus({ preventScroll: true }));
  };

  const back = () => {
    if (step === "password" || at === 0) start("choose");
    else go(at - 1);
  };
  const canBack =
    flow !== "choose" && !busy && (step === "secret" || step === "password" || step === "confirm");

  let body: React.ReactNode = null;
  if (step === "secret")
    body = (
      <SecretStep
        existing={(wallets ?? []).map((w) => w.address)}
        initialText={secretText}
        onText={setSecretText}
        onFound={setFound}
        busy={busy}
        error={error}
        onNext={(f) => {
          setFound(f);
          go(at + 1);
        }}
      />
    );
  else if (step === "password")
    body = (
      <PasswordStep
        phase="create"
        value={password}
        onChange={setPassword}
        first={password}
        busy={false}
        onNext={() => {
          setAgain("");
          go(at + 1);
        }}
      />
    );
  else if (step === "confirm")
    body = (
      <PasswordStep
        phase="confirm"
        value={again}
        onChange={(v) => {
          setAgain(v);
          setError("");
        }}
        first={password}
        busy={busy}
        error={error}
        onNext={() => void saveAndContinue()}
      />
    );
  else if (step === "phrase" && savedWallet)
    body = (
      <PhraseStep
        walletId={savedWallet.id}
        password={password}
        onDone={async () => {
          const list = await walletBridge.markBackedUp(savedWallet.id);
          if (!alive.current) return;
          setSaved(list);
          setWritten(true);
          go(at + 1);
        }}
      />
    );
  else if (step === "biometric")
    body = (
      <BiometricStep
        method={method}
        busy={busy}
        error={error}
        onUse={() => void enableBiometric()}
        onSkip={() => go(at + 1)}
      />
    );
  else if (step === "ready" && savedWallet)
    body = (
      <ReadyStep
        name={savedWallet.name}
        address={savedWallet.address}
        viewOnly={savedWallet.wallet_type === "watch"}
        sealable={flow === "create"}
        sealed={sealPick}
        onSeal={() => (sealPick ? setSealPick(false) : setRed(true))}
        sealRef={sealSwitch}
        busy={busy}
        error={error}
        onOpen={() => void open()}
      />
    );

  const past = (x: StepId) => steps.includes(x) && at > steps.indexOf(x);
  const card: SetupCard | null =
    flow === "choose"
      ? null
      : {
          name: savedWallet?.name ?? null,
          address: savedWallet?.address ?? found?.address ?? null,
          watch: found?.kind === "address",
          password: past("confirm") || !!saved,
          biometric: !biometric ? null : bioOn ? "on" : past("biometric") ? "off" : "unset",
          phrase: flow !== "create" ? null : sealPick ? "sealed" : written ? "written" : "hidden",
          method,
        };

  return (
    <div data-look="ext" className="onb">
      <div className="split">
        <Story card={card} paused={red} />
        <div className="side">
          <div className="col">
            {flow === "choose" ? (
              <ChooseStep onCreate={() => start("create")} onImport={() => start("import")} />
            ) : (
              <>
                <Header onBack={canBack ? back : undefined} count={steps.length} at={at} />
                <React.Fragment key={`${flow}-${step}`}>{body}</React.Fragment>
              </>
            )}
          </div>
        </div>
      </div>
      {red && <SealScreen onKeep={() => closeRed(false)} onSeal={() => closeRed(true)} />}
    </div>
  );
}
