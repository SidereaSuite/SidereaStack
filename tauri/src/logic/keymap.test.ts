import { describe, expect, it } from "vitest";
import { DoubleRunGuard, commandForKey } from "./keymap";
import type { KeyLike } from "./shortcuts";

const press = (key: string, modifiers: Partial<KeyLike> = {}, code = ""): KeyLike => ({ key, code, metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, ...modifiers });

describe("commandForKey", () => {
  it("runs Open with Command on the Mac and with Ctrl on Windows and Linux", () => {
    expect(commandForKey(press("o", { metaKey: true }), "mac", false)).toBe("file.openImage");
    expect(commandForKey(press("o", { ctrlKey: true }), "windows", false)).toBe("file.openImage");
    expect(commandForKey(press("o", { ctrlKey: true }), "linux", false)).toBe("file.openImage");
    expect(commandForKey(press("o", { ctrlKey: true }), "mac", false)).toBeNull();
  });
  it("tells the Shift and Option variants apart", () => {
    expect(commandForKey(press("O", { metaKey: true, shiftKey: true }), "mac", false)).toBe("file.openSession");
    expect(commandForKey(press("ø", { metaKey: true, altKey: true }, "KeyO"), "mac", false)).toBe("file.openProject");
    expect(commandForKey(press("z", { metaKey: true }), "mac", false)).toBe("edit.undo");
    expect(commandForKey(press("Z", { metaKey: true, shiftKey: true }), "mac", false)).toBe("edit.redo");
  });
  it("runs the aliases", () => {
    expect(commandForKey(press("=", { metaKey: true }), "mac", false)).toBe("view.zoomIn");
    expect(commandForKey(press("+", { metaKey: true, shiftKey: true }), "mac", false)).toBe("view.zoomIn");
    expect(commandForKey(press("`", { metaKey: true }), "mac", false)).toBe("window.next");
    // Shift types ~ on the key of `, so the key is told by its position.
    expect(commandForKey(press("~", { metaKey: true, shiftKey: true }, "Backquote"), "mac", false)).toBe("window.previous");
  });
  it("uses the Windows and Linux variant where the Mac key cannot be used", () => {
    expect(commandForKey(press("ArrowLeft", { metaKey: true, ctrlKey: true }), "mac", false)).toBe("window.move.left");
    expect(commandForKey(press("ArrowLeft", { altKey: true, shiftKey: true }, "ArrowLeft"), "windows", false)).toBe("window.move.left");
    expect(commandForKey(press("2", { ctrlKey: true, shiftKey: true }), "windows", false)).toBe("desktop.show.2");
    expect(commandForKey(press("™", { ctrlKey: true, altKey: true }, "Digit2"), "mac", false)).toBe("desktop.show.2");
  });
  it("leaves Undo and Redo to a text field that has the focus", () => {
    expect(commandForKey(press("z", { metaKey: true }), "mac", true)).toBeNull();
    expect(commandForKey(press("Z", { ctrlKey: true, shiftKey: true }), "windows", true)).toBeNull();
    expect(commandForKey(press("o", { metaKey: true }), "mac", true)).toBe("file.openImage");
  });
  it("runs the frame commands from their keys, but leaves Remove and Open as Image to a text field", () => {
    expect(commandForKey(press("Backspace", { metaKey: true }), "mac", false)).toBe("frame.remove");
    expect(commandForKey(press("Delete", { ctrlKey: true }), "windows", false)).toBe("frame.remove");
    expect(commandForKey(press("ArrowDown", { metaKey: true }), "mac", false)).toBe("frame.openAsImage");
    expect(commandForKey(press("1", { metaKey: true, ctrlKey: true }, "Digit1"), "mac", false)).toBe("frame.moveTo.lights");
    expect(commandForKey(press("4", { ctrlKey: true, altKey: true, shiftKey: true }, "Digit4"), "windows", false)).toBe("frame.moveTo.bias");
    expect(commandForKey(press("Backspace", { metaKey: true }), "mac", true)).toBeNull();
    expect(commandForKey(press("ArrowDown", { ctrlKey: true }), "windows", true)).toBeNull();
    expect(commandForKey(press(".", { metaKey: true }), "mac", true)).toBe("stack.cancel");
  });
  it("leaves the keys of the help window to it: ⌘[ is Previous Frame here, Alt+Left the loupe's", () => {
    expect(commandForKey(press("[", { metaKey: true }), "mac", false)).toBe("frame.previous");
    expect(commandForKey(press("]", { metaKey: true }), "mac", false)).toBe("frame.next");
    expect(commandForKey(press("ArrowLeft", { altKey: true }, "ArrowLeft"), "windows", false)).toBe("view.loupe.left");
    expect(commandForKey(press("f", { ctrlKey: true }), "windows", false)).toBeNull();
    expect(commandForKey(press("f", { metaKey: true }), "mac", false)).toBeNull();
  });
  it("leaves the Option and Alt arrows to a field: they walk through its words", () => {
    const left = press("ArrowLeft", { altKey: true }, "ArrowLeft");
    expect(commandForKey(left, "mac", false)).toBe("view.loupe.left");
    expect(commandForKey(left, "windows", false)).toBe("view.loupe.left");
    expect(commandForKey(left, "mac", true)).toBeNull();
    expect(commandForKey(left, "windows", true)).toBeNull();
  });
  it("leaves Ctrl+Alt letters to a field on Windows, where they are AltGr", () => {
    expect(commandForKey(press("b", { ctrlKey: true, altKey: true }, "KeyB"), "windows", true)).toBeNull();
    expect(commandForKey(press("b", { ctrlKey: true, altKey: true }, "KeyB"), "windows", false)).toBe("view.paintMask");
  });
  it("runs the pixel crosshair with Option and Command, or Ctrl and Alt, and P", () => {
    expect(commandForKey(press("π", { metaKey: true, altKey: true }, "KeyP"), "mac", false)).toBe("view.pixelCrosshair");
    expect(commandForKey(press("p", { ctrlKey: true, altKey: true }, "KeyP"), "windows", false)).toBe("view.pixelCrosshair");
    // Shift and Command and P is Play of the Analyze step.
    expect(commandForKey(press("P", { metaKey: true, shiftKey: true }, "KeyP"), "mac", false)).toBe("frame.play");
  });
  it("leaves Option and an arrow key alone: they move the crosshair in the image area and the loupe in the preview, not a window", () => {
    // Without a loupe to move the command is disabled, and the key goes on to the crosshair of the image.
    expect(commandForKey(press("ArrowRight", { altKey: true }, "ArrowRight"), "mac", false, () => false)).toBeNull();
    expect(commandForKey(press("ArrowRight", { altKey: true }, "ArrowRight"), "windows", false, () => false)).toBeNull();
    expect(commandForKey(press("ArrowRight", { altKey: true }, "ArrowRight"), "mac", false, (id) => id === "view.loupe.right")).toBe("view.loupe.right");
  });
  it("knows no command for a plain letter", () => {
    expect(commandForKey(press("o"), "mac", false)).toBeNull();
  });
});

describe("DoubleRunGuard", () => {
  it("runs the first report and ignores the other source's report of the same command a moment later", () => {
    const guard = new DoubleRunGuard(150);
    expect(guard.accept("key", "view.fit", 1000)).toBe(true);
    expect(guard.accept("menu", "view.fit", 1040)).toBe(false);
  });
  it("works the other way round too", () => {
    const guard = new DoubleRunGuard(150);
    expect(guard.accept("menu", "view.fit", 1000)).toBe(true);
    expect(guard.accept("key", "view.fit", 1010)).toBe(false);
  });
  it("runs a second press of the same key, however fast the key repeats", () => {
    const guard = new DoubleRunGuard(150);
    expect(guard.accept("key", "view.zoomIn", 1000)).toBe(true);
    expect(guard.accept("key", "view.zoomIn", 1030)).toBe(true);
  });
  it("runs another command and the same command after the window", () => {
    const guard = new DoubleRunGuard(150);
    expect(guard.accept("key", "view.fit", 1000)).toBe(true);
    expect(guard.accept("menu", "view.actualSize", 1020)).toBe(true);
    expect(guard.accept("menu", "view.fit", 2000)).toBe(true);
    expect(guard.accept("key", "view.fit", 2200)).toBe(true);
  });
});
