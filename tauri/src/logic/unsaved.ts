// The questions before edits are discarded (SIDEREA-250). Rust says which windows have edits that no export, edit project or session holds
// (`unsaved_windows`, `Session::has_unsaved_edits`); this decides when that is worth a question and what a key answers. The answers are
// those of the Swift app: Escape cancels, and Return never chooses the button that throws the edits away.

export type DiscardKind = "leaveProject" | "replaceWindows" | "closeWindow" | "quit";

/** The ids among `ids` that have unsaved edits; `ids` empty means every window that has some. */
export function unsavedAmong(unsaved: readonly string[], ids: readonly string[] | null): string[] {
  return ids === null ? [...unsaved] : ids.filter((id) => unsaved.includes(id));
}

/** What a key does in a yes/no question: Escape and Return both cancel (the destructive button is never the default). */
export function questionKey(key: string): "cancel" | null {
  return key === "Escape" || key === "Enter" ? "cancel" : null;
}

/** Where the images of a removed desktop go: a desktop, or nowhere (discarded). */
export type RemovalChoice = number | null;

/** What a key does in the desktop question: Escape cancels; Return confirms a move, but only cancels while the choice is to discard. */
export function removalKey(key: string, choice: RemovalChoice): "cancel" | "confirm" | null {
  if (key === "Escape") return "cancel";
  if (key === "Enter") return choice === null ? "cancel" : "confirm";
  return null;
}

/** The desktops the images can move to, and the one preselected (Rust's `removalTargets`, or discard when there is none). */
export function removalOptions(count: number, removing: number, preselected: number | null): { targets: number[]; choice: RemovalChoice } {
  const targets = Array.from({ length: count }, (_, index) => index).filter((index) => index !== removing);
  return { targets, choice: preselected !== null && targets.includes(preselected) ? preselected : null };
}
