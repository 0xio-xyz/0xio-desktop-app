import React, { useRef, useState } from "react";
import { useTranslation } from "src/i18n/react";
import type { TFunction } from "src/i18n/core";
import useMountEffect from "src/hooks/ui/useMountEffect";
import WalletAvatar from "src/shared/ui/WalletAvatar";
import { isWindowsHello } from "src/features/security/onboarding/biometricLabel";
import { Ic, Mark, PATHS, reducedMotion, useUnit } from "src/features/security/onboarding/ui";

type SceneId = "seal" | "sign" | "brace" | "circle" | "code";
type Plan = [number, [number, number]][];

/** Same order and timing as the phone app's tour: each beat waits its ms after it runs. */
const SCENES: { id: SceneId; icon: string; plan: Plan }[] = [
  {
    id: "seal",
    icon: PATHS.lock,
    plan: [
      [1300, [88, -10]],
      [1300, [96, -10]],
      [2200, [90, -10]],
    ],
  },
  {
    id: "sign",
    icon: PATHS.globe,
    plan: [
      [1100, [88, -10]],
      [1500, [96, -10]],
      [2200, [90, -10]],
    ],
  },
  {
    id: "brace",
    icon: PATHS.phone,
    plan: [
      [1400, [88, -10]],
      [1600, [96, -10]],
      [2000, [90, -10]],
    ],
  },
  {
    id: "circle",
    icon: PATHS.circles,
    plan: [
      [1200, [88, -10]],
      [1200, [96, -10]],
      [2000, [90, -10]],
    ],
  },
  {
    id: "code",
    icon: PATHS.code,
    plan: [
      [1200, [88, -10]],
      [1400, [96, -10]],
      [2200, [90, -10]],
    ],
  },
];
const SCENE_GAP = 700;
const FIRST_BEAT = 900;
const PECK = 180;
const REST: [number, number] = [94, -10];

export interface SetupCard {
  name: string | null;
  address: string | null;
  watch: boolean;
  password: boolean;
  biometric: "on" | "off" | "unset" | null;
  phrase: "sealed" | "written" | "hidden" | null;
  method: string;
}

const Ring = () => (
  <svg className="oct-ring" viewBox="0 0 20 20" aria-hidden="true">
    <circle cx="10" cy="10" r="6.5" fill="none" stroke="#0000db" strokeWidth="5" />
  </svg>
);
const Dots = ({ n }: { n: number }) => (
  <span className="sdots">
    {Array.from({ length: n }, (_, i) => (
      <i key={i} />
    ))}
  </span>
);
const Amt = ({ w }: { w: React.ReactNode[] }) => (
  <span className="amt">
    {w.map((x, i) => (
      <span key={i} className={`w${i}`}>
        {x}
      </span>
    ))}
  </span>
);

