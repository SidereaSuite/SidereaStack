import { describe, expect, it } from "vitest";
import { NO_SELECTION, click, contextClick, move, ordered, prune, selectAll } from "./selection";

const all = ["a", "b", "c", "d", "e"];
const plain = { toggle: false, shift: false };

describe("click", () => {
  it("selects one row and makes it the anchor", () => {
    const next = click(NO_SELECTION, 2, all, plain);
    expect([...next.urls]).toEqual(["c"]);
    expect(next.anchor).toBe(2);
  });

  it("replaces the selection with a plain click", () => {
    const first = click(NO_SELECTION, 0, all, plain);
    expect([...click(first, 3, all, plain).urls]).toEqual(["d"]);
  });

  it("toggles a row with Command and keeps the others", () => {
    const first = click(NO_SELECTION, 0, all, plain);
    const second = click(first, 2, all, { toggle: true, shift: false });
    expect([...second.urls].sort()).toEqual(["a", "c"]);
    const third = click(second, 0, all, { toggle: true, shift: false });
    expect([...third.urls]).toEqual(["c"]);
  });

  it("extends from the anchor with Shift, in either direction", () => {
    const first = click(NO_SELECTION, 3, all, plain);
    expect([...click(first, 1, all, { toggle: false, shift: true }).urls].sort()).toEqual(["b", "c", "d"]);
    expect(click(first, 1, all, { toggle: false, shift: true }).anchor).toBe(3);
  });

  it("adds the range to the selection with Command and Shift", () => {
    const first = click(click(NO_SELECTION, 0, all, plain), 4, all, { toggle: true, shift: false });
    const next = click(first, 2, all, { toggle: true, shift: true });
    expect([...next.urls].sort()).toEqual(["a", "c", "d", "e"]);
  });

  it("ignores a row that is not there", () => {
    expect(click(NO_SELECTION, 9, all, plain)).toBe(NO_SELECTION);
  });
});

describe("contextClick", () => {
  it("keeps the selection when the row is in it", () => {
    const selection = selectAll(all);
    expect(contextClick(selection, 2, all)).toBe(selection);
  });

  it("selects the row when it is not", () => {
    const selection = click(NO_SELECTION, 0, all, plain);
    expect([...contextClick(selection, 3, all).urls]).toEqual(["d"]);
  });
});

describe("move", () => {
  it("steps down from nothing to the first row", () => {
    expect([...move(NO_SELECTION, 1, all, false).urls]).toEqual(["a"]);
  });

  it("steps up from nothing to the last row", () => {
    expect([...move(NO_SELECTION, -1, all, false).urls]).toEqual(["e"]);
  });

  it("stops at the ends", () => {
    const last = click(NO_SELECTION, 4, all, plain);
    expect([...move(last, 1, all, false).urls]).toEqual(["e"]);
    expect([...move(click(NO_SELECTION, 0, all, plain), -1, all, false).urls]).toEqual(["a"]);
  });

  it("extends with Shift", () => {
    const first = click(NO_SELECTION, 1, all, plain);
    const next = move(move(first, 1, all, true), 1, all, true);
    expect([...next.urls].sort()).toEqual(["b", "c", "d"]);
  });

  it("does nothing without rows", () => {
    expect(move(NO_SELECTION, 1, [], false)).toBe(NO_SELECTION);
  });
});

describe("prune and ordered", () => {
  it("drops the frames the table no longer shows", () => {
    const selection = selectAll(all);
    expect([...prune(selection, ["b", "x"]).urls]).toEqual(["b"]);
  });

  it("returns the same selection when nothing was dropped", () => {
    const selection = selectAll(all);
    expect(prune(selection, all)).toBe(selection);
  });

  it("lists the selected frames in table order", () => {
    const selection = click(click(NO_SELECTION, 3, all, plain), 1, all, { toggle: true, shift: false });
    expect(ordered(selection, all)).toEqual(["b", "d"]);
  });
});
