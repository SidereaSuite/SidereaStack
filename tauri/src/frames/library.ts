// What happens to the master library when its folder changes or it is deleted (SIDEREA-219). Shared by the Master Library page and the
// settings window, which has the same two buttons as the Swift settings; the questions are the dialogs of `FramesQuestions`.

import { t } from "../i18n";
import { saveSetting } from "../projectState";
import * as api from "./api";
import { asksForTransfer } from "./logic/masters";
import { frames } from "./state";
import type { Library } from "./types";

/** Moves the library to `chosen` (`null`: the default folder) and saves the setting. The masters of the old folder are moved, copied or left
 * according to the answer when the new folder holds no library of its own; Cancel changes nothing and answers false. */
export async function changeLibraryFolder(library: Library, chosen: string | null): Promise<boolean> {
  const target = chosen ?? library.defaultFolder;
  if (target === library.folder) return false;
  let transfer: "move" | "copy" | "none" = "none";
  if (asksForTransfer(library, await api.folderHoldsLibrary(target), target)) {
    const answer = await new Promise<"move" | "copy" | "none" | "cancel">((resolve) => {
      frames.transferQuestion = { folder: target, resolve };
    });
    frames.transferQuestion = null;
    if (answer === "cancel") return false;
    transfer = answer;
  }
  await api.changeLibraryFolder(chosen, transfer);
  await saveSetting({ masterLibraryFolder: chosen });
  return true;
}

/** Asks before every master and the index file of the library are deleted; only the button deletes. `afterwards` gets the error, if any. */
export function askDeleteLibrary(library: Library, afterwards: (error?: unknown) => Promise<void>): void {
  frames.confirm = {
    title: t("Delete the whole master library?"),
    message: t("%lld masters and the library's index file in “%@” are deleted and cannot be restored. Other files in the folder stay. Projects that use one of these masters build it from their frames again.", library.masters.count, library.folder),
    button: t("Delete Library"),
    run: async () => {
      try {
        await api.removeLibrary();
      } catch (error) {
        await afterwards(error);
        return;
      }
      await afterwards();
    },
  };
}
