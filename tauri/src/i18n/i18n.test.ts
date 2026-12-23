import { afterEach, describe, expect, it, vi } from "vitest";
import { decimalIn, decimalText, fill, language, pickLanguage, rememberLanguageSetting, resolveLanguage, setLanguage, startLanguage, t, textIn, translate, type MessageKey } from "./index";

afterEach(() => {
  setLanguage("en");
  vi.unstubAllGlobals();
});

describe("t", () => {
  it("looks a key up in the language of the window", () => {
    expect(t("Stop")).toBe("Stop");
    setLanguage("de");
    expect(t("Stop")).toBe("Stoppen");
  });

  it("keeps a symbolic key and takes its text from the catalog", () => {
    expect(t("files.menu.session")).toBe("Session");
  });

  it("fills the numbered placeholders, in the order of the translation", () => {
    expect(t("Reference: %@ · %lld stars · FWHM (alignment stars) %@ px", "a.fits", 12, "2.5")).toBe("Reference: a.fits · 12 stars · FWHM (alignment stars) 2.5 px");
    setLanguage("de");
    expect(t("Reference: %@ · %lld stars · FWHM (alignment stars) %@ px", "a.fits", 12, "2,5")).toBe("Referenz: a.fits · 12 Sterne · FWHM (Alignment-Sterne) 2,5 px");
  });

  it("chooses the singular or the plural by the counted argument", () => {
    expect(t("%lld frames", 1)).toBe("1 frame");
    expect(t("%lld frames", 3)).toBe("3 frames");
    expect(t("Stack · %@ · %lld frames", "Light", 1)).toBe("Stack · Light · 1 frame");
    setLanguage("de");
    expect(t("%lld frames", 1)).toBe("1 Frame");
    expect(t("%lld frames", 0)).toBe("0 Frames");
  });

  it("shows an escaped brace as a brace", () => {
    expect(t("One line per row. Placeholders in braces, such as {Objekt}, are filled from the project.")).toContain("{Objekt}");
  });

  it("shows the key when no language has it, and English when German has none", () => {
    expect(t("not in the catalog" as MessageKey)).toBe("not in the catalog");
    expect(textIn("de", "not in the catalog")).toBe("not in the catalog");
  });

  it("follows the language when it changes", () => {
    setLanguage("de");
    expect(language.value).toBe("de");
  });
});

describe("fill", () => {
  it("leaves a placeholder without an argument and unescapes braces", () => {
    expect(fill("{1} and {3}", ["a", "b"])).toBe("a and {3}");
    expect(fill("{{x}} {1}", [7])).toBe("{x} 7");
    expect(fill("{0}", ["a"])).toBe("{0}");
  });
});

describe("the language of the system", () => {
  it("is the first preferred language the app has", () => {
    expect(pickLanguage(["de-DE", "en"])).toBe("de");
    expect(pickLanguage(["fr-FR", "de"])).toBe("de");
    expect(pickLanguage(["en_US", "de"])).toBe("en");
    expect(pickLanguage(["fr", "es"])).toBe("en");
    expect(pickLanguage([])).toBe("en");
  });

  it("is what the setting 'system' means", () => {
    expect(resolveLanguage("de")).toBe("de");
    expect(resolveLanguage("en")).toBe("en");
    expect(resolveLanguage("system")).toBe(pickLanguage(typeof navigator === "undefined" ? [] : navigator.languages));
  });
});

describe("decimalText", () => {
  it("writes the decimal separator of the language", () => {
    expect(decimalText(1.5, 1)).toBe("1.5");
    setLanguage("de");
    expect(decimalText(1.5, 1)).toBe("1,5");
    expect(decimalText(12, 0)).toBe("12");
    expect(decimalIn("en", 0.125, 3)).toBe("0.125");
  });
});

describe("translate", () => {
  it("translates a key the backend sends and leaves any other text alone", () => {
    setLanguage("de");
    expect(translate("Exposure")).toBe("Belichtung");
    expect(translate("2026-04-21T22:15:00")).toBe("2026-04-21T22:15:00");
  });
});

describe("the language before the first paint", () => {
  const store = (initial: string | null) => {
    const kept = new Map<string, string>(initial === null ? [] : [["siderea-stack-next.language", initial]]);
    vi.stubGlobal("localStorage", { getItem: (key: string) => kept.get(key) ?? null, setItem: (key: string, value: string) => void kept.set(key, value) });
    return kept;
  };

  it("is the one the last run kept, whatever the system speaks", () => {
    vi.stubGlobal("navigator", { languages: ["en-US"], language: "en-US" });
    store("de");
    startLanguage();
    expect(language.value).toBe("de");
    vi.stubGlobal("navigator", { languages: ["de-DE"], language: "de-DE" });
    store("en");
    startLanguage();
    expect(language.value).toBe("en");
  });

  it("is the system language when nothing is kept or the setting is 'system'", () => {
    vi.stubGlobal("navigator", { languages: ["de-AT"], language: "de-AT" });
    store(null);
    startLanguage();
    expect(language.value).toBe("de");
    store("system");
    setLanguage("en");
    startLanguage();
    expect(language.value).toBe("de");
  });

  it("keeps a setting for the next start", () => {
    const kept = store(null);
    rememberLanguageSetting("en");
    expect(kept.get("siderea-stack-next.language")).toBe("en");
  });
});
