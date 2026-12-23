// What a help button asks for (SIDEREA-258). The window names a topic; Rust (`help/pages.rs`, the same pages as the Swift `HelpPage`) knows
// which page of the bundled docs it lives on, in the language of the app.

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
