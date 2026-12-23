// The help window (SIDEREA-258): the docs of the app, bundled and shown in a window of their own. Every help button, the Help menu and the
// start page call `openHelp`; Rust picks the page and the language.

import * as api from "./api";
import type { HelpTopic } from "./logic/help";
import { state } from "./state";

/** Opens the help window on the page of `topic`, or brings the open one to it. A failure shows as the window's error text. */
export async function openHelp(topic: HelpTopic): Promise<void> {
  try {
    await api.helpOpen(topic);
  } catch (error) {
    state.error = api.errorText(error);
  }
}
