// What the Frame menu of the Frames step needs to know about the selected frames (SIDEREA-251). Rust decides it (`frames_menu`, the same answer
// the context menu is made from); this only picks the parts the menu bar items are enabled and titled by.

import type { FrameMenu } from "../types";

/** The groups the keys ⌃⌘1 to ⌃⌘4 move to. */
export const MOVE_GROUPS = ["lights", "darks", "flats", "bias"] as const;
export type MoveGroup = (typeof MOVE_GROUPS)[number];

export interface SelectionFacts {
  count: number;
  /** A group the selected frames are all in already: moving there does nothing. */
  moveDisabled: Record<MoveGroup, boolean>;
  excludesAll: boolean;
  /** The selected frames whose files exist. */
  existing: string[];
  /** One frame is selected and its file exists. */
  canOpenAsImage: boolean;
}

/** The facts of the selection, or `null` when nothing is selected. */
export function selectionFacts(menu: FrameMenu | null): SelectionFacts | null {
  if (!menu || menu.count === 0) return null;
  const disabled = (group: MoveGroup): boolean => menu.groups.find((entry) => entry.group === group)?.disabled ?? false;
  return {
    count: menu.count,
    moveDisabled: { lights: disabled("lights"), darks: disabled("darks"), flats: disabled("flats"), bias: disabled("bias") },
    excludesAll: menu.excludesAll,
    existing: menu.existing,
    canOpenAsImage: menu.count === 1 && menu.existing.length === 1,
  };
}
