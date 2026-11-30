// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { MemoryRouter } from "src/lib/router";
import "src/i18n";

const ADDRESS = `oct${"7".repeat(44)}`;
const WORDS = ["abandon", "ability", "able", "about", "above", "absent", "zoo"];
const PHRASE12 = [
  "able",
  "zoo",
  "about",
  "above",
  "absent",
  "ability",
  "able",
  "zoo",
  "about",
  "above",
  "absent",
  "abandon",
];

const m = vi.hoisted(() => ({
  create: vi.fn(),
  exportMnemonic: vi.fn(),
  exportPrivateKey: vi.fn(),
  preview: vi.fn(),
  importMnemonic: vi.fn(),
  importPrivateKey: vi.fn(),
  importAddress: vi.fn(),
  wordlist: vi.fn(),
  available: vi.fn(),
  enable: vi.fn(),
  balance: vi.fn(),
  setWallets: vi.fn(),
  finishSeal: vi.fn(),
  clearPasted: vi.fn(),
  markBackedUp: vi.fn(),
  sealWallet: vi.fn(),
  setPassword: vi.fn(),
  endReveal: vi.fn(),
  wallets: [] as { address: string }[],
}));
vi.mock("src/services/wallet/walletBridge", () => ({
  walletBridge: {
    create: (...a: unknown[]) => m.create(...a),
    exportMnemonic: (...a: unknown[]) => m.exportMnemonic(...a),
    exportPrivateKey: (...a: unknown[]) => m.exportPrivateKey(...a),
    previewSecret: (...a: unknown[]) => m.preview(...a),
    importMnemonic: (...a: unknown[]) => m.importMnemonic(...a),
    importPrivateKey: (...a: unknown[]) => m.importPrivateKey(...a),
    importAddress: (...a: unknown[]) => m.importAddress(...a),
    mnemonicWordlist: (...a: unknown[]) => m.wordlist(...a),
    markBackedUp: (...a: unknown[]) => m.markBackedUp(...a),
    sealWallet: (...a: unknown[]) => m.sealWallet(...a),
    setPassword: (...a: unknown[]) => m.setPassword(...a),
    finishSeal: (...a: unknown[]) => m.finishSeal(...a),
    endReveal: (...a: unknown[]) => m.endReveal(...a),
    clearPastedSecret: (...a: unknown[]) => m.clearPasted(...a),
  },
}));
vi.mock("src/services/wallet/biometricService", () => ({
  biometricService: {
    isAvailable: (...a: unknown[]) => m.available(...a),
    enable: (...a: unknown[]) => m.enable(...a),
  },
}));
vi.mock("src/services/network/networkService", () => ({
  getBalance: (...a: unknown[]) => m.balance(...a),
}));
vi.mock("src/shared/ui/WalletAvatar", () => ({ default: () => null }));
vi.mock("src/contexts/useWallet", () => ({
  useWallet: () => ({
    wallets: m.wallets,
    setIsInitialized: vi.fn(),
    setIsLocked: vi.fn(),
    setWallets: m.setWallets,
    setActiveWallet: vi.fn(),
  }),
}));

import OnboardingScreen from "src/features/security/screens/OnboardingScreen";

const created = {
  id: "w1",
  name: "Wallet 1",
  address: ADDRESS,
  wallet_type: "hd",
  is_active: true,
  created_at: 0,
  source: "mnemonic",
  needs_backup: true,
};

const show = () =>
  render(
    <MemoryRouter>
      <OnboardingScreen />
    </MemoryRouter>,
  );

const type = (label: string, value: string) =>
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
const press = (name: string | RegExp) => fireEvent.click(screen.getByRole("button", { name }));
const settle = () => act(() => new Promise((r) => setTimeout(r, 10)));

beforeEach(() => {
  for (const f of Object.values(m)) if (typeof f === "function") f.mockReset();
  m.wallets = [];
  m.create.mockResolvedValue(created);
  m.exportMnemonic.mockResolvedValue(PHRASE12);
  m.markBackedUp.mockResolvedValue([{ ...created, needs_backup: false }]);
  m.sealWallet.mockResolvedValue(undefined);
  m.setPassword.mockResolvedValue(undefined);
  m.endReveal.mockResolvedValue(undefined);
  m.available.mockResolvedValue({ available: false, type: 0 });
  m.wordlist.mockResolvedValue(WORDS);
  m.balance.mockResolvedValue({ balance: 2_500_000, nonce: 0 });
});
afterEach(cleanup);

