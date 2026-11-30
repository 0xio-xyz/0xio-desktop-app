import React from "react";
import { useTranslation } from "src/i18n/react";
import WalletAvatar from "src/shared/ui/WalletAvatar";
import { middleCut } from "src/features/security/onboarding/StepParts";
import {
  Btn,
  Mark,
  PATHS,
  StepPane,
  SwitchRow,
  useUnit,
} from "src/features/security/onboarding/ui";

export default function ReadyStep({
  name,
  address,
  viewOnly,
  sealable,
  sealed,
  onSeal,
  sealRef,
  busy,
  error,
  onOpen,
}: {
  name: string;
  address: string;
  viewOnly: boolean;
  sealable: boolean;
  sealed: boolean;
  onSeal: () => void;
  sealRef: React.Ref<HTMLButtonElement>;
  busy: boolean;
  error: string;
  onOpen: () => void;
}) {
  const { t } = useTranslation();
  const unit = useUnit();
  return (
    <StepPane
      center
      hero={
        <div className="hero plain">
          <Mark size={Math.round(unit * 5.7)} />
        </div>
      }
      title={t("addWallet.readyTitle")}
      foot={
        <Btn onClick={onOpen} busy={busy} disabled={busy}>
          {t("addWallet.openWallet")}
        </Btn>
      }
    >
      <div className="info">
        <div className="ir">
          <span>{t("addWallet.nameRow")}</span>
          <b>
            <span className="nm">{name}</span>
            {viewOnly && <span className="tag">{t("onboarding.card.viewOnly")}</span>}
          </b>
        </div>
        <div className="ir">
          <span>Octra</span>
          <b title={address}>
            <WalletAvatar address={address} size={Math.round(unit * 1.6)} />
            <span className="mono">{middleCut(address)}</span>
          </b>
        </div>
      </div>
      {sealable && (
        <div className="rows mt">
          <SwitchRow
            icon={PATHS.lock}
            label={t("addWallet.sealTitle")}
            on={sealed}
            onToggle={onSeal}
            buttonRef={sealRef}
          />
        </div>
      )}
      <p className="note neg" aria-live="polite">
        {error}
      </p>
    </StepPane>
  );
}
