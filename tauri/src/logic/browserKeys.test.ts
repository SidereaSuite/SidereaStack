import { describe, expect, it } from "vitest";
import { isBrowserKey } from "./browserKeys";
import type { KeyLike } from "./shortcuts";

const press = (key: string, modifiers: Partial<KeyLike> = {}, code = ""): KeyLike => ({ key, code, metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, ...modifiers });

describe("isBrowserKey", () => {
  it("catches reload, find and print with the primary key of each system", () => {
    expect(isBrowserKey(press("r", { metaKey: true }), "mac")).toBe(true);
    expect(isBrowserKey(press("r", { ctrlKey: true }), "windows")).toBe(true);
    expect(isBrowserKey(press("R", { ctrlKey: true, shiftKey: true }), "linux")).toBe(true);
    expect(isBrowserKey(press("f", { ctrlKey: true }), "windows")).toBe(true);
    expect(isBrowserKey(press("p", { metaKey: true }), "mac")).toBe(true);
  });
  it("catches the function keys of the browser", () => {
    for (const key of ["F5", "F12", "F3", "F7"]) expect(isBrowserKey(press(key), "windows")).toBe(true);
    expect(isBrowserKey(press("F2"), "windows")).toBe(false);
  });
  it("catches the developer tools and view source", () => {
    expect(isBrowserKey(press("I", { ctrlKey: true, shiftKey: true }), "windows")).toBe(true);
    expect(isBrowserKey(press("\u02c6", { metaKey: true, altKey: true }, "KeyI"), "mac")).toBe(true);
    expect(isBrowserKey(press("u", { ctrlKey: true }), "linux")).toBe(true);
  });
  it("catches page zoom and the way back", () => {
    expect(isBrowserKey(press("+", { metaKey: true, shiftKey: true }), "mac")).toBe(true);
    expect(isBrowserKey(press("-", { ctrlKey: true }), "windows")).toBe(true);
    expect(isBrowserKey(press("0", { ctrlKey: true }), "linux")).toBe(true);
    expect(isBrowserKey(press("ArrowLeft", { altKey: true }, "ArrowLeft"), "windows")).toBe(true);
    expect(isBrowserKey(press("[", { metaKey: true }), "mac")).toBe(true);
  });
  it("does not take a key for another system's primary key", () => {
    expect(isBrowserKey(press("r", { ctrlKey: true }), "mac")).toBe(false);
    expect(isBrowserKey(press("r", { metaKey: true }), "windows")).toBe(false);
  });
  it("leaves plain typing and the arrow keys alone", () => {
    expect(isBrowserKey(press("r"), "windows")).toBe(false);
    expect(isBrowserKey(press("ArrowLeft"), "windows")).toBe(false);
    expect(isBrowserKey(press("Tab"), "mac")).toBe(false);
    expect(isBrowserKey(press("z", { metaKey: true }), "mac")).toBe(false);
  });
});
