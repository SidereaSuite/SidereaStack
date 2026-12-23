// Keyboard shortcuts as data: one description per binding, matched against key events, shown in menus and handed to the native menu as an
// accelerator. "Primary" is the Command key on the Mac and Ctrl on Windows and Linux, so one description serves every system.

import type { Platform } from "./platform";

export interface Shortcut {
  /** The character of the key as `KeyboardEvent.key` gives it ("o", "0", "`", "+") or one of "ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Enter". */
  key: string;
  /** Command on the Mac, Ctrl elsewhere. */
  primary?: boolean;
  shift?: boolean;
  alt?: boolean;
  /** The Control key of the Mac next to Command. On Windows and Linux Ctrl is already the primary key, so such a shortcut needs its own variant there. */
  control?: boolean;
}

/** The part of a key event the matching reads. */
export interface KeyLike {
  key: string;
  code: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}

const NAMED_CODES: Record<string, string> = {
  "`": "Backquote", ",": "Comma", ".": "Period", "-": "Minus", "=": "Equal", "+": "Equal", "[": "BracketLeft", "]": "BracketRight", "/": "Slash", "?": "Slash",
};

/** The physical key (`KeyboardEvent.code`) of a key description: the one to compare while Option or Alt changes the typed character. */
export function codeOf(key: string): string {
  if (/^[a-z]$/i.test(key)) return `Key${key.toUpperCase()}`;
  if (/^[0-9]$/.test(key)) return `Digit${key}`;
  return NAMED_CODES[key] ?? key;
}

/** Letters, digits, arrows and Enter care about Shift; for the other keys ("+", "?") Shift is only how the character is reached. */
const careAboutShift = (key: string): boolean => /^[a-z0-9]$/i.test(key) || key.startsWith("Arrow") || key === "Enter";

/** Whether a key event is exactly this shortcut on this platform: the same modifiers and no others. */
export function matches(event: KeyLike, shortcut: Shortcut, platform: Platform): boolean {
  const mac = platform === "mac";
  if (event.metaKey !== (mac && shortcut.primary === true)) return false;
  const wantsCtrl = mac ? shortcut.control === true : shortcut.primary === true || shortcut.control === true;
  if (event.ctrlKey !== wantsCtrl) return false;
  if (event.altKey !== (shortcut.alt === true)) return false;
  if (careAboutShift(shortcut.key) && event.shiftKey !== (shortcut.shift === true)) return false;
  // With Option or Alt held the typed character is another one (Option+1 types an inverted exclamation mark), and with Shift a symbol key types
  // its upper character (Shift+` is ~), so the physical key counts.
  if (shortcut.alt || (shortcut.shift && !careAboutShift(shortcut.key))) return event.code === codeOf(shortcut.key);
  return event.key.toLowerCase() === shortcut.key.toLowerCase();
}

const GLYPHS: Record<string, string> = { ArrowLeft: "←", ArrowRight: "→", ArrowUp: "↑", ArrowDown: "↓", Enter: "↩", Backspace: "⌫" };
const WORDS: Record<string, string> = { ArrowLeft: "Left", ArrowRight: "Right", ArrowUp: "Up", ArrowDown: "Down", Enter: "Enter", Backspace: "Backspace", Delete: "Delete" };

/** The text a menu shows beside an item: "⌥⌘B" on the Mac (Control, Option, Shift, Command in that order), "Ctrl+Alt+B" elsewhere. */
export function display(shortcut: Shortcut, platform: Platform): string {
  if (platform === "mac") {
    const key = GLYPHS[shortcut.key] ?? shortcut.key.toUpperCase();
    return `${shortcut.control ? "⌃" : ""}${shortcut.alt ? "⌥" : ""}${shortcut.shift ? "⇧" : ""}${shortcut.primary ? "⌘" : ""}${key}`;
  }
  const parts: string[] = [];
  if (shortcut.primary || shortcut.control) parts.push("Ctrl");
  if (shortcut.alt) parts.push("Alt");
  if (shortcut.shift) parts.push("Shift");
  parts.push(WORDS[shortcut.key] ?? shortcut.key.toUpperCase());
  return parts.join("+");
}

/** The key tokens the native menu understands (the accelerator syntax of Tauri's menu: letters, digits and these names). */
export const ACCELERATOR_KEYS = ["Backquote", "Comma", "Period", "Minus", "Equal", "BracketLeft", "BracketRight", "Slash", "Left", "Right", "Up", "Down", "Enter", "Backspace", "Delete"] as const;

const ACCELERATOR_NAMES: Record<string, string> = {
  "`": "Backquote", ",": "Comma", ".": "Period", "-": "Minus", "=": "Equal", "+": "Equal", "[": "BracketLeft", "]": "BracketRight", "/": "Slash", "?": "Slash",
  ArrowLeft: "Left", ArrowRight: "Right", ArrowUp: "Up", ArrowDown: "Down", Enter: "Enter", Backspace: "Backspace", Delete: "Delete",
};

/**
 * The accelerator string of the native menu for a shortcut ("CmdOrCtrl+Shift+O"). "+" has no token of its own and shares the key with "=",
 * and "?" is Shift and "/": the menu then names the physical key.
 */
export function accelerator(shortcut: Shortcut): string {
  const parts: string[] = [];
  if (shortcut.primary) parts.push("CmdOrCtrl");
  if (shortcut.control) parts.push("Control");
  if (shortcut.alt) parts.push("Alt");
  if (shortcut.shift || shortcut.key === "?") parts.push("Shift");
  parts.push(ACCELERATOR_NAMES[shortcut.key] ?? shortcut.key.toUpperCase());
  return parts.join("+");
}
