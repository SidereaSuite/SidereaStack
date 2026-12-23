// What the About window shows (SIDEREA-271): the licence of the app, where its source code lives, and the licences of what it contains.

export const LICENSE_ID = "GPL-3.0-or-later";

/** Where the source code lives. The one place the address is written down. */
export const SOURCE_URL = "https://github.com/SidereaSuite/SidereaStack";

/** One licence text and everything under it (Rust crates, npm packages, LibRaw, the font). */
export interface LicenseSection {
  license: string;
  text: string;
  packages: { name: string; version: string; url: string }[];
}

/** The list written by `pnpm gen:licenses` (committed, see `scripts/gen-licenses.mjs`). It is loaded when the window is opened, so it stays out of the start-up bundle. */
export async function loadLicenses(): Promise<LicenseSection[]> {
  const file = await import("../assets/third-party-licenses.json");
  return file.default.sections;
}
