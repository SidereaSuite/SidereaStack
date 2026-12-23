// From a key event to a command, and the guard against running a command twice when the key and the Mac's menu both report it.

import { COMMANDS, bindingsOf } from "./commands";
import type { Platform } from "./platform";
import { matches, type KeyLike } from "./shortcuts";

/** The commands whose key belongs to the text while a field has the focus (Command or Ctrl with Backspace and the down arrow edit and move in it). */
const TEXT_KEYS = new Set(["edit.undo", "edit.redo", "frame.remove", "frame.openAsImage"]);

/**
 * The command a key press runs, or `null`. While a text field has the focus Undo and Redo are the field's, and on Windows and Linux so are
 * the shortcuts with Ctrl and Alt together, which a German keyboard types as AltGr + letter. A command that is only taken while it is enabled
 * (`whileEnabled`: the Option arrows of the loupe) leaves its key to the text field, and to the crosshair of the image when `enabled` says no.
 */
export function commandForKey(event: KeyLike, platform: Platform, typing: boolean, enabled: (id: string) => boolean = () => true): string | null {
  for (const command of COMMANDS) {
    if (typing && TEXT_KEYS.has(command.id)) continue;
    if (command.scope === "help") continue;
    if (command.whileEnabled && (typing || !enabled(command.id))) continue;
    for (const binding of bindingsOf(command, platform)) {
      if (typing && platform !== "mac" && binding.alt && (binding.primary || binding.control)) continue;
      if (matches(event, binding, platform)) return command.id;
    }
  }
  return null;
}

/**
 * On the Mac the system menu catches a shortcut before or after the web view sees the key, and which one is not the same for every key.
 * Whichever reports first runs the command; the other is ignored when it reports the same command a moment later.
 */
export class DoubleRunGuard {
  private last: { source: "key" | "menu"; id: string; at: number } | null = null;

  constructor(private readonly windowMs = 150) {}

  /** Whether the command should run now. A repeat from the same source (a held key) always runs. */
  accept(source: "key" | "menu", id: string, now: number): boolean {
    const previous = this.last;
    this.last = { source, id, at: now };
    return !(previous && previous.source !== source && previous.id === id && now - previous.at <= this.windowMs);
  }
}
