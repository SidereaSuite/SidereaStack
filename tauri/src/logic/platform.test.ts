import { describe, expect, it } from "vitest";
import { detectPlatform, isMac } from "./platform";

describe("detectPlatform", () => {
  it("knows the web views of the three systems", () => {
    expect(detectPlatform("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)")).toBe("mac");
    expect(detectPlatform("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Edg/130.0")).toBe("windows");
    expect(detectPlatform("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko)")).toBe("linux");
  });
  it("treats an unknown system like Linux", () => {
    expect(detectPlatform("")).toBe("linux");
  });
  it("only the Mac has the system menu bar", () => {
    expect(isMac("mac")).toBe(true);
    expect(isMac("windows")).toBe(false);
    expect(isMac("linux")).toBe(false);
  });
});
