// What a run or the queue means where the app leaves a project or ends (SIDEREA-259; Swift: `StackingModel.isRunning` guards, the quit alert
// of `AppDelegate`). Switching projects while a stack runs is refused with a note; quitting asks, and a "Quit" cancels what runs and waits
// until it has stopped, so no half result stays in the project.

import { reactive } from "vue";
import * as api from "./api";

/** The question before quitting while something stacks; `null` when none is open. */
export const quitQuestion = reactive({ lines: [] as string[], resolve: null as ((quit: boolean) => void) | null });

/** Throws the note when the open project is being stacked and the person wants to switch away from it. */
export async function refuseSwitchWhileStacking(): Promise<void> {
  let guard;
  try {
    guard = await api.guard();
  } catch {
    return;
  }
  if (guard.switchRefusal) throw guard.switchRefusal;
}

/** The question before the app ends. True when quitting may go on: nothing stacks, or the person chose Quit (what runs is cancelled and has stopped). */
export async function askStackBeforeQuit(): Promise<boolean> {
  let guard;
  try {
    guard = await api.guard();
  } catch {
    return true;
  }
  if (guard.quitLines.length === 0) return true;
  const quit = await new Promise<boolean>((resolve) => {
    quitQuestion.lines = guard.quitLines;
    quitQuestion.resolve = resolve;
  });
  quitQuestion.resolve = null;
  quitQuestion.lines = [];
  if (!quit) return false;
  await api.stopForQuit();
  return true;
}
