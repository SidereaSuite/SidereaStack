import { describe, expect, it } from "vitest";
import { questionKey, removalKey, removalOptions, unsavedAmong } from "./unsaved";

describe("which windows the question is about", () => {
  it("takes the windows asked about that have unsaved edits, or every one with null", () => {
    expect(unsavedAmong(["a", "c"], ["a", "b"])).toEqual(["a"]);
    expect(unsavedAmong(["a", "c"], ["b"])).toEqual([]);
    expect(unsavedAmong(["a", "c"], null)).toEqual(["a", "c"]);
  });
});

describe("keys in a question", () => {
  it("lets Escape and Return cancel and ignores the rest", () => {
    expect(questionKey("Escape")).toBe("cancel");
    expect(questionKey("Enter")).toBe("cancel");
    expect(questionKey(" ")).toBeNull();
  });

  it("lets Return confirm a move but never a discard", () => {
    expect(removalKey("Enter", 2)).toBe("confirm");
    expect(removalKey("Enter", null)).toBe("cancel");
    expect(removalKey("Escape", 2)).toBe("cancel");
    expect(removalKey("Escape", null)).toBe("cancel");
    expect(removalKey("x", 2)).toBeNull();
  });
});

describe("where the images of a desktop go", () => {
  it("offers every other desktop and preselects the one Rust names", () => {
    expect(removalOptions(4, 1, 0)).toEqual({ targets: [0, 2, 3], choice: 0 });
    expect(removalOptions(3, 2, null)).toEqual({ targets: [0, 1], choice: null });
    expect(removalOptions(3, 0, 0)).toEqual({ targets: [1, 2], choice: null });
  });
});
