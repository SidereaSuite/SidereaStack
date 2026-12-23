// @ts-expect-error the app has no @types/node: a `?raw` import of a .css file comes back empty under Vitest, so the file is read directly
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import design from "../../../DESIGN.md?raw";

// The Increase Contrast values of the coloured module icons are design values in DESIGN.md ("Module icon colors"); icons.css has to
// draw them when the system asks for more contrast (SIDEREA-226).
const css: string = readFileSync(new URL("./icons.css", import.meta.url), "utf8");

/** `iconRed` → `--icon-red`. */
function property(token: string): string {
  return `--${token.replace(/([A-Z])/g, "-$1").toLowerCase()}`;
}

/** The Increase Contrast pairs of the token table: property → [light, dark]. */
function designPairs(): Map<string, [string, string]> {
  const pairs = new Map<string, [string, string]>();
  const row = /^\| `(icon[A-Za-z]+)` \| `#[0-9A-Fa-f]{6}` \| `#[0-9A-Fa-f]{6}` \| `(#[0-9A-Fa-f]{6})` \| `(#[0-9A-Fa-f]{6})` \|/gm;
  for (const match of design.matchAll(row)) pairs.set(property(match[1]!), [match[2]!.toLowerCase(), match[3]!.toLowerCase()]);
  return pairs;
}

/** The declarations of `selector` inside the `@media (prefers-contrast: more)` block of icons.css. */
function highContrast(selector: string): Map<string, string> {
  const media = css.match(/@media \(prefers-contrast: more\) \{([\s\S]*)\}\s*$/)?.[1] ?? "";
  const body = media.match(new RegExp(`${selector.replace(/[[\]"]/g, "\\$&")}\\s*\\{([^}]*)\\}`))?.[1] ?? "";
  return new Map([...body.matchAll(/(--[\w-]+):\s*([^;]+);/g)].map((match) => [match[1]!, match[2]!.trim().toLowerCase()]));
}

describe("module icon colours with Increase Contrast", () => {
  it("draw the high-contrast pairs of DESIGN.md in light and dark", () => {
    const pairs = designPairs();
    expect(pairs.size).toBe(8);
    const light = highContrast('[data-theme="light"]');
    const dark = highContrast('[data-theme="dark"]');
    for (const [name, [lightValue, darkValue]] of pairs) {
      expect(light.get(name), `${name} light`).toBe(lightValue);
      expect(dark.get(name), `${name} dark`).toBe(darkValue);
    }
  });
});
