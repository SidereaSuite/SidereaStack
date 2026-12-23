// The histogram plot of the inspector: the columns Rust sums from the bins of the image (`Histogram::columns`) as paths, and the lines
// of the levels the open module names (`HistogramMarker`).

/** The tallest column over all channels, the scale of the plot (1 for an empty histogram so nothing divides by zero). */
export function plotMaximum(channels: readonly (readonly number[])[]): number {
  let maximum = 0;
  for (const columns of channels) for (const value of columns) if (value > maximum) maximum = value;
  return maximum > 0 ? maximum : 1;
}

/** The closed path of one channel over a plot of `width` x `height`, y up, the columns spread over the width. */
export function columnsPath(columns: readonly number[], maximum: number, width: number, height: number): string {
  if (columns.length === 0) return "";
  const step = width / columns.length;
  const parts = [`M0 ${height}`];
  columns.forEach((value, index) => {
    const y = height - Math.min(value / maximum, 1) * height;
    parts.push(`L${(index * step).toFixed(2)} ${y.toFixed(2)}`, `L${((index + 1) * step).toFixed(2)} ${y.toFixed(2)}`);
  });
  parts.push(`L${width} ${height}`, "Z");
  return parts.join(" ");
}

/** The x position of a level (0...1) over a plot of `width`; a level outside the plot sits at its edge. */
export const markerX = (value: number, width: number): number => Math.min(Math.max(value, 0), 1) * width;

/** The colour of a channel's curve: three channels are red, green and blue, one is the luminance (Swift: mono `accent`). */
export const channelColor = (index: number, channelCount: number): string =>
  channelCount === 1 ? "var(--accent)" : (["var(--ch-r)", "var(--ch-g)", "var(--ch-b)"][index] ?? "var(--ch-l)");
