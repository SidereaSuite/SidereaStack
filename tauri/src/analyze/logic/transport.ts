// The transport of the Analyze step (SIDEREA-270; Swift: `FrameReview.step`, `FrameTable.step`, `AnalyzeModel.step` and `analyzeKeys`): stepping
// through the table, the speed of playback, which frames to have ready, and which key does what. Pure, so every rule is tested without a window.

export interface FrameRef {
  url: string;
  isExcluded: boolean;
}

/** Frames per second the speed slider offers (Swift: `AnalyzeModel.speedRange`, 3 to start with). */
export const SPEED = { min: 1, max: 8, initial: 3 } as const;

export const clampSpeed = (fps: number): number => Math.min(SPEED.max, Math.max(SPEED.min, Math.round(fps)));

/** Milliseconds between two frames of a playback. */
export const playbackInterval = (fps: number): number => 1000 / clampSpeed(fps);

/** The index after (`delta` 1) or before (−1) `from`, wrapping around and passing over the indices in `skipping`; `from` itself when every other one is skipped. */
export function stepIndex(from: number, delta: number, count: number, skipping: ReadonlySet<number>): number {
  if (count <= 0) return from;
  let candidate = from;
  for (let tries = 0; tries < count; tries++) {
    candidate = (((candidate + delta) % count) + count) % count;
    if (!skipping.has(candidate)) return candidate;
  }
  return from;
}

/**
 * The frame after or before `current` in the table, wrapping around; with `skipExcluded` the excluded frames are passed over. Nothing shown
 * (or a frame the table no longer has) starts at the first frame going forward and at the last going back. Null for an empty table.
 */
export function nextFrame(current: string | null, delta: number, frames: readonly FrameRef[], skipExcluded: boolean): string | null {
  if (frames.length === 0) return null;
  const index = current === null ? -1 : frames.findIndex((frame) => frame.url === current);
  if (index < 0) return (delta >= 0 ? frames[0] : frames[frames.length - 1])?.url ?? null;
  const skipping = new Set(skipExcluded ? frames.flatMap((frame, at) => (frame.isExcluded ? [at] : [])) : []);
  return frames[stepIndex(index, delta, frames.length, skipping)]?.url ?? null;
}

/** The frame a playback shows next, or null when there is none to move to (one frame, or all the others excluded): the playback ends. */
export function playbackTarget(current: string | null, frames: readonly FrameRef[], skipExcluded: boolean): string | null {
  const next = nextFrame(current, 1, frames, skipExcluded);
  return next === current ? null : next;
}

/** The frames to have ready around the shown one, nearest first: `ahead` in playback order, then `behind` the other way; never the shown frame, never one twice. */
export function preloadWindow(current: string, frames: readonly FrameRef[], skipExcluded: boolean, ahead: number, behind: number): string[] {
  const wanted: string[] = [];
  const walk = (delta: number, count: number): void => {
    let at: string | null = current;
    for (let taken = 0; taken < count; taken++) {
      at = nextFrame(at, delta, frames, skipExcluded);
      if (at === null || at === current || wanted.includes(at)) return;
      wanted.push(at);
    }
  };
  walk(1, ahead);
  walk(-1, behind);
  return wanted;
}

export type TransportAction = "previous" | "next" | "togglePlay" | "toggleExclude";

/** The part of a key event the transport reads. */
export interface KeyPress {
  key: string;
  repeat: boolean;
  shiftKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  metaKey: boolean;
}

/**
 * What a key does in the Analyze step (Swift: `analyzeKeys`): ← and → step, also while held; Space plays and pauses and X excludes the shown
 * frame or takes it back, once per press. A key with any modifier belongs to the loupe, the menu or the system. The caller offers this only
 * where the table or the image has the focus, so a field, the speed slider or a pop-up keeps its keys.
 */
export function transportAction(press: KeyPress): TransportAction | null {
  if (press.shiftKey || press.ctrlKey || press.altKey || press.metaKey) return null;
  if (press.key === "ArrowLeft") return "previous";
  if (press.key === "ArrowRight") return "next";
  if (press.repeat) return null;
  if (press.key === " ") return "togglePlay";
  if (press.key.toLowerCase() === "x") return "toggleExclude";
  return null;
}
