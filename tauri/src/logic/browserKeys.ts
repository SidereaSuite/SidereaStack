// Keys that a web view answers with a page of its own: reload, find, print, page zoom, view source, the developer tools, going back. In
// the release build the app is not a web page, so these do nothing there (the key handler stops them). Keys the app uses itself are
// decided before: this list only covers what is left over.

import type { Platform } from "./platform";
import { matches, type KeyLike, type Shortcut } from "./shortcuts";

const ctrlKeys = (...keys: string[]): Shortcut[] => keys.flatMap((key) => [{ key, primary: true }, { key, primary: true, shift: true }]);

const BLOCKED: readonly Shortcut[] = [
  // Reload, find, find next, print, view source, save page, downloads and history pages, address bar
  ...ctrlKeys("r", "f", "g", "p", "u", "s", "j", "h", "l", "d"),
  // Developer tools: Ctrl+Shift+I and Ctrl+Shift+J on Windows and Linux, Command+Option+I, J and U on the Mac
  { key: "i", primary: true, shift: true },
  { key: "i", primary: true, alt: true },
  { key: "j", primary: true, alt: true },
  { key: "u", primary: true, alt: true },
  // Page zoom: the app zooms the image, never the page
  { key: "+", primary: true },
  { key: "=", primary: true },
  { key: "-", primary: true },
  { key: "0", primary: true },
  // Back and forward in the history of the page
  { key: "ArrowLeft", alt: true },
  { key: "ArrowRight", alt: true },
  { key: "[", primary: true },
  { key: "]", primary: true },
];

/** Whether a key press would make the web view do a browser thing (not an app command). */
export function isBrowserKey(event: KeyLike, platform: Platform): boolean {
  if (/^F(3|5|7|12)$/.test(event.key)) return true;
  return BLOCKED.some((shortcut) => matches(event, shortcut, platform));
}
