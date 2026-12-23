import { describe, expect, it } from "vitest";
import { barWidth, bytesText, percentText } from "./format";

describe("bytesText", () => {
  it("counts in thousands like the Finder", () => {
    expect(bytesText(0)).toBe("0 B");
    expect(bytesText(999)).toBe("999 B");
    expect(bytesText(1500)).toBe("1.5 KB");
    expect(bytesText(2_400_000_000)).toBe("2.4 GB");
    expect(bytesText(120_000_000_000)).toBe("120 GB");
  });
});

describe("percentText", () => {
  it("rounds and stays between 0 and 100", () => {
    expect(percentText(0.426)).toBe("43 %");
    expect(percentText(1.7)).toBe("100 %");
    expect(percentText(-1)).toBe("0 %");
  });
});

describe("barWidth", () => {
  it("is a valid CSS length", () => {
    expect(barWidth(0.384)).toBe("38%");
    expect(barWidth(2)).toBe("100%");
  });
});
