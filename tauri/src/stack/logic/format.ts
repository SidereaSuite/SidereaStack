// Small texts of the Stack step.

/** A size as the Mac shows a file: decimal units (`ProcessUsage.byteText(_, style: .file)`). */
export function bytesText(bytes: number): string {
  if (bytes < 1000) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes;
  let unit = -1;
  while (value >= 1000 && unit < units.length - 1) {
    value /= 1000;
    unit += 1;
  }
  const rounded = Math.round(value * 10) / 10;
  return `${rounded >= 100 ? Math.round(rounded) : rounded} ${units[unit]}`;
}

/** The time of a log line, "14:03:21" (the 24-hour clock of the system's locale is the window's own concern; the log file carries the zone). */
export function clockText(ms: number): string {
  return new Date(ms).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit", second: "2-digit" });
}

/** "42 %" for a fraction. */
export const percentText = (fraction: number): string => `${Math.round(Math.max(0, Math.min(1, fraction)) * 100)} %`;

/** The CSS width of a bar for a fraction: "38%" (no space, unlike the text of `percentText`). */
export const barWidth = (fraction: number): string => `${Math.round(Math.max(0, Math.min(1, fraction)) * 100)}%`;
