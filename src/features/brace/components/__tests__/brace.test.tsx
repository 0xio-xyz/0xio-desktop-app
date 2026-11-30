// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import "src/i18n";
import BracedPhones from "src/features/brace/components/BracedPhones";
import BracePanel from "src/features/brace/components/BracePanel";
import type { BracePairing, BraceSnapshot, BraceState } from "src/features/brace/hooks/useBrace";

afterEach(cleanup);

const phone = { key: "a", name: "iPhone 16", paired_at: 0, last_used: 0, nearby: true, busy: null };

function state(snap: Partial<BraceSnapshot>, qr: string | null = null): BraceState {
  return {
    snap: {
      on: true,
      phones: [phone],
      pairing: null,
      network: "listening",
      wifi: "en0",
      computer: "Mac",
      ...snap,
    },
    qr,
    setOn: vi.fn(),
    openPairing: vi.fn(),
    closePairing: vi.fn(),
    respond: vi.fn(),
    forget: vi.fn(),
    rename: vi.fn(),
  } as unknown as BraceState;
}

const pairing = (p: Partial<BracePairing>): BracePairing => ({
  stage: "waiting",
  code: null,
  name: null,
  expires_in: 120,
  ...p,
});

describe("Braced phones", () => {
  it("lists phones with their state and opens bracing", () => {
    const onBrace = vi.fn();
    render(<BracedPhones brace={state({})} onBrace={onBrace} />);
    expect(screen.getByText("iPhone 16")).toBeTruthy();
    expect(screen.getByText("Nearby")).toBeTruthy();
    fireEvent.click(screen.getByText("Brace a phone"));
    expect(onBrace).toHaveBeenCalled();
  });

  it("renames in place", () => {
    const s = state({});
    render(<BracedPhones brace={s} onBrace={vi.fn()} />);
    fireEvent.click(screen.getByText("Rename"));
    fireEvent.change(screen.getByLabelText("Rename"), { target: { value: "Work phone" } });
    fireEvent.click(screen.getByText("Save"));
    expect(s.rename).toHaveBeenCalledWith("a", "Work phone");
  });

  it("does nothing while bracing is off", () => {
    const onBrace = vi.fn();
    render(<BracedPhones brace={state({ on: false })} onBrace={onBrace} />);
    fireEvent.click(screen.getByText("Brace a phone"));
    expect(onBrace).not.toHaveBeenCalled();
    expect((screen.getByText("Forget") as HTMLButtonElement).disabled).toBe(true);
  });
});

describe("the Brace a phone panel", () => {
  it("shows the QR with Wi-Fi first", () => {
    render(
      <BracePanel brace={state({ pairing: pairing({}) }, "0xio-brace:{}")} onClose={vi.fn()} />,
    );
    expect(screen.getByAltText("QR code to brace a phone")).toBeTruthy();
    expect(screen.getByText("Reachable over")).toBeTruthy();
    expect(screen.getByText("2:00")).toBeTruthy();
  });

  it("waits on the code, then asks Reject or Brace", () => {
    const s = state({ pairing: pairing({ stage: "code", code: "482 913" }) });
    const { rerender } = render(<BracePanel brace={s} onClose={vi.fn()} />);
    expect(screen.getByTestId("brace-code").textContent).toBe("482 913");
    expect((screen.getByText("Waiting").closest("button") as HTMLButtonElement).disabled).toBe(
      true,
    );
    const review = state({
      pairing: pairing({ stage: "review", code: "482 913", name: "iPhone 16" }),
    });
    rerender(<BracePanel brace={review} onClose={vi.fn()} />);
    expect(screen.getByText("Brace iPhone 16?")).toBeTruthy();
    fireEvent.click(screen.getByText("Brace"));
    expect(review.respond).toHaveBeenCalledWith(true);
    fireEvent.click(screen.getByText("Reject"));
    expect(review.respond).toHaveBeenCalledWith(false);
  });

  it("says when bracing stopped", () => {
    const onClose = vi.fn();
    render(
      <BracePanel
        brace={state({ pairing: pairing({ stage: "stopped", code: "482 913" }) })}
        onClose={onClose}
      />,
    );
    expect(screen.getByRole("alert").textContent).toBe("Bracing stopped");
    fireEvent.click(screen.getByText("Close"));
    expect(onClose).toHaveBeenCalled();
  });
});
