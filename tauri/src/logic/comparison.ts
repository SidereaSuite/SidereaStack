// The numbers the window hands to the divider's layout in Rust (`split_layout`, `comparison_split.rs`): that layout takes the zoom as CSS pixels
// per image pixel and the image point in the middle of the area as a fraction of the image, while a view (`viewport.ts`) has device pixels per
// image pixel and the position of the image's corner. Where the divider stands, its limits and its steps are decided in Rust.
import type { Size, View } from "./viewport";

/** One arrow key press moves the divider by this fraction of the image width (`ComparisonSplit::KEY_STEP`; `split_moved` applies the limits). */
export const KEY_STEP = 0.01;

/** The magnification and the relative centre of a view, as `split_layout` and `split_keep_visible` take them. */
export function comparisonView(view: View, box: Size, image: Size, dpr: number): { magnification: number; centerX: number; centerY: number } {
  const magnification = view.scale / dpr;
  return {
    magnification,
    centerX: (box.w / 2 - view.x) / (image.w * magnification),
    centerY: (box.h / 2 - view.y) / (image.h * magnification),
  };
}

/** How far the picture of the left half is cut from the right of the area: everything right of the divider, never outside the area. */
export function clipRightInset(lineX: number, boxWidth: number): number {
  return Math.min(boxWidth, Math.max(0, boxWidth - lineX));
}
