import type { Platform } from "../../logic/platform";

/** The catalog key of the item that shows files in the platform's file manager: Finder on the Mac, Explorer on Windows, Files elsewhere. */
export function revealKey(platform: Platform): "Show in Finder" | "Show in Explorer" | "Show in Files" {
  if (platform === "mac") return "Show in Finder";
  return platform === "windows" ? "Show in Explorer" : "Show in Files";
}
