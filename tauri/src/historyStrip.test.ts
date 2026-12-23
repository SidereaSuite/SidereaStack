import { describe, expect, it } from "vitest";

// The Undo and Redo buttons of the history strip take back what the menu's Undo and Redo would (SIDEREA-267): in paint mode a stroke of
// the mask, not a step of the image. So they go through the command, which picks the history (`logic/undoTarget.ts`), and show its state.
const source = Object.values(import.meta.glob<string>("./components/HistoryStrip.vue", { query: "?raw", import: "default", eager: true }))[0] ?? "";
const buttons = source.match(/<div class="seg"[\s\S]*?<\/div>/)?.[0] ?? "";

describe("the Undo and Redo buttons of the history strip", () => {
  it("run the menu's Undo and Redo instead of the image's own history", () => {
    expect(buttons).toContain(`runCommand('edit.undo', 'menu')`);
    expect(buttons).toContain(`runCommand('edit.redo', 'menu')`);
    expect(buttons).not.toMatch(/@click="(undo|redo)\(\)"/);
  });

  it("are enabled and named as the menu items are", () => {
    expect(buttons).toContain("undoItem.enabled");
    expect(buttons).toContain("redoItem.enabled");
    expect(buttons).not.toContain("state.session?.canUndo");
  });
});