const heading = (name: string) => screen.findByRole("heading", { name });
const disabled = (name: string | RegExp) =>
  screen.getByRole("button", { name }).hasAttribute("disabled");

const toPhrase = async () => {
  press(/Create new wallet/);
  type("Password", "correct horse 9");
  press("Continue");
  type("Confirm password", "correct horse 9");
  press("Continue");
  await heading("Recovery phrase");
  await settle();
};

const writtenDown = async () => {
  fireEvent.pointerDown(screen.getByText("Hold to show").closest("button")!);
  fireEvent.pointerUp(window);
  press("I wrote them down");
  await heading("Your wallet is ready");
};

describe("Welcome", () => {
  it("offers only Create new wallet and Import wallet, with no helper lines", () => {
    const { container } = show();
    expect(screen.getByRole("heading", { name: "Welcome to 0xio" })).toBeTruthy();
    const side = container.querySelector(".side")!;
    const rows = [...side.querySelectorAll("button")].map((b) => b.textContent);
    expect(rows).toEqual(["Create new wallet", "Import wallet"]);
    expect(side.textContent).not.toMatch(/Watch|Advanced|Generate|Use a recovery/);
  });
});

describe("Create", () => {
  it("saves on Confirm, shows the phrase only while held, then marks it written down", async () => {
    show();
    await toPhrase();
    expect(m.create).toHaveBeenCalledWith("correct horse 9", false);
    expect(m.exportMnemonic).toHaveBeenCalledWith("w1", "correct horse 9");
    const grid = screen.getByTestId("phrase-grid");
    expect(grid.textContent).not.toContain("zoo");
    expect(disabled("I wrote them down")).toBe(true);
    expect(screen.queryByRole("button", { name: "Back" })).toBeNull();

    fireEvent.pointerDown(screen.getByText("Hold to show").closest("button")!);
    expect(grid.textContent).toContain("zoo");
    fireEvent.pointerUp(window);
    expect(grid.textContent).not.toContain("zoo");
    expect(disabled("I wrote them down")).toBe(false);

    press("I wrote them down");
    expect(await heading("Your wallet is ready")).toBeTruthy();
    expect(m.markBackedUp).toHaveBeenCalledWith("w1");
  });

  it("asks for Touch ID after the phrase when the system has it", async () => {
    m.available.mockResolvedValue({ available: true, type: 2 });
    m.enable.mockResolvedValue(undefined);
    show();
    await settle();
    await toPhrase();
    fireEvent.pointerDown(screen.getByText("Hold to show").closest("button")!);
    fireEvent.pointerUp(window);
    press("I wrote them down");
    expect(await heading("Unlock with Touch ID?")).toBeTruthy();
    press("Use Touch ID");
    expect(await heading("Your wallet is ready")).toBeTruthy();
    expect(m.enable).toHaveBeenCalledWith("correct horse 9");
  });

  it("asks for the password on its own step, then a separate confirmation", async () => {
    show();
    press(/Create new wallet/);
    expect(screen.queryByLabelText("Confirm password")).toBeNull();
    type("Password", "short");
    expect(disabled("Continue")).toBe(true);
    type("Password", "long enough 1");
    press("Continue");
    type("Confirm password", "long enough 2");
    expect(await screen.findByText("Passwords do not match")).toBeTruthy();
    expect(disabled("Continue")).toBe(true);
  });

  it("Back on Create a password returns to Welcome and keeps nothing", async () => {
    show();
    press(/Create new wallet/);
    type("Password", "correct horse 9");
    press("Continue");
    press("Back");
    expect(screen.getByRole("heading", { name: "Create a password" })).toBeTruthy();
    press("Back");
    expect(screen.getByRole("heading", { name: "Welcome to 0xio" })).toBeTruthy();
    press(/Create new wallet/);
    expect((screen.getByLabelText("Password") as HTMLInputElement).value).toBe("");
    expect(m.create).not.toHaveBeenCalled();
  });

  it("Keep unsealed, Back and Escape leave the seal off", async () => {
    show();
    await toPhrase();
    await writtenDown();
    const seal = () => screen.getByRole("switch", { name: "Seal recovery phrase" });
    for (const leave of ["keep", "back", "escape"]) {
      fireEvent.click(seal());
      const dialog = screen.getByRole("alertdialog");
      expect(dialog.textContent).toContain(
        "Your recovery phrase was shown once in the previous step. After sealing, it can't be shown or accessed again.",
      );
      expect(dialog.textContent).toContain("This action cannot be undone.");
      expect(document.activeElement?.textContent).toBe("Keep unsealed");
      if (leave === "keep") press("Keep unsealed");
      else if (leave === "back") press("Back");
      else fireEvent.keyDown(window, { key: "Escape" });
      expect(screen.queryByRole("alertdialog")).toBeNull();
      expect(seal().getAttribute("aria-checked")).toBe("false");
    }
    press("Open wallet");
    expect(m.sealWallet).not.toHaveBeenCalled();
    expect(m.setWallets).toHaveBeenCalled();
  });

  it("seals only after a 1.5 s hold, then on Open wallet", async () => {
    show();
    await toPhrase();
    await writtenDown();
    fireEvent.click(screen.getByRole("switch", { name: "Seal recovery phrase" }));
    const holdBtn = screen.getByRole("button", { name: "Hold to seal this wallet" });
    fireEvent.pointerDown(holdBtn);
    await act(() => new Promise((r) => setTimeout(r, 600)));
    fireEvent.pointerUp(window);
    await act(() => new Promise((r) => setTimeout(r, 1100)));
    expect(screen.getByRole("alertdialog")).toBeTruthy();

    fireEvent.pointerDown(holdBtn);
    await act(() => new Promise((r) => setTimeout(r, 1600)));
    expect(screen.queryByRole("alertdialog")).toBeNull();
    const seal = screen.getByRole("switch", { name: "Seal recovery phrase" });
    expect(seal.getAttribute("aria-checked")).toBe("true");
    expect(m.sealWallet).not.toHaveBeenCalled();

    press("Open wallet");
    await settle();
    expect(m.sealWallet).toHaveBeenCalledWith("w1");
    const list = m.setWallets.mock.calls[m.setWallets.mock.calls.length - 1][0];
    expect(list[0]).toMatchObject({ exportable: false, needs_backup: false });
  });
});

