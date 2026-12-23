// The operating system the window runs on. It decides the modifier key of the shortcuts (Cmd on the Mac, Ctrl elsewhere), whether the menu
// bar is the system's or one inside the window, and how the wheel behaves.

export type Platform = "mac" | "windows" | "linux";

/** The platform from the user agent of the web view. Anything that is neither Mac nor Windows is treated like Linux. */
export function detectPlatform(userAgent: string): Platform {
  if (userAgent.includes("Macintosh") || userAgent.includes("Mac OS X")) return "mac";
  if (userAgent.includes("Windows")) return "windows";
  return "linux";
}

export const isMac = (platform: Platform): boolean => platform === "mac";
