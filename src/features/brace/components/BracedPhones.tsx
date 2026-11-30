import { useState } from "react";
import { useTranslation } from "src/i18n/react";
import { Group, Row, TextAction, Toggle, Value } from "src/features/settings/components/parts";
import { lastUsedPhrase } from "src/features/dapp/components/PairedApps";
import type { BracedPhone, BraceState } from "src/features/brace/hooks/useBrace";

export function WifiTag() {
  const { t } = useTranslation();
  return (
    <span className="inline-flex h-5.5 items-center rounded-full bg-surface-highlight px-2 text-[0.75rem] font-medium text-content-secondary">
      {t("brace.wifi")}
    </span>
  );
}

export function WorkDots() {
  return (
    <span aria-hidden="true" className="brace-dots inline-flex items-center gap-0.75">
      <i />
      <i />
      <i />
      <i />
    </span>
  );
}

function PhoneStatus({ phone }: { phone: BracedPhone }) {
  const { t } = useTranslation();
  if (phone.busy)
    return (
      <Value>
        <span aria-hidden="true" className="size-1.5 rounded-full bg-accent" />
        {t("brace.computingNow")}
        <WorkDots />
      </Value>
    );
  if (phone.nearby)
    return (
      <Value>
        <span aria-hidden="true" className="size-1.5 rounded-full bg-positive" />
        {t("brace.nearby")}
      </Value>
    );
  return <Value muted>{lastUsedPhrase(t, phone.last_used)}</Value>;
}

function RenameRow({
  phone,
  onSave,
  onCancel,
}: {
  phone: BracedPhone;
  onSave: (name: string) => void;
  onCancel: () => void;
}) {
  const { t } = useTranslation();
  const [name, setName] = useState(phone.name);
  return (
    <form
      className="flex min-h-13 items-center justify-between gap-3 rounded-[14px] bg-surface-highlight px-1.5 py-1.5"
      onSubmit={(e) => {
        e.preventDefault();
        if (name.trim()) onSave(name.trim());
      }}
    >
      <input
        autoFocus
        value={name}
        maxLength={40}
        aria-label={t("brace.rename")}
        onChange={(e) => setName(e.target.value)}
        onKeyDown={(e) => e.key === "Escape" && onCancel()}
        className="h-9.5 min-w-0 flex-1 rounded-[11px] bg-surface-card px-2.5 text-body font-medium text-content outline-none focus-visible:ring-2 focus-visible:ring-accent"
      />
      <span className="flex shrink-0 items-center gap-1">
        <TextAction onClick={onCancel}>{t("common.cancel")}</TextAction>
        <button
          type="submit"
          disabled={!name.trim()}
          className="inline-flex h-7.5 cursor-pointer items-center rounded-full px-2.5 text-[0.8125rem] font-semibold text-content hover:bg-surface-card disabled:opacity-50"
        >
          {t("common.save")}
        </button>
      </span>
    </form>
  );
}

export default function BracedPhones({
  brace,
  onBrace,
}: {
  brace: BraceState;
  onBrace: () => void;
}) {
  const { t } = useTranslation();
  const { snap, setOn, forget, rename } = brace;
  const [renaming, setRenaming] = useState<string | null>(null);
  const on = snap?.on ?? false;
  const dim = on ? "" : "opacity-45";

  return (
    <Group caption={t("brace.title")}>
      <Row label={t("brace.switch")}>
        <Toggle
          on={on}
          label={t("brace.switch")}
          disabled={!snap}
          onChange={(v) => void setOn(v)}
        />
      </Row>
      <div
        className={`flex flex-col transition-opacity duration-200 ease-out motion-reduce:transition-none ${dim}`}
      >
        <Row label={t("brace.connection")}>
          <Value muted>{t("brace.wifi")}</Value>
        </Row>
        {snap?.phones.map((p) =>
          renaming === p.key ? (
            <RenameRow
              key={p.key}
              phone={p}
              onCancel={() => setRenaming(null)}
              onSave={(name) => {
                setRenaming(null);
                void rename(p.key, name);
              }}
            />
          ) : (
            <Row
              key={p.key}
              label={
                <>
                  <span className="truncate">{p.name}</span>
                  <WifiTag />
                </>
              }
            >
              <span className="mr-1.5">
                <PhoneStatus phone={p} />
              </span>
              <TextAction disabled={!on} onClick={() => setRenaming(p.key)}>
                {t("brace.rename")}
              </TextAction>
              <TextAction disabled={!on} onClick={() => void forget(p.key)}>
                {t("brace.forget")}
              </TextAction>
            </Row>
          ),
        )}
        <Row label={t("brace.bracePhone")} onClick={on ? onBrace : undefined}>
          <Value chevron />
        </Row>
      </div>
    </Group>
  );
}