describe("Import field", () => {
  const open = async () => {
    show();
    press(/Import wallet/);
    await settle();
  };
  const field = () => screen.getByLabelText("Phrase, key or address");
  const tag = () => document.querySelector(".tarow .tag")?.textContent;

  it("detects a phrase after a pause and previews the wallet Rust derives, with its balance", async () => {
    m.preview.mockResolvedValue({ kind: "phrase", address: ADDRESS, is_padded: false });
    await open();
    fireEvent.change(field(), { target: { value: `${"abandon ".repeat(11)}about` } });
    expect(m.preview).not.toHaveBeenCalled();
    expect(await screen.findByText("Phrase")).toBeTruthy();
    expect(m.preview).toHaveBeenCalledWith(`${"abandon ".repeat(11)}about`);
    expect(await screen.findByText("2.5")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Import" })).toBeTruthy();
  });

  it("detects a private key", async () => {
    const key = `${"B".repeat(43)}=`;
    m.preview.mockResolvedValue({ kind: "key", address: ADDRESS, is_padded: false });
    await open();
    fireEvent.change(field(), { target: { value: key } });
    await screen.findByText("Private key");
    expect(tag()).toBe("Private key");
    expect(m.preview).toHaveBeenCalledWith(key);
  });

  it("reads an Octra address at once as view only, without asking Rust", async () => {
    await open();
    fireEvent.change(field(), { target: { value: ADDRESS } });
    await settle();
    expect(tag()).toBe("Address (view only)");
    expect(screen.getByRole("button", { name: "Add view only" })).toBeTruthy();
    expect(m.preview).not.toHaveBeenCalled();
  });

  it("says when the wallet is already added and will not add it", async () => {
    m.wallets = [{ address: ADDRESS }];
    await open();
    fireEvent.change(field(), { target: { value: ADDRESS } });
    await settle();
    expect(tag()).toBe("Already added");
    expect(disabled("Add view only")).toBe(true);
  });

  it("names EVM keys and addresses", async () => {
    await open();
    fireEvent.change(field(), { target: { value: `0x${"a".repeat(64)}` } });
    expect(screen.getByText(/EVM private keys cannot be imported/)).toBeTruthy();
    fireEvent.change(field(), { target: { value: `0x${"a".repeat(40)}` } });
    expect(screen.getByText(/This is a 0x address/)).toBeTruthy();
  });

  it("fixes a mistyped word in one press", async () => {
    m.preview.mockResolvedValue({ kind: "phrase", address: ADDRESS, is_padded: false });
    await open();
    const typo = `${"abandon ".repeat(5)}abandn ${"abandon ".repeat(5)}about`;
    fireEvent.change(field(), { target: { value: typo } });
    expect(screen.getByText("“abandn” is not a recovery word.")).toBeTruthy();
    press("Use “abandon”");
    expect((field() as HTMLTextAreaElement).value).toBe(`${"abandon ".repeat(11)}about`);
    expect(await screen.findByText("Phrase")).toBeTruthy();
  });

  it("clears a pasted secret from the clipboard through Rust, and leaves a pasted address", async () => {
    const phrase = `${"abandon ".repeat(11)}about`;
    const readText = vi.fn(async () => `${phrase}\n`);
    Object.assign(navigator, { clipboard: { readText } });
    m.preview.mockResolvedValue({ kind: "phrase", address: ADDRESS, is_padded: false });
    m.clearPasted.mockResolvedValue(true);
    await open();
    press("Paste");
    await settle();
    expect((field() as HTMLTextAreaElement).value).toBe(phrase);
    expect(m.clearPasted).toHaveBeenCalledWith(`${phrase}\n`);

    m.clearPasted.mockClear();
    readText.mockResolvedValue(ADDRESS);
    press("Paste");
    await settle();
    expect(m.clearPasted).not.toHaveBeenCalled();
  });

  it("a view-only address still gets a password, then opens with no phrase or seal", async () => {
    m.importAddress.mockResolvedValue({ ...created, wallet_type: "watch", source: "address" });
    await open();
    fireEvent.change(field(), { target: { value: ADDRESS } });
    await settle();
    press("Add view only");
    expect(screen.getByRole("heading", { name: "Create a password" })).toBeTruthy();
    type("Password", "correct horse 9");
    press("Continue");
    type("Confirm password", "correct horse 9");
    press("Continue");
    expect(await heading("Your wallet is ready")).toBeTruthy();
    expect(m.importAddress).toHaveBeenCalledWith(ADDRESS);
    expect(m.setPassword).toHaveBeenCalledWith("correct horse 9");
    expect(screen.queryByRole("switch")).toBeNull();
    expect(m.exportMnemonic).not.toHaveBeenCalled();
  });

  it("Back on Create a password returns to Welcome", async () => {
    await open();
    fireEvent.change(field(), { target: { value: ADDRESS } });
    await settle();
    press("Add view only");
    press("Back");
    expect(screen.getByRole("heading", { name: "Welcome to 0xio" })).toBeTruthy();
    expect(m.importAddress).not.toHaveBeenCalled();
  });

  it("a key import saves on Confirm, and a refused password reads in the app's words", async () => {
    const key = `${"B".repeat(43)}=`;
    m.preview.mockResolvedValue({ kind: "key", address: ADDRESS, is_padded: false });
    m.importPrivateKey.mockRejectedValueOnce("Incorrect password");
    m.importPrivateKey.mockRejectedValueOnce("Too many failed attempts. Try again in 30 seconds.");
    m.importPrivateKey.mockResolvedValue({
      ...created,
      wallet_type: "imported",
      source: "private_key",
      needs_backup: false,
    });
    await open();
    fireEvent.change(field(), { target: { value: key } });
    await screen.findByText("Private key");
    press("Import");
    type("Password", "correct horse 9");
    press("Continue");
    type("Confirm password", "correct horse 9");
    press("Continue");
    expect(await screen.findByText("Incorrect password. Please try again.")).toBeTruthy();
    press("Continue");
    expect(await screen.findByText("Too many attempts. Try again in 30 seconds.")).toBeTruthy();
    press("Continue");
    expect(await heading("Your wallet is ready")).toBeTruthy();
    expect(m.importPrivateKey).toHaveBeenCalledWith(key, "correct horse 9");
    expect(m.importPrivateKey).toHaveBeenCalledTimes(3);
    expect(m.setPassword).not.toHaveBeenCalled();
    expect(screen.queryByRole("switch")).toBeNull();
  });

  it("goes on to the password before it saves a phrase", async () => {
    m.preview.mockResolvedValue({ kind: "phrase", address: ADDRESS, is_padded: false });
    m.importMnemonic.mockResolvedValue([{ ...created, needs_backup: false }]);
    await open();
    fireEvent.change(field(), { target: { value: `${"abandon ".repeat(11)}about` } });
    await screen.findByText("Phrase");
    press("Import");
    expect(screen.getByRole("heading", { name: "Create a password" })).toBeTruthy();
    expect(m.importMnemonic).not.toHaveBeenCalled();
    type("Password", "correct horse 9");
    press("Continue");
    type("Confirm password", "correct horse 9");
    press("Continue");
    expect(await heading("Your wallet is ready")).toBeTruthy();
    expect(m.importMnemonic).toHaveBeenCalledWith(
      `${"abandon ".repeat(11)}about`.split(" "),
      "correct horse 9",
    );
  });
});
