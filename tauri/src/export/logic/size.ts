// The size choices of the Export step (Swift `ExportSize`): the original, a few long edges and a custom one.

export const LONG_EDGES: readonly number[] = [4096, 2048, 1024];
export const CUSTOM_RANGE: readonly [number, number] = [16, 100000];

/** What the size picker shows for the options' long edge: "original", a listed edge or "custom". */
export function sizeChoice(longEdge: number | null): "original" | "custom" | number {
  if (longEdge === null) return "original";
  return LONG_EDGES.includes(longEdge) ? longEdge : "custom";
}

/** A custom long edge typed by the person, brought into the range; null for text that is no number. */
export function parseEdge(text: string): number | null {
  const value = Number.parseInt(text.replace(/\s/g, ""), 10);
  if (!Number.isFinite(value)) return null;
  return Math.min(CUSTOM_RANGE[1], Math.max(CUSTOM_RANGE[0], value));
}

/** "12.4 MB" / "about 3.2 MB": the estimate of the file. */
export function sizeText(bytes: number, isExact: boolean, about: (size: string) => string): string {
  const units = ["B", "kB", "MB", "GB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1000 && unit < units.length - 1) {
    value /= 1000;
    unit++;
  }
  const text = `${unit === 0 ? Math.round(value) : value.toFixed(1)} ${units[unit]}`;
  return isExact ? text : about(text);
}
