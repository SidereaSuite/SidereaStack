import { describe, expect, it } from "vitest";
import { parseEdge, sizeChoice, sizeText } from "./size";

describe("the size choices", () => {
  it("names the listed edges and calls the rest custom", () => {
    expect(sizeChoice(null)).toBe("original");
    expect(sizeChoice(2048)).toBe(2048);
    expect(sizeChoice(3000)).toBe("custom");
  });
  it("brings a typed edge into the range and refuses text", () => {
    expect(parseEdge("3000")).toBe(3000);
    expect(parseEdge("3")).toBe(16);
    expect(parseEdge("999999")).toBe(100000);
    expect(parseEdge("abc")).toBeNull();
  });
  it("says about for an estimate and not for an exact size", () => {
    const about = (size: string): string => `about ${size}`;
    expect(sizeText(1_250_000, true, about)).toBe("1.3 MB");
    expect(sizeText(1_250_000, false, about)).toBe("about 1.3 MB");
    expect(sizeText(512, true, about)).toBe("512 B");
  });
});
