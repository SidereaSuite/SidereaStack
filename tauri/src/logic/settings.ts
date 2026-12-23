// The settings of the app (SIDEREA-250) as the window sees them: the shape Rust keeps in `settings.json`, the choices each control offers,
// and the small rules around them. The values and their defaults are those of the Swift app (tag v0.9.1); Rust is the owner of the file
// and answers every change with the settings as it saved them.

import { language, t } from "../i18n";
import type { Appearance } from "./theme";

export type Language = "system" | "en" | "de";

export interface Settings {
  appearance: Appearance;
  textSizePercent: number;
  language: Language;
  autoStretchOnOpen: boolean;
  linkChannelsOnOpen: boolean;
  livePreview: boolean;
  livePreviewMaxDimension: number;
  histogramLogScale: boolean;
  showResourceUsage: boolean;
  mirrorResults: boolean;
  mosaicMemoryGB: number;
  graxpertPath: string | null;
  graxpertExchangeFolder: string | null;
  masterLibraryFolder: string | null;
  /** How many threads the app may compute on; `null` is all cores. */
  computeThreads: number | null;
}

export const DEFAULT_SETTINGS: Settings = {
  appearance: "system",
  textSizePercent: 100,
  language: "system",
  autoStretchOnOpen: false,
  linkChannelsOnOpen: true,
  livePreview: true,
  livePreviewMaxDimension: 2048,
  histogramLogScale: true,
  showResourceUsage: true,
  mirrorResults: true,
  mosaicMemoryGB: 2.4,
  graxpertPath: null,
  graxpertExchangeFolder: null,
  masterLibraryFolder: null,
  computeThreads: null,
};

/** The thread counts the Compute threads menu offers: 1 up to the cores of the machine (at least 1). */
export const computeThreadChoices = (cores: number): readonly number[] =>
  Array.from({ length: Math.max(1, Math.floor(cores)) }, (_, index) => index + 1);

/** The choices of the language setting; "System" is translated, the two languages are named in their own language. */
export const languageChoices = (): readonly { value: Language; label: string }[] => [
  { value: "system", label: t("System") },
  { value: "en", label: "English" },
  { value: "de", label: "Deutsch" },
];

/** The name of an appearance in the language of the window. */
export const appearanceLabel = (appearance: Appearance): string => {
  switch (appearance) {
    case "system": return t("System");
    case "light": return t("settings.appearance.light");
    case "dark": return t("settings.appearance.dark");
    case "redlight": return t("settings.appearance.redlight");
  }
};

/** The sizes of the live preview in pixels along the longer side. */
export const PREVIEW_DIMENSIONS: readonly number[] = [1024, 2048, 4096];

/** The memory the mosaic may use, in GB. */
export const MOSAIC_MEMORY_GB: readonly number[] = [2.4, 4, 6, 8, 12, 16, 24, 32];

/** A path as a person reads it: the home folder is written `~`. */
export function abbreviatePath(path: string, home: string | null): string {
  if (!home) return path;
  const base = home.replace(/[\\/]+$/, "");
  if (path === base) return "~";
  return path.startsWith(`${base}/`) || path.startsWith(`${base}\\`) ? `~${path.slice(base.length)}` : path;
}

/** The last part of a path. */
export function baseName(path: string): string {
  return path.split(/[\\/]/).filter((part) => part !== "").pop() ?? path;
}

/** "Mar 3, 2026" for a Unix time in seconds, in the language of the system; an empty text without a date. */
export function recentDate(seconds: number | null, locale: string = language.value): string {
  if (seconds === null) return "";
  return new Date(seconds * 1000).toLocaleDateString(locale, { dateStyle: "medium" });
}

/** The title of a project in the Open Recent menu: its name and where it is. */
export function recentMenuTitle(entry: { name: string; path: string }, home: string | null): string {
  const place = abbreviatePath(entry.path, home);
  return entry.name === baseName(entry.path) ? place : `${entry.name} — ${place}`;
}

/** A name a file can have: not empty, no folder separators and no characters Windows refuses. */
export function isFileNameAllowed(name: string): boolean {
  const trimmed = name.trim();
  return trimmed !== "" && trimmed !== "." && trimmed !== ".." && !/[\\/:*?"<>|\u0000-\u001f]/.test(trimmed);
}
