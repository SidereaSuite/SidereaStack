import { describe, expect, it } from "vitest";
import { abbreviatePath, baseName, computeThreadChoices, DEFAULT_SETTINGS, isFileNameAllowed, recentDate, recentMenuTitle } from "./settings";

describe("paths of the start dialog", () => {
  it("writes the home folder as ~ and leaves other places alone", () => {
    expect(abbreviatePath("/Users/anna/Astro/M31", "/Users/anna")).toBe("~/Astro/M31");
    expect(abbreviatePath("/Users/anna", "/Users/anna/")).toBe("~");
    expect(abbreviatePath("/Users/annabelle/Astro", "/Users/anna")).toBe("/Users/annabelle/Astro");
    expect(abbreviatePath("/Volumes/Sky/M31", "/Users/anna")).toBe("/Volumes/Sky/M31");
    expect(abbreviatePath("C:\\Users\\anna\\M31", "C:\\Users\\anna")).toBe("~\\M31");
    expect(abbreviatePath("/x/y", null)).toBe("/x/y");
  });

  it("takes the last part of a path as its name", () => {
    expect(baseName("/a/b/M31/")).toBe("M31");
    expect(baseName("C:\\a\\M42")).toBe("M42");
  });

  it("names a recent project by its name and place, the name once when it is the folder's", () => {
    expect(recentMenuTitle({ name: "M31", path: "/Users/anna/M31" }, "/Users/anna")).toBe("~/M31");
    expect(recentMenuTitle({ name: "Andromeda", path: "/Users/anna/M31" }, "/Users/anna")).toBe("Andromeda — ~/M31");
  });

  it("writes a date in the given language and nothing for an entry without one", () => {
    expect(recentDate(null)).toBe("");
    expect(recentDate(1_767_225_600, "en-US")).toBe("Jan 1, 2026");
    expect(recentDate(1_767_225_600, "de-DE")).toBe("01.01.2026");
  });
});

describe("file names of a snapshot", () => {
  it("refuses what a file cannot be called", () => {
    for (const bad of ["", "  ", "a/b", "a\\b", "a:b", "..", "what?", "tab\tname"]) expect(isFileNameAllowed(bad), bad).toBe(false);
    for (const good of ["M31_v01", "NGC 7000 – stretched", "Ünïcode"]) expect(isFileNameAllowed(good), good).toBe(true);
  });
});

describe("defaults", () => {
  it("are those of the Swift app", () => {
    expect(DEFAULT_SETTINGS.livePreviewMaxDimension).toBe(2048);
    expect(DEFAULT_SETTINGS.mosaicMemoryGB).toBe(2.4);
    expect(DEFAULT_SETTINGS.linkChannelsOnOpen).toBe(true);
    expect(DEFAULT_SETTINGS.autoStretchOnOpen).toBe(false);
  });
});

describe("compute threads", () => {
  it("are all cores by default and offered as 1 up to the cores", () => {
    expect(DEFAULT_SETTINGS.computeThreads).toBeNull();
    expect(computeThreadChoices(4)).toEqual([1, 2, 3, 4]);
    expect(computeThreadChoices(1)).toEqual([1]);
    expect(computeThreadChoices(0)).toEqual([1]);
  });
});
