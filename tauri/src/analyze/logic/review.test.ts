import { describe, expect, it } from "vitest";
import { isReview, reviewRequest, toggleSort } from "./review";

describe("the review of selected frames", () => {
  it("narrows the table to the frames and keeps the sort", () => {
    const request = reviewRequest({ only: null, sort: { key: "fwhm", ascending: false } }, ["a", "b"]);
    expect(request).toEqual({ only: ["a", "b"], sort: { key: "fwhm", ascending: false } });
    expect(isReview(request)).toBe(true);
  });
  it("shows everything again for an empty list", () => {
    expect(isReview(reviewRequest({ only: ["a"], sort: null }, []))).toBe(false);
  });
  it("sorts ascending first and turns the same column around", () => {
    expect(toggleSort(null, "stars")).toEqual({ key: "stars", ascending: true });
    expect(toggleSort({ key: "stars", ascending: true }, "stars")).toEqual({ key: "stars", ascending: false });
    expect(toggleSort({ key: "stars", ascending: false }, "fwhm")).toEqual({ key: "fwhm", ascending: true });
  });
});
