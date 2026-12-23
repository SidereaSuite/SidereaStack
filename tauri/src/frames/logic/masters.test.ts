import { describe, expect, it } from "vitest";
import { asksForTransfer, destructiveKey, folderName } from "./masters";
import { questionButtons, saveQuestionKey } from "./lifecycle";
import type { Library } from "../types";

const library = (count: number, folder = "/a"): Library => ({ folder, isDefault: false, defaultFolder: "/default", folderIsMissing: false, holdsLibrary: count > 0, masters: { count, sections: [] } });

describe("asksForTransfer", () => {
  it("asks when the old library has masters and the new folder holds none", () => {
    expect(asksForTransfer(library(3), false, "/b")).toBe(true);
  });

  it("does not ask for an empty library", () => {
    expect(asksForTransfer(library(0), false, "/b")).toBe(false);
  });

  it("does not ask when the new folder already holds a library", () => {
    expect(asksForTransfer(library(3), true, "/b")).toBe(false);
  });

  it("does not ask for the same folder", () => {
    expect(asksForTransfer(library(3), false, "/a")).toBe(false);
  });
});

describe("destructiveKey", () => {
  it("Escape and Return both cancel: only a click deletes", () => {
    expect(destructiveKey("Escape")).toBe("cancel");
    expect(destructiveKey("Enter")).toBe("cancel");
    expect(destructiveKey("y")).toBeNull();
  });
});

describe("folderName", () => {
  it("is the last part of a path of either kind", () => {
    expect(folderName("/Users/x/Masters")).toBe("Masters");
    expect(folderName("C:\\Users\\x\\Masters\\")).toBe("Masters");
  });
});

describe("the question before quitting", () => {
  it("Return saves when nothing else is lost, Escape cancels, no key discards", () => {
    expect(saveQuestionKey("Enter", false)).toBe("save");
    expect(saveQuestionKey("Escape", false)).toBe("cancel");
    expect(saveQuestionKey("d", false)).toBeNull();
  });

  it("Return cancels while frames are still being added", () => {
    expect(saveQuestionKey("Enter", true)).toBe("cancel");
  });

  it("the discarding button is never the first and is marked destructive", () => {
    for (const losesMore of [false, true]) {
      const buttons = questionButtons(losesMore);
      expect(buttons[0].isDestructive).toBe(false);
      expect(buttons.filter((button) => button.isDestructive).map((button) => button.answer)).toEqual(["discard"]);
    }
  });
});
