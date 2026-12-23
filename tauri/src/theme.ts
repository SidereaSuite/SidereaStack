// Puts the appearance on <html>, where the tokens pick it up (`data-theme`). The choice is kept in the web view's storage; the window
// follows the appearance of the system while it runs, unless a fixed one is chosen.

import { dataTheme, parseAppearance, type Appearance } from "./logic/theme";
import { parseTextSize, scaledTokens, SCALED_TOKENS } from "./logic/scale";

const STORAGE_KEY = "siderea-stack-next.appearance";

let appearance: Appearance = "system";
let systemDark = true;

function apply(): void {
  document.documentElement.dataset.theme = dataTheme(appearance, systemDark);
}

/** The stored choice, or System. */
export function storedAppearance(): Appearance {
  return parseAppearance(localStorage.getItem(STORAGE_KEY));
}

export function showAppearance(next: Appearance): void {
  appearance = next;
  localStorage.setItem(STORAGE_KEY, next);
  apply();
}

/** Follows the system from now on; the first appearance is the stored one. */
export function startTheme(): Appearance {
  appearance = storedAppearance();
  const query = window.matchMedia("(prefers-color-scheme: dark)");
  systemDark = query.matches || !window.matchMedia("(prefers-color-scheme: light)").matches;
  apply();
  query.addEventListener("change", (event) => {
    systemDark = event.matches;
    apply();
  });
  return appearance;
}

const TEXT_SIZE_KEY = "siderea-stack-next.text-size";

/** The stored Text Size in percent, or 100. */
export function storedTextSize(): number {
  return parseTextSize(localStorage.getItem(TEXT_SIZE_KEY));
}

/** Scales the fonts and the text-bound lengths: the tokens of the style sheet times the factor, as overrides on <html>. */
export function showTextSize(percent: number): void {
  const root = document.documentElement;
  // The values are read without the overrides of an earlier size, so a change never compounds.
  for (const name of SCALED_TOKENS) root.style.removeProperty(name);
  const computed = getComputedStyle(root);
  for (const [name, value] of Object.entries(scaledTokens((token) => computed.getPropertyValue(token), percent))) root.style.setProperty(name, value);
  localStorage.setItem(TEXT_SIZE_KEY, String(percent));
}