function Scene({ id, t }: { id: SceneId; t: TFunction }) {
  const here = isWindowsHello() ? t("onboarding.story.thisPc") : t("onboarding.story.thisMac");
  if (id === "seal")
    return (
      <>
        <div className="srow r1">
          <Ring />
          <b>OCT</b>
          <Amt w={["12,480.52", "10,480.52"]} />
        </div>
        <div className="srow r2">
          <Ring />
          <b>pOCT</b>
          <span className="enc">{t("onboarding.story.encrypted")}</span>
          <Amt w={["0", <Dots key="d" n={7} />]} />
        </div>
        <div className="chipm">2,000 OCT</div>
        <div className="split2">
          <i className="pub" />
          <i className="prv">
            <Dots n={6} />
          </i>
        </div>
        <div className="ends2">
          <span>
            {t("onboarding.story.public")}{" "}
            <b>
              <span className="w0">100%</span>
              <span className="w1">84%</span>
            </b>
          </span>
          <span>
            {t("onboarding.story.private")}{" "}
            <b>
              <span className="w0">0%</span>
              <span className="w1">16%</span>
            </b>
          </span>
        </div>
      </>
    );
  if (id === "sign")
    return (
      <>
        <div className="srow site">
          <span className="fav">
            <Mark size={18} />
          </span>
          <b>swap.0xio.xyz</b>
          <span className="src">{t("onboarding.story.extension")}</span>
        </div>
        <div className="codes">
          <span>418 205</span>
          <span className="hit">903 671</span>
          <span>276 840</span>
        </div>
        <div className="pair2">
          <span className="rj">{t("onboarding.story.reject")}</span>
          <span className="sg">{t("onboarding.story.signButton")}</span>
          <span className="done">{t("onboarding.story.signed")}</span>
        </div>
      </>
    );
  if (id === "brace")
    return (
      <>
        <div className="dev">
          <div className="phone">
            <span className="scr">
              <span className="lk">
                <Ic d={PATHS.lock} size={16} />
              </span>
              <span className="ok">{t("onboarding.story.sent")}</span>
            </span>
          </div>
          <div className="wire">
            <i />
            <i />
            <i />
            <i />
            <i />
          </div>
          <div className="mac">
            <span className="scr grid4">
              {Array.from({ length: 24 }, (_, i) => (
                <i key={i} style={{ transitionDelay: `${i * 40}ms` }} />
              ))}
            </span>
            <span className="stand" />
          </div>
        </div>
        <div className="srow lab">
          <b>{t("onboarding.story.proof")}</b>
          <Amt w={[t("onboarding.story.waiting"), here, "1.8 s"]} />
        </div>
      </>
    );
  if (id === "circle")
    return (
      <>
        <div className="srow bar">
          <span className="lk">
            <Ic d={PATHS.lock} size={14} />
          </span>
          <b className="mono">oct://0xio.oct</b>
          <span className="enc seal2">{t("onboarding.story.sealed")}</span>
        </div>
        <div className="site2">
          <i className="b1" />
          <i className="b2" />
          <i className="b3" />
          <i className="b4" />
        </div>
        <div className="srow mem">
          <b>{t("onboarding.story.members")}</b>
          <span className="avs">
            <span className="a1" />
            <span className="a2" />
            <span className="a3" />
          </span>
          <Amt w={["1", "3"]} />
        </div>
      </>
    );
  return (
    <>
      <div className="codebox mono">
        <span>
          <em>fn</em> transfer(to, amount)
        </span>
        <span>{"  require(amount > 0)"}</span>
        <span>{"  move(caller, to, amount)"}</span>
      </div>
      <div className="srow lab">
        <b>{t("onboarding.story.contract")}</b>
        <Amt
          w={[
            t("onboarding.story.compiling"),
            t("onboarding.story.deploying"),
            <span key="a" className="mono">
              oct4Hd2...Vq9e
            </span>,
          ]}
        />
      </div>
    </>
  );
}

function Sidebar({ on, unit }: { on: SceneId | null; unit: number }) {
  return (
    <div className="msd" aria-hidden="true">
      <span className="mk0">
        <Mark size={Math.round(unit * 1.4)} />
      </span>
      {SCENES.map((s) => (
        <span key={s.id} className={on === s.id ? "on" : ""}>
          <Ic d={s.icon} size={16} />
        </span>
      ))}
    </div>
  );
}

