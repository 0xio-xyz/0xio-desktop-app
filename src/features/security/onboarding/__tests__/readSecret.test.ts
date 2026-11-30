import { describe, expect, it } from "vitest";
import {
  checksFor,
  closeMatch,
  detectSecret,
  replaceWord,
  type SecretChecks,
} from "src/features/security/onboarding/readSecret";

const WORDS = ["abandon", "ability", "able", "about", "above", "absent", "zoo"];
const checks = checksFor(WORDS);
const PHRASE = `${"abandon ".repeat(11)}about`;
const KEY = `${"A".repeat(43)}=`;
const ADDRESS = `oct${"1".repeat(44)}`;

describe("detectSecret", () => {
  it("tells a phrase, a key and an address apart", () => {
    expect(detectSecret(PHRASE, checks)).toEqual({ kind: "phrase", words: PHRASE.split(" ") });
    expect(detectSecret(KEY, checks)).toEqual({ kind: "key", key: KEY });
    expect(detectSecret(ADDRESS, checks)).toEqual({ kind: "address", address: ADDRESS });
  });

  it("reads a phrase in any case and spacing", () => {
    const d = detectSecret(`  ${PHRASE.toUpperCase().replace(/ /g, "   ")}  `, checks);
    expect(d.kind).toBe("phrase");
  });

  it("names EVM keys and 0x addresses instead of calling them wrong", () => {
    expect(detectSecret(`0x${"a".repeat(64)}`, checks).kind).toBe("evmKey");
    expect(detectSecret(`0x${"a".repeat(40)}`, checks).kind).toBe("evmAddress");
  });

  it("counts words while a phrase is typed and lets the last word finish", () => {
    expect(detectSecret("abandon abandon ab", checks)).toEqual({
      kind: "typing",
      count: 3,
      target: 12,
    });
    expect(detectSecret("abandon ", checks)).toEqual({ kind: "typing", count: 1, target: 12 });
  });

  it("flags a mistyped word and offers the one close match", () => {
    const typo = `${"abandon ".repeat(5)}abandn ${"abandon ".repeat(5)}about`;
    const d = detectSecret(typo, checks);
    expect(d).toEqual({ kind: "badWord", word: "abandn", index: 5, suggestion: "abandon" });
    const fixed = replaceWord(typo, 5, "abandon");
    expect(detectSecret(fixed, checks).kind).toBe("phrase");
  });

  it("offers no fix when two words are equally close", () => {
    expect(closeMatch("abl", ["able", "abs"])).toBeNull();
    expect(closeMatch("xyz", WORDS)).toBeNull();
  });

  it("refuses more than 24 words", () => {
    expect(detectSecret("abandon ".repeat(25), checks).kind).toBe("tooMany");
  });

  it("keeps the spacing when it swaps a word", () => {
    expect(replaceWord("one  two\nthree", 1, "TWO")).toBe("one  TWO\nthree");
  });
});

const EXT_WORDS = [
  "orbit",
  "velvet",
  "canyon",
  "ribbon",
  "maple",
  "silent",
  "ember",
  "hollow",
  "quartz",
  "tunnel",
  "meadow",
  "signal",
];
const EXT_LIST = [...EXT_WORDS, "orbital", "october", "cable", "table"];
const EXT_ADDRESS = "octHaoq3Kc9Vt2mXyE5pR8wLzN4bUjF6sTgD1hA7kQedHtg";
const extChecks: SecretChecks = {
  isWord: (w) => EXT_LIST.includes(w),
  isAddress: (s) => /^oct[A-Za-z0-9]{44}$/.test(s),
  wordlist: EXT_LIST,
};

describe("the extension's import field vectors", () => {
  it("is empty until something is typed", () => {
    expect(detectSecret("   ", extChecks)).toEqual({ kind: "empty" });
  });

  it("reads a full phrase, whatever the spacing and case", () => {
    expect(detectSecret(`  ${EXT_WORDS.join("   ").toUpperCase()}\n`, extChecks)).toEqual({
      kind: "phrase",
      words: EXT_WORDS,
    });
    const long = [...EXT_WORDS, ...EXT_WORDS].join(" ");
    expect(detectSecret(long, extChecks)).toMatchObject({ kind: "phrase" });
  });

  it("counts a partial phrase toward 12, then toward 24", () => {
    expect(detectSecret("orbit velvet ", extChecks)).toEqual({
      kind: "typing",
      count: 2,
      target: 12,
    });
    expect(detectSecret([...EXT_WORDS, "orbit"].join(" "), extChecks)).toEqual({
      kind: "typing",
      count: 13,
      target: 24,
    });
  });

  it("does not call a last word wrong while it is still being typed", () => {
    expect(detectSecret("orbit velv", extChecks)).toEqual({ kind: "typing", count: 2, target: 12 });
    expect(detectSecret("orbit velv ", extChecks)).toMatchObject({ kind: "badWord", word: "velv" });
  });

  it("names a word off the list and offers its one close match", () => {
    const typo = ["orbit", "velvt", ...EXT_WORDS.slice(2)].join(" ");
    expect(detectSecret(typo, extChecks)).toEqual({
      kind: "badWord",
      word: "velvt",
      index: 1,
      suggestion: "velvet",
    });
  });

  it("offers no fix when no word or more than one word is a single edit away", () => {
    expect(closeMatch("zzzzz", EXT_LIST)).toBeNull();
    expect(closeMatch("xable", EXT_LIST)).toBeNull();
    expect(closeMatch("orbt", EXT_LIST)).toBe("orbit");
    expect(closeMatch("ribbbon", EXT_LIST)).toBe("ribbon");
    expect(closeMatch("maplo", EXT_LIST)).toBe("maple");
  });

  it("swaps one word in place and keeps the rest of the text", () => {
    expect(replaceWord("orbit  velvt\ncanyon", 1, "velvet")).toBe("orbit  velvet\ncanyon");
  });

  it("reads one base64 token of 44 characters as a private key", () => {
    const key = "kQ3vT8nR2yW5pL9xH4mC7bJ1dF6gS0aZ3eU8iO2qN5r=";
    expect(detectSecret(key, extChecks)).toEqual({ kind: "key", key });
    expect(detectSecret("kQ3vT8nR2y", extChecks)).toEqual({ kind: "partial" });
  });

  it("reads an Octra address as a wallet to watch", () => {
    expect(detectSecret(` ${EXT_ADDRESS} `, extChecks)).toEqual({
      kind: "address",
      address: EXT_ADDRESS,
    });
    expect(detectSecret(EXT_ADDRESS.slice(0, 20), extChecks)).toEqual({ kind: "partial" });
  });

  it("recognises an EVM private key and a 0x address without importing them", () => {
    const hex = "4c0883a69102937d6231471b5dbb6204fe5129617082792ae468d01a3f362318";
    expect(detectSecret(hex, extChecks)).toEqual({ kind: "evmKey" });
    expect(detectSecret(`0x${hex.toUpperCase()}`, extChecks)).toEqual({ kind: "evmKey" });
    expect(detectSecret("0x9858EfFD232B4033E47d90003D41EC34EcaEda94", extChecks)).toEqual({
      kind: "evmAddress",
    });
    expect(detectSecret(`0x${hex.slice(0, 40)}`, extChecks)).toEqual({ kind: "evmAddress" });
    expect(detectSecret(hex.slice(0, 50), extChecks)).toEqual({ kind: "partial" });
  });

  it("treats one recovery word as the start of a phrase", () => {
    expect(detectSecret("orbit", extChecks)).toEqual({ kind: "typing", count: 1, target: 12 });
  });
});
