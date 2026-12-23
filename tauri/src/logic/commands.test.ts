import { describe, expect, it } from "vitest";
import fixture from "./accelerators.fixture.json";
import { COMMANDS, bindingsOf, commandById, plannedCommands, shortcutOf, stepCommandId } from "./commands";
import { ACCELERATOR_KEYS, accelerator, display, type Shortcut } from "./shortcuts";
import type { Platform } from "./platform";

const PLATFORMS: Platform[] = ["mac", "windows", "linux"];
const signature = (shortcut: Shortcut, platform: Platform): string => {
  // On Windows and Linux Command does not exist: primary and control are both Ctrl there.
  const ctrl = platform === "mac" ? shortcut.control === true : shortcut.primary === true || shortcut.control === true;
  const key = shortcut.key === "=" ? "+" : shortcut.key.toLowerCase();
  return [platform === "mac" && shortcut.primary ? "cmd" : "", ctrl ? "ctrl" : "", shortcut.alt ? "alt" : "", shortcut.shift ? "shift" : "", key].join("+");
};

describe("the command table", () => {
  it("has one entry per id", () => {
    const ids = COMMANDS.map((command) => command.id);
    expect(new Set(ids).size).toBe(ids.length);
  });

  it("gives no two commands the same binding on any system", () => {
    for (const platform of PLATFORMS) {
      const seen = new Map<string, string>();
      for (const command of COMMANDS) {
        // A command's own alias may share the key of its binding (+ and =). The help window has keys of its own, which the main window never sees.
        const own = new Set(bindingsOf(command, platform).map((binding) => `${command.scope ?? "main"}:${signature(binding, platform)}`));
        for (const key of own) {
          const owner = seen.get(key);
          expect(owner === undefined ? "" : `${platform}: ${key} is on ${owner} and on ${command.id}`).toBe("");
          seen.set(key, command.id);
        }
      }
    }
  });

  it("keeps Command and Control together only where Windows and Linux have a binding of their own", () => {
    for (const command of COMMANDS) {
      const mac = command.shortcut;
      if (mac?.primary && mac.control) expect(command.other, command.id).toBeDefined();
      if (command.other) expect(command.other.primary && command.other.control, command.id).toBeFalsy();
    }
  });

  it("has the bindings of the Swift app for what it has", () => {
    const mac = (id: string): string => display(shortcutOf(commandById(id)!, "mac")!, "mac");
    expect(mac("file.openImage")).toBe("⌘O");
    expect(mac("file.closeImage")).toBe("⌘W");
    expect(mac("file.exportTiff")).toBe("⇧⌘E");
    expect(mac("file.newStack")).toBe("⇧⌘N");
    expect(mac("file.reviewFrames")).toBe("⇧⌘R");
    expect(mac("file.addFrames")).toBe("⇧⌘I");
    expect(mac("file.addFolders")).toBe("⌥⇧⌘I");
    expect(mac("view.history")).toBe("⇧⌘H");
    expect(["lights", "darks", "flats", "bias"].map((group) => mac(`frame.moveTo.${group}`))).toEqual(["⌃⌘1", "⌃⌘2", "⌃⌘3", "⌃⌘4"]);
    expect(mac("frame.openAsImage")).toBe("⌘↓");
    expect(mac("frame.showInFinder")).toBe("⌘R");
    expect(mac("frame.remove")).toBe("⌘⌫");
    expect(mac("stack.cancel")).toBe("⌘.");
    expect(mac("help.back")).toBe("⌘[");
    expect(mac("help.forward")).toBe("⌘]");
    expect(mac("help.find")).toBe("⌘F");
    expect(mac("view.loupeCenter")).toBe("⌥⌘L");
    expect(["left", "right", "up", "down"].map((side) => mac(`view.loupe.${side}`))).toEqual(["⌥←", "⌥→", "⌥↑", "⌥↓"]);
    expect(mac("edit.undo")).toBe("⌘Z");
    expect(mac("edit.redo")).toBe("⇧⌘Z");
    expect(mac("edit.copySteps")).toBe("⇧⌘C");
    expect(mac("edit.pasteSteps")).toBe("⇧⌘V");
    expect(mac("view.fit")).toBe("⌘0");
    expect(mac("view.actualSize")).toBe("⌘1");
    expect(mac("view.zoomIn")).toBe("⌘+");
    expect(mac("view.zoomOut")).toBe("⌘-");
    expect(mac("view.paintMask")).toBe("⌥⌘B");
    expect(mac("view.showMask")).toBe("⌥⌘K");
    expect(mac("view.eraser")).toBe("⌥⌘E");
    expect(mac("view.pixelCrosshair")).toBe("⌥⌘P");
    expect(mac("view.autoStretch")).toBe("⇧⌘A");
    expect(mac("step.linear")).toBe("⌥⌘4");
    expect(mac("window.next")).toBe("⌥⌘→");
    expect(mac("window.minimize")).toBe("⇧⌘M");
    expect(mac("window.move.left")).toBe("⌃⌘←");
    expect(mac("window.resize.taller")).toBe("⌃⇧⌘↓");
    expect(mac("desktop.show.3")).toBe("⌃⌥3");
    expect(mac("frame.previous")).toBe("⌘[");
    expect(mac("frame.next")).toBe("⌘]");
    expect(mac("frame.play")).toBe("⇧⌘P");
    expect(mac("frame.exclude")).toBe("⌘E");
    expect(mac("app.settings")).toBe("⌘,");
    expect(mac("app.quit")).toBe("⌘Q");
  });

  it("uses Ctrl where the Mac uses Command, with the same keys", () => {
    const text = (id: string): string => display(shortcutOf(commandById(id)!, "windows")!, "windows");
    expect(text("file.openImage")).toBe("Ctrl+O");
    expect(text("edit.redo")).toBe("Ctrl+Shift+Z");
    expect(text("view.fit")).toBe("Ctrl+0");
    expect(text("file.exportTiff")).toBe("Ctrl+Shift+E");
    expect(text("window.move.left")).toBe("Alt+Shift+Left");
    expect(text("desktop.show.2")).toBe("Ctrl+Shift+2");
    expect(text("step.stretch")).toBe("Ctrl+Alt+5");
  });

  it("only uses accelerator keys the native menu knows", () => {
    for (const command of COMMANDS) {
      const shortcut = command.shortcut;
      if (!shortcut) continue;
      const key = accelerator(shortcut).split("+").pop() ?? "";
      const known = /^[A-Z0-9]$/.test(key) || (ACCELERATOR_KEYS as readonly string[]).includes(key);
      expect(known, `${command.id}: ${key}`).toBe(true);
    }
  });

  it("matches the accelerators the Rust test of the menu reads", () => {
    const all = COMMANDS.flatMap((command) => {
      const shortcut = command.shortcut;
      return shortcut ? [accelerator(shortcut)] : [];
    });
    expect([...new Set(all)].sort()).toEqual([...fixture].sort());
  });

  it("keeps the Option arrows of the loupe for the loupe: the key is only taken while the loupe can move", () => {
    // The same keys move the pixel crosshair of an image and walk through the words of a text field.
    for (const side of ["left", "right", "up", "down"]) expect(commandById(`view.loupe.${side}`)?.whileEnabled, side).toBe(true);
    expect(COMMANDS.filter((command) => command.whileEnabled).map((command) => command.id)).toEqual(["view.loupe.left", "view.loupe.right", "view.loupe.up", "view.loupe.down"]);
  });

  it("gives the help window Alt and the arrows on Windows and Linux, and keeps its keys out of the main window's table", () => {
    const other = (id: string): string => display(shortcutOf(commandById(id)!, "windows")!, "windows");
    expect(other("help.back")).toBe("Alt+Left");
    expect(other("help.forward")).toBe("Alt+Right");
    expect(other("help.find")).toBe("Ctrl+F");
    expect(COMMANDS.filter((command) => command.scope === "help").map((command) => command.id)).toEqual(["help.back", "help.forward", "help.find"]);
  });

  it("has a command for each workflow step", () => {
    for (const step of ["frames", "analyze", "stack", "linear", "stretch", "finish", "export"] as const) expect(commandById(stepCommandId(step))).toBeDefined();
  });

  it("lists what waits for a later ticket: nothing, no menu item points to one any more", () => {
    expect(plannedCommands().map((command) => command.id)).toEqual([]);
    expect(commandById("file.saveProjectAs")?.planned).toBeUndefined();
    expect(commandById("app.settings")?.planned).toBeUndefined();
    expect(commandById("help.help")?.planned).toBeUndefined();
  });
});
