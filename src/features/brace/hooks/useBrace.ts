import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import useMountEffect from "src/hooks/ui/useMountEffect";
import { logger } from "src/lib/logger";

export type BraceJob = "amount" | "refresh" | "range" | "history" | "key_owner" | "migration";

export interface BracedPhone {
  key: string;
  name: string;
  paired_at: number;
  last_used: number;
  nearby: boolean;
  busy: BraceJob | null;
}

export interface BracePairing {
  stage: "waiting" | "code" | "review" | "braced" | "stopped";
  code: string | null;
  name: string | null;
  expires_in: number;
}

export interface BraceSnapshot {
  on: boolean;
  phones: BracedPhone[];
  pairing: BracePairing | null;
  network: "off" | "no_wifi" | "listening";
  wifi: string | null;
  computer: string;
  qr?: string;
}

export function useBrace() {
  const [snap, setSnap] = useState<BraceSnapshot | null>(null);
  const [qr, setQr] = useState<string | null>(null);

  useMountEffect(() => {
    let alive = true;
    invoke<BraceSnapshot>("brace_state")
      .then((s) => alive && setSnap(s))
      .catch((err) => logger.warn("brace", "could not read the brace state", err));
    const off = listen<BraceSnapshot>("brace-changed", (e) => setSnap(e.payload));
    return () => {
      alive = false;
      void off.then((f) => f());
    };
  });

  const call = async (command: string, args?: Record<string, unknown>) => {
    try {
      const s = await invoke<BraceSnapshot>(command, args);
      setSnap(s);
      return s;
    } catch (err) {
      logger.warn("brace", `${command} failed`, err);
      return null;
    }
  };

  const openPairing = async () => {
    const s = await call("brace_pair_open");
    setQr(s?.qr ?? null);
  };

  const closePairing = async () => {
    setQr(null);
    await call("brace_pair_close");
  };

  return {
    snap,
    qr,
    setOn: (on: boolean) => {
      if (!on) setQr(null);
      return call("brace_set_on", { on });
    },
    openPairing,
    closePairing,
    respond: (approve: boolean) => call("brace_pair_respond", { approve }),
    forget: (key: string) => call("brace_forget", { key }),
    rename: (key: string, name: string) => call("brace_rename", { key, name }),
  };
}

export type BraceState = ReturnType<typeof useBrace>;