function Card({ card, unit }: { card: SetupCard; unit: number }) {
  const { t } = useTranslation();
  const rows: [string, string, boolean][] = [[t("onboarding.card.network"), "Octra", true]];
  if (card.watch) rows.push([t("addWallet.accessRow"), t("onboarding.card.viewOnly"), true]);
  rows.push([
    t("addWallet.password"),
    card.password ? t("onboarding.card.set") : t("onboarding.card.notSet"),
    card.password,
  ]);
  if (card.biometric)
    rows.push([
      card.method,
      card.biometric === "on"
        ? t("onboarding.card.on")
        : card.biometric === "off"
          ? t("onboarding.card.off")
          : t("onboarding.card.notSet"),
      card.biometric === "on",
    ]);
  if (card.phrase)
    rows.push([
      t("secret.phrase"),
      card.phrase === "sealed"
        ? t("onboarding.card.sealed")
        : card.phrase === "written"
          ? t("onboarding.card.written")
          : t("onboarding.card.hidden"),
      card.phrase !== "hidden",
    ]);
  return (
    <div className="fcard">
      <div className="fhead">
        {card.address ? (
          <WalletAvatar address={card.address} size={Math.round(unit * 3.5)} />
        ) : (
          <span className="avp" />
        )}
        <b>{card.name ?? t("onboarding.card.newWallet")}</b>
        {card.watch && <span className="tag">{t("onboarding.card.viewOnly")}</span>}
      </div>
      {card.address ? (
        <div key={card.address} className="addr fresh" aria-label={card.address}>
          {card.address.split("").map((c, i) => (
            <i key={i} aria-hidden="true" style={{ animationDelay: `${i * 14}ms` }}>
              {c}
            </i>
          ))}
        </div>
      ) : (
        <div className="addr" aria-hidden="true">
          oct<i className="ph">{"x".repeat(44)}</i>
        </div>
      )}
      {rows.map(([label, value, done]) => (
        <div key={label} className="frow">
          <span>{label}</span>
          <b className={done ? "" : "off"}>{value}</b>
        </div>
      ))}
    </div>
  );
}

/** Left half of setup: a small 0xio Desktop window that tours the app, then shows the wallet being made. */
export default function Story({ card, paused }: { card: SetupCard | null; paused: boolean }) {
  const { t } = useTranslation();
  const unit = useUnit();
  const still = useRef(reducedMotion());
  const [beat, setBeat] = useState({ i: 0, k: still.current ? 3 : 0, peck: false });
  const pausedRef = useRef(paused);
  pausedRef.current = paused || card !== null;

  useMountEffect(() => {
    if (still.current) return;
    const queue: [number, () => void][] = [];
    let timer: ReturnType<typeof setTimeout>;
    let peck: ReturnType<typeof setTimeout> | undefined;
    const build = () => {
      SCENES.forEach((sc, i) => {
        queue.push([SCENE_GAP, () => setBeat({ i, k: 0, peck: false })]);
        sc.plan.forEach(([ms], j) =>
          queue.push([
            ms,
            () => {
              setBeat({ i, k: j + 1, peck: true });
              peck = setTimeout(() => setBeat((b) => ({ ...b, peck: false })), PECK);
            },
          ]),
        );
      });
    };
    const run = () => {
      if (document.hidden || pausedRef.current) {
        timer = setTimeout(run, 500);
        return;
      }
      if (!queue.length) build();
      const [ms, fn] = queue.shift()!;
      fn();
      timer = setTimeout(run, ms);
    };
    timer = setTimeout(run, FIRST_BEAT);
    return () => {
      clearTimeout(timer);
      if (peck) clearTimeout(peck);
    };
  });

  const scene = SCENES[beat.i];
  const spot = beat.k ? scene.plan[beat.k - 1][1] : REST;

  return (
    <div className={`stage ${card ? "m-form" : "m-tour"}`} aria-hidden={card ? undefined : true}>
      <div className="tour">
        <div className="mini">
          <Sidebar on={scene.id} unit={unit} />
          <div className="mpane">
            <div className="tbox">
              <div className="line">{t(`onboarding.story.${scene.id}`)}</div>
              <div className="scbox">
                {SCENES.map((s) => (
                  <div
                    key={s.id}
                    className={`sc ${s.id}${s.id === scene.id ? ` on${beat.k >= 1 ? " s1" : ""}${beat.k >= 2 ? " s2" : ""}${beat.k >= 3 ? " s3" : ""}` : ""}`}
                  >
                    <Scene id={s.id} t={t} />
                  </div>
                ))}
                <div
                  className={`masc${beat.peck ? " peck" : ""}`}
                  style={{ left: `${spot[0]}%`, top: `${spot[1]}%` }}
                >
                  <span>
                    <Mark size={Math.round(unit * 2.25)} />
                  </span>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
      <div className="form">
        {card && (
          <div className="mini">
            <Sidebar on={null} unit={unit} />
            <div className="mpane">
              <Card card={card} unit={unit} />
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
