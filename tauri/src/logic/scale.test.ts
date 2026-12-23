import { describe, expect, it } from "vitest";
import { parseTextSize, scaledTokens, SCALED_TOKENS } from "./scale";

const tokens: Record<string, string> = { "--fs": "13px", "--fs-s": "12px", "--toolbar": "44px", "--side": "320px", "--h-btn": "28px", "--s-8": "8px" };
const read = (name: string): string => tokens[name] ?? "";

describe("scaledTokens", () => {
  it("leaves the sizes alone at 100 %", () => {
    expect(scaledTokens(read, 100)).toEqual({ "--fs": "13px", "--fs-s": "12px", "--toolbar": "44px", "--side": "320px", "--h-btn": "28px" });
  });
  it("multiplies fonts and text-bound lengths and rounds to half a pixel", () => {
    const scaled = scaledTokens(read, 130);
    expect(scaled["--fs"]).toBe("17px");
    expect(scaled["--fs-s"]).toBe("15.5px");
    expect(scaled["--side"]).toBe("416px");
    expect(scaled["--toolbar"]).toBe("57px");
  });
  it("does not scale spaces, radii and hairlines", () => {
    expect(Object.keys(scaledTokens(read, 150))).not.toContain("--s-8");
    expect(SCALED_TOKENS.some((name) => name.startsWith("--s-") || name === "--r" || name === "--hairline")).toBe(false);
  });
  it("skips a token that is not a length in pixels", () => {
    expect(scaledTokens((name) => (name === "--fs" ? "1.2rem" : ""), 115)).toEqual({});
  });
});

describe("parseTextSize", () => {
  it("accepts the four steps", () => {
    expect([100, 115, 130, 150].map((percent) => parseTextSize(String(percent)))).toEqual([100, 115, 130, 150]);
  });
  it("falls back to 100 % for anything else", () => {
    expect(parseTextSize(null)).toBe(100);
    expect(parseTextSize("120")).toBe(100);
    expect(parseTextSize("big")).toBe(100);
  });
});
