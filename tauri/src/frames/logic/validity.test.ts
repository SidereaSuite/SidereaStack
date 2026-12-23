import { describe, expect, it } from "vitest";
import { formOf, isNight, isReversed, isSavable, todayIn, validityOf } from "./validity";

describe("isNight", () => {
  it("accepts real days only", () => {
    expect(isNight("2026-04-20")).toBe(true);
    expect(isNight("2026-02-30")).toBe(false);
    expect(isNight("2026-4-2")).toBe(false);
    expect(isNight("")).toBe(false);
  });
});

describe("the validity form", () => {
  it("starts with the stored nights and unlimited where there is none", () => {
    const form = formOf({ from: "2026-04-01", until: null }, "2026-05-02");
    expect(form).toEqual({ from: "2026-04-01", until: "2026-05-02", fromUnlimited: false, untilUnlimited: true });
  });

  it("hands over null for an unlimited side", () => {
    expect(validityOf({ from: "2026-04-01", until: "2026-05-02", fromUnlimited: false, untilUnlimited: true })).toEqual({ from: "2026-04-01", until: null });
  });

  it("is reversed when the start lies after the end, and cannot be saved", () => {
    const form = { from: "2026-06-01", until: "2026-05-02", fromUnlimited: false, untilUnlimited: false };
    expect(isReversed(form)).toBe(true);
    expect(isSavable(form)).toBe(false);
  });

  it("a single night is a valid period", () => {
    const form = { from: "2026-05-02", until: "2026-05-02", fromUnlimited: false, untilUnlimited: false };
    expect(isReversed(form)).toBe(false);
    expect(isSavable(form)).toBe(true);
  });

  it("an unlimited side is never reversed", () => {
    expect(isReversed({ from: "2026-06-01", until: "2026-05-02", fromUnlimited: false, untilUnlimited: true })).toBe(false);
  });

  it("cannot be saved with an invalid night", () => {
    expect(isSavable({ from: "2026-13-01", until: "2026-05-02", fromUnlimited: false, untilUnlimited: false })).toBe(false);
  });
});

describe("todayIn", () => {
  it("names the day of the zone, not of the machine", () => {
    const instant = new Date("2026-04-20T23:30:00Z");
    expect(todayIn("UTC", instant)).toBe("2026-04-20");
    expect(todayIn("Asia/Tokyo", instant)).toBe("2026-04-21");
  });

  it("falls back for an unknown zone", () => {
    expect(todayIn("Nowhere/Land", new Date("2026-04-20T10:00:00Z"))).toBe("2026-04-20");
  });
});
