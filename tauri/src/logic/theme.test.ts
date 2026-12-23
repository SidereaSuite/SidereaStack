import { describe, expect, it } from "vitest";
import { APPEARANCES, dataTheme, imageAreaTheme, parseAppearance } from "./theme";

describe("dataTheme", () => {
  it("follows the system for System", () => {
    expect(dataTheme("system", true)).toBe("dark");
    expect(dataTheme("system", false)).toBe("light");
  });

  it("is the chosen appearance whatever the system shows", () => {
    for (const systemDark of [true, false]) {
      expect(dataTheme("light", systemDark)).toBe("light");
      expect(dataTheme("dark", systemDark)).toBe("dark");
      expect(dataTheme("redlight", systemDark)).toBe("redlight");
    }
  });
});

describe("parseAppearance", () => {
  it("reads the four choices", () => {
    for (const appearance of APPEARANCES) expect(parseAppearance(appearance)).toBe(appearance);
  });

  it("treats every other stored value as System", () => {
    for (const stored of [null, "", "Dark", "red", "nonsense"]) expect(parseAppearance(stored), String(stored)).toBe("system");
  });
});

describe("imageAreaTheme", () => {
  it("stays dark in every appearance but Red Light", () => {
    expect(imageAreaTheme("system")).toBe("dark");
    expect(imageAreaTheme("light")).toBe("dark");
    expect(imageAreaTheme("dark")).toBe("dark");
    expect(imageAreaTheme("redlight")).toBe("redlight");
  });
});
