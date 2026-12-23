import { describe, expect, it } from "vitest";
import { cpuReading, fileNameOf, formatSize, formatZoom, isHighLoad, isOpenable, memoryText } from "./format";

describe("formatZoom", () => {
  it("rounds from 10 % up and keeps a decimal below", () => {
    expect(formatZoom(1)).toBe("100 %");
    expect(formatZoom(0.374)).toBe("37 %");
    expect(formatZoom(0.065)).toBe("6.5 %");
  });
});

describe("formatSize", () => {
  it("names mono and the channel count", () => {
    expect(formatSize(6000, 4000, 1)).toBe("6000 \u00d7 4000, mono");
    expect(formatSize(10, 5, 3)).toBe("10 \u00d7 5, 3 channels");
  });
});

describe("fileNameOf", () => {
  it("takes the last part of a path with either separator", () => {
    expect(fileNameOf("/a/b/m58.fits")).toBe("m58.fits");
    expect(fileNameOf("C:\\a\\m58.fits")).toBe("m58.fits");
    expect(fileNameOf("m58.fits")).toBe("m58.fits");
  });
});

describe("isOpenable", () => {
  it("compares the extension without regard to case", () => {
    expect(isOpenable("/a/M58.FITS", ["fits", "fit"])).toBe(true);
    expect(isOpenable("/a/m58.png", ["fits", "fit"])).toBe(false);
    expect(isOpenable("/a/noextension", ["fits"])).toBe(false);
  });
});

describe("cpuReading", () => {
  it("is the share of the whole machine in whole percent, padded to three digits", () => {
    expect(cpuReading(600, 12)).toBe("\u200750 %");
    expect(cpuReading(7, 1)).toBe("\u2007\u20077 %");
    expect(cpuReading(1200, 12)).toBe("100 %");
  });
  it("is capped at 100 % and has no value without a reading", () => {
    expect(cpuReading(2000, 12)).toBe("100 %");
    expect(cpuReading(null, 12)).toBeNull();
    expect(cpuReading(-1, 12)).toBeNull();
    expect(cpuReading(10, 0)).toBeNull();
    expect(cpuReading(Number.NaN, 4)).toBeNull();
  });
  it("counts the load as high from 90 % of all cores", () => {
    expect(isHighLoad(1080, 12)).toBe(true);
    expect(isHighLoad(1000, 12)).toBe(false);
    expect(isHighLoad(null, 12)).toBe(false);
  });
});

describe("memoryText", () => {
  it("uses the short unit names with a decimal between 1 and 100", () => {
    expect(memoryText(512)).toBe("512 B");
    expect(memoryText(1536)).toBe("1.5 KB");
    expect(memoryText(300 * 1024 * 1024)).toBe("300 MB");
    expect(memoryText(2.5 * 1024 ** 3)).toBe("2.5 GB");
  });
  it("rolls over to the next unit instead of showing 1024", () => {
    expect(memoryText(1024 * 1024 - 10)).toBe("1.0 MB");
  });
});
