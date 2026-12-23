// The help window (SIDEREA-258): the docs of the app, bundled and shown in a window of their own. Every help button, the Help menu and the
// start page call `openHelp`; Rust picks the page and the language.

import * as api from "./api";
import type { HelpTopic } from "./logic/help";
import { reactive } from "vue";
import { NO_HELP_WINDOW, type HelpWindowState } from "./logic/help";
import { state } from "./state";

/** The help window as the Help menu sees it: Rust reports it whenever it opens, closes, gets or loses the focus, or shows another page. */
export const helpWindow = reactive<HelpWindowState>({ ...NO_HELP_WINDOW });

/** Takes what Rust reported of the help window. */
export function takeHelpWindow(reported: HelpWindowState): void {
  Object.assign(helpWindow, reported);
}

/** Opens the help window on the page of `topic`, or brings the open one to it. A failure shows as the window's error text. */
export async function openHelp(topic: HelpTopic): Promise<void> {
  try {
    await api.helpOpen(topic);
  } catch (error) {
    state.error = api.errorText(error);
  }
}
