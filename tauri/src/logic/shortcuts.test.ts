import { describe, expect, it } from "vitest";
import { ACCELERATOR_KEYS, accelerator, codeOf, display, matches, type KeyLike, type Shortcut } from "./shortcuts";

const press = (key: string, modifiers: Partial<KeyLike> = {}, code = ""): KeyLike => ({
  key, code, metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, ...modifiers,
});

describe("matches", () => {
  const open: Shortcut = { key: "o", primary: true };

  it("takes Command as the primary key on the Mac and Ctrl on Windows and Linux", () => {
    expect(matches(press("o", { metaKey: true }), open, "mac")).toBe(true);
    expect(matches(press("o", { ctrlKey: true }), open, "mac")).toBe(false);
    expect(matches(press("o", { ctrlKey: true }), open, "windows")).toBe(true);
    expect(matches(press("o", { ctrlKey: true }), open, "linux")).toBe(true);
    expect(matches(press("o", { metaKey: true }), open, "windows")).toBe(false);
  });

  it("wants exactly the modifiers of the shortcut, no more and no fewer", () => {
    expect(matches(press("o"), open, "mac")).toBe(false);
    expect(matches(press("O", { metaKey: true, shiftKey: true }), open, "mac")).toBe(false);
    expect(matches(press("o", { metaKey: true, altKey: true }), open, "mac")).toBe(false);
    expect(matches(press("O", { metaKey: true, shiftKey: true }), { key: "o", primary: true, shift: true }, "mac")).toBe(true);
  });

  it("ignores case, since Shift changes the letter", () => {
    expect(matches(press("Z", { metaKey: true, shiftKey: true }), { key: "z", primary: true, shift: true }, "mac")).toBe(true);
  });

  it("matches a shortcut with Option by the physical key, because Option changes the typed character", () => {
    const desktop: Shortcut = { key: "1", alt: true, control: true };
    expect(matches(press("¡", { ctrlKey: true, altKey: true }, "Digit1"), desktop, "mac")).toBe(true);
    expect(matches(press("¡", { ctrlKey: true, altKey: true }, "Digit2"), desktop, "mac")).toBe(false);
    const mask: Shortcut = { key: "b", primary: true, alt: true };
    expect(matches(press("∫", { metaKey: true, altKey: true }, "KeyB"), mask, "mac")).toBe(true);
  });

  it("separates the Control key of the Mac from Command", () => {
    const move: Shortcut = { key: "ArrowLeft", primary: true, control: true };
    expect(matches(press("ArrowLeft", { metaKey: true, ctrlKey: true }), move, "mac")).toBe(true);
    expect(matches(press("ArrowLeft", { metaKey: true }), move, "mac")).toBe(false);
    expect(matches(press("ArrowLeft", { ctrlKey: true }), move, "mac")).toBe(false);
  });

  it("lets Shift through for keys that need it to be typed, like + and ?", () => {
    const zoomIn: Shortcut = { key: "+", primary: true };
    expect(matches(press("+", { metaKey: true, shiftKey: true }), zoomIn, "mac")).toBe(true);
    expect(matches(press("+", { metaKey: true }), zoomIn, "mac")).toBe(true);
    expect(matches(press("?", { metaKey: true, shiftKey: true }), { key: "?", primary: true }, "mac")).toBe(true);
  });

  it("does not match another key", () => {
    expect(matches(press("p", { metaKey: true }), open, "mac")).toBe(false);
  });
});

describe("codeOf", () => {
  it("names the physical key of letters, digits and symbols", () => {
    expect(codeOf("b")).toBe("KeyB");
    expect(codeOf("7")).toBe("Digit7");
    expect(codeOf("ArrowUp")).toBe("ArrowUp");
    expect(codeOf("`")).toBe("Backquote");
    expect(codeOf("+")).toBe("Equal");
  });
});

describe("display", () => {
  it("draws the glyphs of the Mac in its order: Control, Option, Shift, Command", () => {
    expect(display({ key: "o", primary: true }, "mac")).toBe("⌘O");
    expect(display({ key: "s", primary: true, shift: true, alt: true }, "mac")).toBe("⌥⇧⌘S");
    expect(display({ key: "1", control: true, alt: true }, "mac")).toBe("⌃⌥1");
    expect(display({ key: "ArrowLeft", primary: true, control: true }, "mac")).toBe("⌃⌘←");
  });
  it("writes the keys out on Windows and Linux", () => {
    expect(display({ key: "o", primary: true }, "windows")).toBe("Ctrl+O");
    expect(display({ key: "s", primary: true, shift: true, alt: true }, "linux")).toBe("Ctrl+Alt+Shift+S");
    expect(display({ key: "ArrowRight", alt: true, shift: true }, "windows")).toBe("Alt+Shift+Right");
  });
});

describe("accelerator", () => {
  it("builds the string of the native menu", () => {
    expect(accelerator({ key: "o", primary: true })).toBe("CmdOrCtrl+O");
    expect(accelerator({ key: "z", primary: true, shift: true })).toBe("CmdOrCtrl+Shift+Z");
    expect(accelerator({ key: "1", control: true, alt: true })).toBe("Control+Alt+1");
    expect(accelerator({ key: "ArrowLeft", primary: true, control: true })).toBe("CmdOrCtrl+Control+Left");
  });
  it("names + as the key it shares with =, and ? as Shift and /", () => {
    expect(accelerator({ key: "+", primary: true })).toBe("CmdOrCtrl+Equal");
    expect(accelerator({ key: "?", primary: true })).toBe("CmdOrCtrl+Shift+Slash");
    expect(accelerator({ key: "`", primary: true })).toBe("CmdOrCtrl+Backquote");
  });
  it("only uses key tokens the native menu knows", () => {
    for (const token of ["Backquote", "Slash", "Equal", "Left", "Enter"]) expect(ACCELERATOR_KEYS).toContain(token);
  });
});
