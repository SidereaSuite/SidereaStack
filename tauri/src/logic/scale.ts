// The "Text Size" setting (SIDEREA-134 in the Swift app): one factor that every font size and every text-bound length is multiplied by.
// Border widths, radii, hairlines and spaces do not scale. The tokens of the design stay the source: the factor is applied to their
// values (read from the style sheet) and put on <html> as overrides, so a change of the design reaches this app without a second table.

/** The offered steps in percent. */
export const TEXT_SIZES: readonly number[] = [100, 115, 130, 150];
export const DEFAULT_TEXT_SIZE = 100;

/** A stored choice; anything that is not one of the steps (an older or damaged value) means 100 %. */
export function parseTextSize(stored: string | null): number {
  const percent = Number(stored);
  return TEXT_SIZES.includes(percent) ? percent : DEFAULT_TEXT_SIZE;
}

/** The tokens that scale: fonts, the heights of controls and bars, the icon size and the widths of the side panel and of fields. */
export const SCALED_TOKENS: readonly string[] = [
  "--fs", "--fs-s", "--fs-xs", "--fs-l", "--fs-xl", "--fs-text",
  "--h-btn", "--h-field", "--h-row", "--icon-size",
  "--toolbar", "--status", "--side", "--w-num", "--w-menu", "--w-dialog",
  // The lengths of `styles/layout.css`
  "--step-pill-h", "--step-circle", "--step-compact-below", "--tile-max", "--tile-icon", "--tile-icon-small", "--history-h",
];

/** The overrides for a text size: every scaled token that is a length in pixels, multiplied by the factor and rounded to half a pixel. */
export function scaledTokens(read: (name: string) => string, percent: number): Record<string, string> {
  const factor = percent / 100;
  const result: Record<string, string> = {};
  for (const name of SCALED_TOKENS) {
    const match = /^\s*(\d+(?:\.\d+)?)px\s*$/.exec(read(name));
    if (match?.[1] === undefined) continue;
    result[name] = `${Math.round(Number(match[1]) * factor * 2) / 2}px`;
  }
  return result;
}
