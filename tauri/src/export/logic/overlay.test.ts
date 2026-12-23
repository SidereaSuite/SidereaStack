import { describe, expect, it } from "vitest";
import { addBlock, canMove, colorFromHex, colorHex, hasBorder, insertAt, moveBlock, movedPlacement, neighbourBlock, newText, screenOffset, removeBlock, withBorder, withPlacement, withText } from "./overlay";
import type { Overlay, Placement } from "../types";

const empty: Overlay = { version: 1, blocks: [] };

describe("the overlay editor", () => {
  it("adds blocks on top and moves them in the draw order", () => {
    const a = newText("A");
    const b = newText("B");
    const overlay = addBlock(addBlock(empty, a), b);
    expect(overlay.blocks.map((block) => block.id)).toEqual([a.id, b.id]);
    expect(moveBlock(overlay, a.id, 1).blocks.map((block) => block.id)).toEqual([b.id, a.id]);
    expect(canMove(overlay, a.id, -1)).toBe(false);
    expect(moveBlock(overlay, a.id, -1)).toBe(overlay);
    expect(removeBlock(overlay, a.id).blocks).toHaveLength(1);
  });
  it("keeps margins and size inside their ranges", () => {
    const block = withPlacement(newText("A"), { marginX: 500, marginY: -500, size: 99 });
    expect(block.placement).toMatchObject({ marginX: 100, marginY: -100, size: 20 });
  });
  it("keeps the line spacing inside its range", () => {
    const block = withText(newText("A"), { lineSpacing: 10 });
    expect("text" in block.content && block.content.text._0.lineSpacing).toBe(3);
  });
  it("inserts a placeholder at the caret", () => {
    expect(insertAt("Hello world", "{Objekt}", 5)).toEqual({ text: "Hello{Objekt} world", caret: 13 });
    expect(insertAt("abc", "{x}", null).text).toBe("abc{x}");
  });
  it("sets the same border width on all sides and removes it at zero", () => {
    const bordered = withBorder(empty, 4);
    expect(bordered.border).toMatchObject({ top: 4, leading: 4, bottom: 4, trailing: 4 });
    expect(hasBorder(bordered)).toBe(true);
    expect(hasBorder(withBorder(bordered, 0))).toBe(false);
    expect(withBorder(empty, 99).border?.top).toBe(50);
  });
  it("converts colours to and from hex", () => {
    expect(colorHex({ red: 1, green: 0, blue: 0.5, alpha: 1 })).toBe("#ff0080");
    expect(colorFromHex("#ff0000", 0.5)).toEqual({ red: 1, green: 0, blue: 0, alpha: 0.5 });
  });
});

describe("moving a block on the preview", () => {
  const leading = { anchor: "topLeading", reference: "image", marginX: 2, marginY: 3, size: 2.5 } as const;
  const trailingBottom = { ...leading, anchor: "bottomTrailing" } as const;
  it("changes the margins in the direction the block moves", () => {
    expect(movedPlacement(leading, 1.5, -1)).toMatchObject({ anchor: "topLeading", marginX: 3.5, marginY: 2 });
    // A trailing or bottom anchor measures its margin from the other side.
    expect(movedPlacement(trailingBottom, 1.5, -1)).toMatchObject({ marginX: 0.5, marginY: 4 });
  });
  it("leaves no float noise and keeps the margins in their range", () => {
    let placement: Placement = leading;
    for (let step = 0; step < 3; step++) placement = movedPlacement(placement, 0.1, 0);
    expect(placement.marginX).toBe(2.3);
    expect(movedPlacement(leading, 500, -500)).toMatchObject({ marginX: 100, marginY: -100 });
  });
  it("tells how far a block moved since the picture was drawn", () => {
    expect(screenOffset(movedPlacement(trailingBottom, 2, 1), trailingBottom)).toEqual({ x: 2, y: 1 });
    expect(screenOffset({ ...leading, anchor: "top" }, leading)).toEqual({ x: 0, y: 0 });
  });
  it("walks the blocks with Tab and lets go after the last one", () => {
    const overlay = addBlock(addBlock(empty, { ...newText("A"), id: "a" }), { ...newText("B"), id: "b" });
    expect(neighbourBlock(overlay, null, true)).toBe("a");
    expect(neighbourBlock(overlay, "a", true)).toBe("b");
    expect(neighbourBlock(overlay, "b", true)).toBeNull();
    expect(neighbourBlock(overlay, "a", false)).toBeNull();
    expect(neighbourBlock(empty, null, true)).toBeNull();
  });
});
