// Files dropped onto the window open like the Open dialog, each image in a window of its own; a dropped session replaces the windows. Outside the Tauri window there is nothing to listen to.

import { getCurrentWebview } from "@tauri-apps/api/webview";
import { addPaths } from "./frames/state";
import { openDropped, state } from "./state";
import { addDroppedToQueue, stack } from "./stack/state";

export function openDroppedFiles(): void {
  try {
    void getCurrentWebview()
      .onDragDropEvent((event) => {
        const payload = event.payload;
        if (payload.type === "enter" || payload.type === "over") state.dropping = true;
        else if (payload.type === "leave") state.dropping = false;
        else if (payload.type === "drop") {
          state.dropping = false;
          // On the Frames step of an open project, what is dropped is added to its frames (SIDEREA-257).
          if (payload.paths.length === 0) return;
          // Over the stack queue, project folders join the queue (SIDEREA-259).
          if (stack.dialog === "queue") {
            void addDroppedToQueue(payload.paths);
            return;
          }
          if (state.step === "frames" && state.project) void addPaths(payload.paths);
          else void openDropped(payload.paths);
        }
      })
      .catch(() => undefined);
  } catch {
    // Not running inside Tauri.
  }
}
