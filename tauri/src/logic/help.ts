// What a help button asks for (SIDEREA-258). The window names a topic; Rust (`help/pages.rs`, the same pages as the Swift `HelpPage`) knows
// which page of the bundled docs it lives on, in the language of the app.

import type { Platform } from "./platform";
import type { WorkflowStepId } from "./workflow";

export type HelpTopic =
  | { kind: "home" }
  | { kind: "whatsNew" }
  | { kind: "module"; id: string }
  | { kind: "step"; step: WorkflowStepId };

/** The start page of the docs. */
export const HOME_TOPIC: HelpTopic = { kind: "home" };

/** The "What's new" page, the one the start page's "See All Changes" opens. */
export const WHATS_NEW_TOPIC: HelpTopic = { kind: "whatsNew" };

/** The page of a module, by its id (`builtin.histogram-stretch`). */
export const moduleTopic = (id: string): HelpTopic => ({ kind: "module", id });

/** The page of a workflow step. */
export const stepTopic = (step: WorkflowStepId): HelpTopic => ({ kind: "step", step });

/** What the help window reports (SIDEREA-276): whether it is open and the key window, and whether its history has a page to go back or forward to. */
export interface HelpWindowState {
  open: boolean;
  focused: boolean;
  canGoBack: boolean;
  canGoForward: boolean;
}

export const NO_HELP_WINDOW: HelpWindowState = { open: false, focused: false, canGoBack: false, canGoForward: false };

/**
 * Whether Back, Forward and Find of the Help menu act now. On the Mac the menu is the system's, one for every window, and ⌘[ and ⌘] are
 * Previous and Next Frame in the main window, so the items act only while the help window is the key window. On Windows and Linux the
 * menu is in the main window, so they act while the help window is open.
 */
export function helpKeysActing(platform: Platform, window: HelpWindowState): boolean {
  return window.open && (platform !== "mac" || window.focused);
}
