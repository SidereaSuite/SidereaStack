// What the window makes of the run's state (SIDEREA-259): the sentence a screen reader hears, the fraction of a step, and how the log grows.
// Rust sends the state at most five times a second; the log comes in increments by the number of lines the window already has.

import { t } from "../../i18n";
import type { LogLine, RunPhase, RunState, StepRow } from "../types";

/** "3:07" or "1:02:03": how long a run took (Swift: `StackingModel.duration`; the same as `duration_text` of Rust). */
export function durationText(seconds: number): string {
  const total = Math.max(0, Math.round(seconds));
  const pad = (value: number): string => String(value).padStart(2, "0");
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const rest = total % 60;
  return hours > 0 ? `${hours}:${pad(minutes)}:${pad(rest)}` : `${minutes}:${pad(rest)}`;
}

/** The one sentence a change of the run is worth to a screen reader: the start and the three ends, never the progress in between. */
export function announcement(before: RunState | null, after: RunState): string | null {
  const earlier: RunPhase = before && before.runId === after.runId ? before.phase : "idle";
  if (earlier === after.phase) return null;
  switch (after.phase) {
    case "running":
      return t("Started with %lld frames", after.frameCount);
    case "done":
      return t("Done in %@", durationText(after.durationSeconds ?? 0));
    case "failed":
      return t("Failed: %@", after.message ?? "");
    case "cancelled":
      return t("Cancelled");
    default:
      return null;
  }
}

/** How far a step is, 0...1; a step that has no total yet is at 0. */
export function stepFraction(step: StepRow): number {
  return step.total > 0 ? Math.min(1, step.completed / step.total) : 0;
}

/** The log after a request for the lines from `have`: the new lines are appended; a log that restarted (a new run) replaces the old one. */
export function grownLog(current: LogLine[], increment: LogLine[], total: number): LogLine[] {
  if (total < current.length) return increment.slice(0, total);
  return [...current, ...increment].slice(0, Math.max(total, current.length));
}

/** Whether the window must ask for the details: lines or alignments it has not seen yet, or another run. */
export function needsDetails(seen: { runId: number; log: number; alignments: number }, state: RunState): boolean {
  return seen.runId !== state.runId || seen.log !== state.logCount || seen.alignments !== state.alignmentCount;
}
