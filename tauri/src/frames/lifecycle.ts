// The project's frame changes where the app leaves a project or ends (SIDEREA-257). Switching to another project saves first, without a
// question, and a save that fails keeps the project open (Swift: `saveBeforeLeaving`). Quitting asks "Save Changes Before Quitting?".

import * as api from "./api";
import { frames } from "./state";
import type { SaveAnswer } from "./logic/lifecycle";
import type { FramesSnapshot } from "./types";

/** The open project's state as Rust holds it; `null` when it cannot be read (not inside Tauri). */
async function current(): Promise<FramesSnapshot | null> {
  try {
    return await api.snapshot();
  } catch {
    return null;
  }
}

/** Whether the open project has frame changes nobody saved; asks Rust, which holds the project. */
export async function hasUnsavedFrames(): Promise<boolean> {
  return (await current())?.dirty ?? false;
}

/** Writes the project's frame changes before it is left. Throws the text of a failed save, so the caller stops. */
export async function saveBeforeLeaving(): Promise<void> {
  if (await hasUnsavedFrames()) frames.snapshot = await api.save();
}

/** Saves what the person asked to save (Save Project): a project without changes is left as it is. */
export async function saveFrames(): Promise<void> {
  frames.snapshot = await api.save();
}

/** The question before the app ends with unsaved frame changes. True when quitting may go on (saved or discarded). */
export async function askBeforeQuit(): Promise<boolean> {
  const snapshot = await current();
  if (!snapshot?.dirty) return true;
  const answer = await new Promise<SaveAnswer>((resolve) => {
    frames.saveQuestion = { resolve, name: snapshot.name, losesMore: snapshot.importing !== null };
  });
  frames.saveQuestion = null;
  if (answer === "cancel") return false;
  if (answer === "discard") return true;
  try {
    await saveFrames();
    return true;
  } catch (error) {
    frames.message = String(error);
    return false;
  }
}
