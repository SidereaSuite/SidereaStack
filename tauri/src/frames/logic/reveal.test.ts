import { describe, expect, it } from "vitest";
import { revealKey } from "./reveal";

describe("revealKey", () => {
  it("names the file manager of each platform", () => {
    expect(revealKey("mac")).toBe("Show in Finder");
    expect(revealKey("windows")).toBe("Show in Explorer");
    expect(revealKey("linux")).toBe("Show in Files");
  });
});
