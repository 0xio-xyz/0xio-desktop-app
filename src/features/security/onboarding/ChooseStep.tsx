import { useTranslation } from "src/i18n/react";
import { Ic, PATHS } from "src/features/security/onboarding/ui";

export default function ChooseStep({
  onCreate,
  onImport,
}: {
  onCreate: () => void;
  onImport: () => void;
}) {
  const { t } = useTranslation();
  const rows = [
    { id: "create", icon: PATHS.plus, label: t("onboarding.createNew"), onClick: onCreate },
    { id: "import", icon: PATHS.down, label: t("onboarding.importWallet"), onClick: onImport },
  ];
  return (
    <div className="pane wl in">
      <h1>{t("onboarding.welcome")}</h1>
      <div className="list">
        {rows.map((r) => (
          <button key={r.id} type="button" className="row" onClick={r.onClick}>
            <span className="ti">
              <Ic d={r.icon} size={18} />
            </span>
            <span className="lb">{r.label}</span>
            <span className="ch">
              <Ic d={PATHS.right} size={16} />
            </span>
          </button>
        ))}
      </div>
    </div>
  );
}
