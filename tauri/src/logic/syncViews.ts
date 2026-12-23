// Sync Views (SIDEREA-275): every image window of the desktop shows the zoom and the part of the image of the active one.

import type { Follow, LinkedView } from "../api";

/** Sync Views needs a second window to follow the first. */
export const canSyncViews = (windowCount: number): boolean => windowCount >= 2;

/** The views the other windows take: each one the view of the active window; the active window itself is left out. The caller passes the windows of the shown desktop, so windows on other desktops keep their view. */
export function syncFollowers(windowIds: readonly string[], activeId: string, view: LinkedView): Follow[] {
  return windowIds.filter((id) => id !== activeId).map((id) => ({ id, ...view }));
}
