import { afterEach, describe, expect, it } from "vitest";
import { setLanguage } from "../i18n";
import { windowTitle } from "./canvas";
import { COMMANDS } from "./commands";
import { formatSize, formatZoom, memoryText } from "./format";
import { stripItems } from "./history";
import { MASK_KINDS } from "./mask";
import { buildMenuBar, NO_CONTEXT } from "./menuModel";
import { appearanceLabel, languageChoices } from "./settings";
import { TEXTS } from "./texts";
import { stepTitle, WORKFLOW_STEPS } from "./workflow";
import { t } from "../i18n";

// What the window writes itself follows the language (SIDEREA-252): the same function answers in English and in German, and a number that a
// person reads gets the decimal separator of the language.
afterEach(() => setLanguage("en"));

const titles = (language: "en" | "de"): string[] => {
  setLanguage(language);
  return buildMenuBar(NO_CONTEXT, "windows").map((menu) => menu.title);
};

describe("the menu", () => {
  it("is written in the language of the window", () => {
    expect(titles("en")).toEqual(["File", "Edit", "View", "Image", "Frame", "Stack", "Window", "Help"]);
    expect(titles("de")).toEqual(["Datei", "Bearbeiten", "Ansicht", "Bild", "Frame", "Stack", "Fenster", "Hilfe"]);
  });

  it("names the commands in German too", () => {
    setLanguage("de");
    const file = buildMenuBar(NO_CONTEXT, "windows")[0];
    const names = (file?.items ?? []).flatMap((node) => (node.kind === "command" ? [node.title] : []));
    expect(names).toContain("Bild öffnen…");
    expect(names).toContain("Projekt sichern");
  });

  it("keeps the key bindings and ids of the commands the same in both languages", () => {
    const before = JSON.stringify(COMMANDS.map(({ id, shortcut, other }) => ({ id, shortcut, other })));
    setLanguage("de");
    expect(JSON.stringify(COMMANDS.map(({ id, shortcut, other }) => ({ id, shortcut, other })))).toBe(before);
  });
});

describe("the texts of the logic", () => {
  it("name the workflow steps in the language", () => {
    expect(WORKFLOW_STEPS.map((step) => stepTitle(step.id))).toEqual(["Frames", "Analyze", "Stack", "Linear", "Stretch", "Finish", "Export"]);
    setLanguage("de");
    expect(WORKFLOW_STEPS.map((step) => stepTitle(step.id))).toEqual(["Frames", "Analysieren", "Stacken", "Linear", "Stretch", "Finish", "Exportieren"]);
  });

  it("name the mask kinds and the appearances", () => {
    setLanguage("de");
    expect(MASK_KINDS.map((entry) => t(entry.label))).toEqual(["Keine", "Sterne", "Ohne Sterne", "Gemalt", "Gemalt umgekehrt"]);
    expect(appearanceLabel("redlight")).toBe("Rotlicht");
    expect(languageChoices().map((choice) => choice.label)).toEqual(["System", "English", "Deutsch"]);
  });

  it("title the original step of the history and the window", () => {
    setLanguage("de");
    expect(stripItems({ active: 0, canUndo: false, canRedo: false, history: [] } as never)[0]?.label).toBe("Original");
    expect(windowTitle("m31.fits", true, "37 %")).toBe("m31.fits · Eingepasst · 37 %");
  });

  it("show the name of a module in the language of the moment, found by its id", () => {
    const snapshot = { active: 1, history: [{ id: 1, moduleId: "builtin.crop", moduleName: "Crop", note: null }] };
    setLanguage("de");
    const items = stripItems(snapshot as never, () => "crop", (id, recorded) => (id === "builtin.crop" ? "Zuschneiden" : recorded));
    expect(items[1]?.label).toBe("Zuschneiden");
  });

  it("give the texts of the dialogs in German", () => {
    setLanguage("de");
    expect(TEXTS.start.noRecent).toBe("Noch keine zuletzt verwendeten Projekte.");
  });
});

describe("numbers a person reads", () => {
  it("use the decimal separator of the language", () => {
    expect(formatZoom(0.065)).toBe("6.5 %");
    expect(memoryText(1.5 * 1024 * 1024)).toBe("1.5 MB");
    setLanguage("de");
    expect(formatZoom(0.065)).toBe("6,5 %");
    expect(memoryText(1.5 * 1024 * 1024)).toBe("1,5 MB");
  });

  it("write the memory of the mosaic with the separator of the language", () => {
    expect(TEXTS.settings.gigabytes(2.4)).toBe("2.4 GB");
    setLanguage("de");
    expect(TEXTS.settings.gigabytes(2.4)).toBe("2,4 GB");
    expect(TEXTS.settings.gigabytes(8)).toBe("8 GB");
  });

  it("write the size of an image in the language", () => {
    expect(formatSize(6000, 4000, 1)).toBe("6000 × 4000, mono");
    setLanguage("de");
    expect(formatSize(6000, 4000, 1)).toBe("6000 × 4000, Mono");
    expect(formatSize(10, 5, 3)).toBe("10 × 5, 3 Kanäle");
  });
});
