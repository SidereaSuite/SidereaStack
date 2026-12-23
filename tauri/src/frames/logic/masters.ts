// What the master pages ask before they delete or move something, and what the library's folder dialog offers.

import type { Library, Transfer } from "../types";

/** Whether the question "move, copy or start empty?" is asked when the folder changes (SIDEREA-219): the old library has masters and the new
 * folder holds none (a folder that holds a library is taken over as it is). */
export function asksForTransfer(old: Library, newFolderHoldsLibrary: boolean, newFolder: string): boolean {
  return old.masters.count > 0 && !newFolderHoldsLibrary && newFolder !== old.folder;
}

export const TRANSFERS: readonly Transfer[] = ["move", "copy", "none"];

/** A key in a confirmation of something that cannot be undone: Escape cancels, and Return cancels too — only a click deletes. */
export function destructiveKey(key: string): "cancel" | null {
  return key === "Escape" || key === "Enter" ? "cancel" : null;
}

/** The last part of a folder path. */
export function folderName(path: string): string {
  const parts = path.split(/[\\/]/).filter((part) => part.length > 0);
  return parts[parts.length - 1] ?? path;
}
