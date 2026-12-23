import { decimalText, t } from "../i18n";

/** The zoom as shown: device pixels per image pixel as a percentage ("37 %", "6.5 %"). */
export function formatZoom(scale: number): string {
  const percent = scale * 100;
  return `${percent >= 10 ? Math.round(percent) : decimalText(percent, 1)} %`;
}

/** "6000 x 4000, 1 channel" for the status bar. */
export function formatSize(width: number, height: number, channels: number): string {
  return channels === 1 ? t("%lld × %lld, mono", width, height) : t("%lld × %lld, %lld channels", width, height, channels);
}

/** The name of a file from its path, for the window title and the drop message. */
export function fileNameOf(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/** Whether a dropped or chosen file is one the app opens, by the extensions the backend reports (lowercase, no dot). */
export function isOpenable(path: string, extensions: readonly string[]): boolean {
  const dot = path.lastIndexOf(".");
  return dot >= 0 && extensions.includes(path.slice(dot + 1).toLowerCase());
}

/** CPU load as shown in the status bar (Swift: `ProcessUsage.cpuReading`): the share of the whole machine, whole percent, padded to three
 * digits so the readout does not jitter, capped at 100 %. `null` where there is no reading to show. */
export function cpuReading(percentOfOneCore: number | null, cores: number): string | null {
  if (percentOfOneCore === null || !Number.isFinite(percentOfOneCore) || percentOfOneCore < 0 || cores <= 0) return null;
  return `${String(Math.round(Math.min(percentOfOneCore / cores, 100))).padStart(3, "\u2007")} %`;
}

/** The load counts as high when the process keeps nearly every core busy (90 % of all of them). */
export function isHighLoad(percentOfOneCore: number | null, cores: number): boolean {
  if (percentOfOneCore === null || !Number.isFinite(percentOfOneCore) || percentOfOneCore < 0 || cores <= 0) return false;
  return percentOfOneCore >= 0.9 * 100 * cores;
}

/** Memory in the short unit names B, KB, MB, GB, TB (1024 each): no decimals up to 1 KB and from 100 on, one decimal in between. */
export function memoryText(bytes: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = Math.max(bytes, 0);
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  if (unit === 0) return `${Math.floor(value)} B`;
  const tenths = (number: number): number => Math.round(number * 10) / 10;
  if (tenths(value) >= 1024 && unit < units.length - 1) {
    value = tenths(value) / 1024;
    unit += 1;
  }
  return `${decimalText(value, tenths(value) >= 100 ? 0 : 1)} ${units[unit]}`;
}
