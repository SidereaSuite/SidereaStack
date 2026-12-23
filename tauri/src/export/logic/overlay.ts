// What the overlay editor does to the overlay (Swift `ExportModel+Overlay`): add, move and remove blocks, set the border, insert a
// placeholder. Every function returns a new overlay; Rust validates and keeps it.

import type { Block, Border, Color, Overlay, Placement, TextContent } from "../types";

export const WHITE: Color = { red: 1, green: 1, blue: 1, alpha: 1 };
export const MARGIN_RANGE: readonly [number, number] = [-100, 100];
export const BORDER_RANGE: readonly [number, number] = [0, 50];
export const SIZE_RANGE: readonly [number, number] = [0.5, 20];
export const LOGO_SIZE_RANGE: readonly [number, number] = [1, 50];
export const SPACING_RANGE: readonly [number, number] = [0.8, 3];

export const clamp = (value: number, [low, high]: readonly [number, number]): number => Math.min(high, Math.max(low, value));

export const isText = (block: Block): block is Block & { content: { text: { _0: TextContent } } } => "text" in block.content;

function newId(): string {
  // Lower case, as Rust writes ids back.
  return crypto.randomUUID();
}

/** A text block with a first line, bottom left, white, 2.5 % of the picture's height. */
export function newText(text: string): Block {
  return {
    id: newId(),
    placement: { anchor: "bottomLeading", reference: "image", marginX: 2, marginY: 2, size: 2.5 },
    content: { text: { _0: { text, fontFamily: "IBM Plex Sans", fontStyle: "Regular", color: WHITE, lineSpacing: 1.2, alignment: "leading" } } },
  };
}

export const addBlock = (overlay: Overlay, block: Block): Overlay => ({ ...overlay, blocks: [...overlay.blocks, block] });
export const removeBlock = (overlay: Overlay, id: string): Overlay => ({ ...overlay, blocks: overlay.blocks.filter((block) => block.id !== id) });

/** The block one place up or down in the draw order (the later a block, the further on top). */
export function moveBlock(overlay: Overlay, id: string, delta: -1 | 1): Overlay {
  const index = overlay.blocks.findIndex((block) => block.id === id);
  const target = index + delta;
  if (index < 0 || target < 0 || target >= overlay.blocks.length) return overlay;
  const blocks = [...overlay.blocks];
  [blocks[index], blocks[target]] = [blocks[target], blocks[index]];
  return { ...overlay, blocks };
}

export const canMove = (overlay: Overlay, id: string, delta: -1 | 1): boolean => {
  const index = overlay.blocks.findIndex((block) => block.id === id);
  return index >= 0 && index + delta >= 0 && index + delta < overlay.blocks.length;
};

export const replaceBlock = (overlay: Overlay, block: Block): Overlay => ({ ...overlay, blocks: overlay.blocks.map((entry) => (entry.id === block.id ? block : entry)) });

export function withPlacement(block: Block, change: Partial<Placement>): Block {
  const placement = { ...block.placement, ...change };
  placement.marginX = clamp(placement.marginX, MARGIN_RANGE);
  placement.marginY = clamp(placement.marginY, MARGIN_RANGE);
  placement.size = clamp(placement.size, isText(block) ? SIZE_RANGE : LOGO_SIZE_RANGE);
  return { ...block, placement };
}

export function withText(block: Block, change: Partial<TextContent>): Block {
  if (!isText(block)) return block;
  const text = { ...block.content.text._0, ...change };
  text.lineSpacing = clamp(text.lineSpacing, SPACING_RANGE);
  return { ...block, content: { text: { _0: text } } };
}

/** The text with a placeholder inserted at the caret (or at the end). */
export function insertAt(text: string, token: string, caret: number | null): { text: string; caret: number } {
  const at = caret === null ? text.length : Math.min(text.length, Math.max(0, caret));
  return { text: text.slice(0, at) + token + text.slice(at), caret: at + token.length };
}

/** The border with the same width on every side, in % of the picture's height; none for zero. */
export function withBorder(overlay: Overlay, width: number, color?: Color): Overlay {
  const clamped = clamp(width, BORDER_RANGE);
  if (clamped <= 0) {
    const { border: _removed, ...rest } = overlay;
    return rest;
  }
  const border: Border = { color: color ?? overlay.border?.color ?? { red: 0, green: 0, blue: 0, alpha: 1 }, top: clamped, leading: clamped, bottom: clamped, trailing: clamped };
  return { ...overlay, border };
}

/** The "Anchor to" choice only matters with a border. */
export const hasBorder = (overlay: Overlay): boolean => overlay.border !== undefined && Math.max(overlay.border.top, overlay.border.leading, overlay.border.bottom, overlay.border.trailing) > 0;

export function colorHex(color: Color): string {
  const part = (value: number): string => Math.round(clamp(value, [0, 1]) * 255).toString(16).padStart(2, "0");
  return `#${part(color.red)}${part(color.green)}${part(color.blue)}`;
}
export function colorFromHex(hex: string, alpha: number): Color {
  const match = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex);
  if (!match) return { red: 1, green: 1, blue: 1, alpha };
  return { red: parseInt(match[1], 16) / 255, green: parseInt(match[2], 16) / 255, blue: parseInt(match[3], 16) / 255, alpha };
}

/** The tidy margin: rounded to 0.01 so repeated nudges leave no float noise, inside the range. */
const tidy = (value: number): number => clamp(Math.round(value * 100) / 100, MARGIN_RANGE);

/**
 * The placement moved on the picture by `right` and `down` (% of the picture's height): the anchor stays, a trailing or bottom anchor
 * measures its margin from the other side (Swift `OverlayPlacement.moved`).
 */
export function movedPlacement(placement: Placement, right: number, down: number): Placement {
  const trailing = placement.anchor === "topTrailing" || placement.anchor === "trailing" || placement.anchor === "bottomTrailing";
  const bottom = placement.anchor === "bottomLeading" || placement.anchor === "bottom" || placement.anchor === "bottomTrailing";
  return { ...placement, marginX: tidy(placement.marginX + (trailing ? -right : right)), marginY: tidy(placement.marginY + (bottom ? -down : down)) };
}

/** How far right and down of `then` the placement `now` puts the block (% of the picture's height); zero for another anchor or reference. */
export function screenOffset(now: Placement, then: Placement): { x: number; y: number } {
  if (now.anchor !== then.anchor || now.reference !== then.reference) return { x: 0, y: 0 };
  const trailing = now.anchor === "topTrailing" || now.anchor === "trailing" || now.anchor === "bottomTrailing";
  const bottom = now.anchor === "bottomLeading" || now.anchor === "bottom" || now.anchor === "bottomTrailing";
  const x = now.marginX - then.marginX;
  const y = now.marginY - then.marginY;
  return { x: trailing ? -x : x, y: bottom ? -y : y };
}

/** The block after or before the selected one in the draw order; null at the end (the focus then leaves the preview). */
export function neighbourBlock(overlay: Overlay, selected: string | null, forward: boolean): string | null {
  const ids = overlay.blocks.map((block) => block.id);
  if (ids.length === 0) return null;
  if (selected === null || !ids.includes(selected)) return forward ? ids[0] : ids[ids.length - 1];
  const next = ids.indexOf(selected) + (forward ? 1 : -1);
  return next >= 0 && next < ids.length ? ids[next] : null;
}
