import { useRef, useState } from "react";
import { useTranslation } from "src/i18n/react";
import WalletAvatar from "src/shared/ui/WalletAvatar";
import useMountEffect from "src/hooks/ui/useMountEffect";
import { walletBridge } from "src/services/wallet/walletBridge";
import { getBalance } from "src/services/network/networkService";
import { formatOCT } from "src/lib/format";
import {
  detectSecret,
  replaceWord,
  type Detection,
  type SecretChecks,
} from "src/features/security/onboarding/readSecret";
import { loadSecretChecks } from "src/features/security/onboarding/wordlist";
import { middleCut } from "src/features/security/onboarding/StepParts";
import { Btn, StepPane, useUnit } from "src/features/security/onboarding/ui";

const SECRET_INPUT_MAX = 1024;
const RESOLVE_AFTER = 350;

export type FoundWallet =
  | { kind: "phrase"; words: string[]; address: string; isPadded: boolean }
  | { kind: "key"; key: string; address: string; isPadded: boolean }
  | { kind: "address"; address: string };

export default function SecretStep({
  existing,
  initialText = "",
  onText,
  onFound,
  busy,
  error = "",
  onNext,
}: {
  existing: string[];
  initialText?: string;
  onText?: (text: string) => void;
  onFound?: (found: FoundWallet | null) => void;
  busy: boolean;
  error?: string;
  onNext: (found: FoundWallet) => void;
}) {
  const { t } = useTranslation();
  const unit = useUnit();
  const [text, setText] = useState(initialText);
  const [checks, setChecks] = useState<SecretChecks | null>(null);
  const [detection, setDetection] = useState<Detection>({ kind: "empty" });
  const [failed, setFailed] = useState(false);
  const [found, setFound] = useState<FoundWallet | null>(null);
  const [balance, setBalance] = useState<number | null>(null);
  const seq = useRef(0);
  const latest = useRef(initialText);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);

  useMountEffect(() => {
    let alive = true;
    loadSecretChecks()
      .then((c) => {
        if (!alive) return;
        setChecks(c);
        if (latest.current) read(latest.current, c);
      })
      .catch(() => {});
    return () => {
      alive = false;
      seq.current++;
      if (timer.current) clearTimeout(timer.current);
    };
  });

  const readBalance = (address: string, run: number) =>
    getBalance(address)
      .then((r) => {
        if (run === seq.current) setBalance(r.balance);
      })
      .catch(() => {});

  const resolve = async (d: Detection, run: number) => {
    try {
      let next: FoundWallet;
      if (d.kind === "phrase") {
        const p = await walletBridge.previewSecret(d.words.join(" "));
        next = { kind: "phrase", words: d.words, address: p.address, isPadded: p.is_padded };
      } else if (d.kind === "key") {
        const p = await walletBridge.previewSecret(d.key);
        next = { kind: "key", key: d.key, address: p.address, isPadded: p.is_padded };
      } else if (d.kind === "address") {
        next = { kind: "address", address: d.address };
      } else {
        return;
      }
      if (run !== seq.current) return;
      setFound(next);
      onFound?.(next);
      void readBalance(next.address, run);
    } catch {
      if (run === seq.current) setFailed(true);
    }
  };

  const read = (input: string, using: SecretChecks | null = checks) => {
    const value = input.slice(0, SECRET_INPUT_MAX);
    latest.current = value;
    setText(value);
    onText?.(value);
    const run = ++seq.current;
    if (timer.current) clearTimeout(timer.current);
    setFound(null);
    onFound?.(null);
    setFailed(false);
    setBalance(null);
    if (!using) {
      setDetection({ kind: "empty" });
      return;
    }
    const d = detectSecret(value, using);
    setDetection(d);
    if (d.kind === "phrase" || d.kind === "key" || d.kind === "address")
      timer.current = setTimeout(
        () => void resolve(d, run),
        d.kind === "address" ? 0 : RESOLVE_AFTER,
      );
  };

  const paste = () =>
    navigator.clipboard
      .readText()
      .then((v) => {
        read(v.trim());
        const kind = checks
          ? detectSecret(v.trim().slice(0, SECRET_INPUT_MAX), checks).kind
          : "key";
        if (!["empty", "address", "evmAddress"].includes(kind))
          void walletBridge.clearPastedSecret(v).catch(() => {});
      })
      .catch(() => {});

  const duplicate = !!found && existing.includes(found.address);
  const ready = !!found && !duplicate && !busy;
  const next = () => {
    if (found && ready) onNext(found);
  };

  let note = "";
  let negative = false;
  if (detection.kind === "typing" && detection.count > 1)
    note = t("addWallet.detectCount", { n: detection.count, target: detection.target });
  else if (detection.kind === "tooMany") {
    negative = true;
    note = t("addWallet.detectTooMany", { n: detection.count });
  } else if (detection.kind === "badWord")
    note = t("addWallet.detectBadWord", { word: detection.word });
  else if (detection.kind === "phrase" && failed) {
    negative = true;
    note = t("addWallet.phraseInvalid");
  } else if (detection.kind === "key" && failed) {
    negative = true;
    note = t("addWallet.keyInvalid");
  } else if (detection.kind === "evmKey") {
    negative = true;
    note = t("addWallet.detectEvmKey");
  } else if (detection.kind === "evmAddress") {
    negative = true;
    note = t("addWallet.detectEvmAddress");
  }
  if (error) {
    negative = true;
    note = error;
  }

  const tag = !found
    ? null
    : duplicate
      ? t("addWallet.alreadyAdded")
      : found.kind === "phrase"
        ? t("onboarding.tagPhrase")
        : found.kind === "key"
          ? t("addWallet.kindKey")
          : t("onboarding.tagAddress");
  const suggestion = detection.kind === "badWord" ? detection.suggestion : null;

  return (
    <StepPane
      title={t("addWallet.addTitle")}
      foot={
        <Btn onClick={next} disabled={!ready} busy={busy}>
          {found?.kind === "address" ? t("onboarding.addViewOnly") : t("onboarding.import")}
        </Btn>
      }
    >
      <div className="ta">
        <textarea
          value={text}
          maxLength={SECRET_INPUT_MAX}
          onChange={(e) => read(e.target.value)}
          autoFocus
          autoComplete="off"
          autoCorrect="off"
          autoCapitalize="off"
          spellCheck={false}
          aria-label={t("addWallet.fieldLabel")}
          placeholder={t("addWallet.fieldPlaceholder")}
        />
        <div className="tarow">
          <button type="button" className="chip" onClick={paste}>
            {t("addWallet.paste")}
          </button>
          {tag && <span className={`tag${duplicate ? " neg" : ""}`}>{tag}</span>}
        </div>
      </div>
      <p className={`note${negative ? " neg" : ""}`} aria-live="polite">
        {note}
      </p>
      <div className="slot">
        {suggestion && (
          <button
            type="button"
            className="chip acc"
            onClick={() => {
              if (detection.kind === "badWord")
                read(replaceWord(text, detection.index, suggestion));
            }}
          >
            {t("addWallet.useWord", { word: suggestion })}
          </button>
        )}
        {found && (
          <div className="found">
            <WalletAvatar address={found.address} size={Math.round(unit * 2.25)} />
            <span className="ad mono">{middleCut(found.address)}</span>
            {!duplicate && balance !== null && (
              <span className="bal">
                {formatOCT(balance)} <i>OCT</i>
              </span>
            )}
          </div>
        )}
      </div>
    </StepPane>
  );
}
