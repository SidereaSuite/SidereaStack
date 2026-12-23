import { describe, expect, it } from "vitest";
import { SPEED, clampSpeed, nextFrame, playbackInterval, playbackTarget, preloadWindow, stepIndex, transportAction, type FrameRef, type KeyPress } from "./transport";

const frames = (...marks: string[]): FrameRef[] => marks.map((mark, index) => ({ url: `f${index}`, isExcluded: mark === "x" }));
const press = (key: string, extra: Partial<KeyPress> = {}): KeyPress => ({ key, repeat: false, shiftKey: false, ctrlKey: false, altKey: false, metaKey: false, ...extra });

describe("stepping through the frames", () => {
  it("moves forward and back by one", () => {
    expect(stepIndex(1, 1, 5, new Set())).toBe(2);
    expect(stepIndex(3, -1, 5, new Set())).toBe(2);
  });
  it("wraps around at both ends", () => {
    expect(stepIndex(4, 1, 5, new Set())).toBe(0);
    expect(stepIndex(0, -1, 5, new Set())).toBe(4);
  });
  it("passes over the skipped ones, also across the end", () => {
    expect(stepIndex(0, 1, 5, new Set([1, 2]))).toBe(3);
    expect(stepIndex(3, 1, 5, new Set([4, 0]))).toBe(1);
    expect(stepIndex(1, -1, 5, new Set([0, 4]))).toBe(3);
  });
  it("stays where it is when every other frame is skipped, and on an empty table", () => {
    expect(stepIndex(2, 1, 4, new Set([0, 1, 3]))).toBe(2);
    expect(stepIndex(0, 1, 0, new Set())).toBe(0);
  });
});

describe("the next frame of the table", () => {
  const table = frames("", "x", "", "x", "");
  it("is the neighbour in table order", () => {
    expect(nextFrame("f0", 1, table, false)).toBe("f1");
    expect(nextFrame("f0", -1, table, false)).toBe("f4");
  });
  it("leaves out the excluded frames while Skip excluded is on", () => {
    expect(nextFrame("f0", 1, table, true)).toBe("f2");
    expect(nextFrame("f4", 1, table, true)).toBe("f0");
    expect(nextFrame("f2", -1, table, true)).toBe("f0");
  });
  it("starts at the first frame going forward and at the last going back when nothing is shown or the frame is gone", () => {
    expect(nextFrame(null, 1, table, false)).toBe("f0");
    expect(nextFrame(null, -1, table, false)).toBe("f4");
    expect(nextFrame("gone", 1, table, false)).toBe("f0");
  });
  it("finds nothing in an empty table", () => {
    expect(nextFrame("f0", 1, [], false)).toBeNull();
  });
  it("steps off an excluded frame that is shown", () => {
    expect(nextFrame("f1", 1, table, true)).toBe("f2");
  });
});

describe("playback", () => {
  it("runs once per 1/speed seconds and keeps the speed within the slider's range", () => {
    expect(playbackInterval(4)).toBe(250);
    expect(playbackInterval(1)).toBe(1000);
    expect(clampSpeed(0)).toBe(SPEED.min);
    expect(clampSpeed(20)).toBe(SPEED.max);
    expect(clampSpeed(2.6)).toBe(3);
    expect(playbackInterval(100)).toBe(1000 / SPEED.max);
  });
  it("goes on to the next frame and wraps at the end", () => {
    const table = frames("", "", "");
    expect(playbackTarget("f0", table, false)).toBe("f1");
    expect(playbackTarget("f2", table, false)).toBe("f0");
  });
  it("skips the excluded frames when asked to", () => {
    expect(playbackTarget("f0", frames("", "x", ""), true)).toBe("f2");
  });
  it("stops when there is no other frame to show", () => {
    expect(playbackTarget("f0", frames(""), false)).toBeNull();
    expect(playbackTarget("f1", frames("x", "", "x"), true)).toBeNull();
    expect(playbackTarget("f0", [], false)).toBeNull();
  });
});

describe("the frames to have ready", () => {
  const table = frames("", "", "", "", "", "");
  it("lists the ones ahead in playback order, then the ones behind", () => {
    expect(preloadWindow("f2", table, false, 2, 1)).toEqual(["f3", "f4", "f1"]);
  });
  it("wraps around the end like playback does", () => {
    expect(preloadWindow("f4", table, false, 3, 1)).toEqual(["f5", "f0", "f1", "f3"]);
  });
  it("follows Skip excluded", () => {
    expect(preloadWindow("f0", frames("", "x", "", "x", ""), true, 2, 1)).toEqual(["f2", "f4"]);
  });
  it("never lists a frame twice or the shown one, even in a short table", () => {
    expect(preloadWindow("f0", frames("", ""), false, 8, 2)).toEqual(["f1"]);
    expect(preloadWindow("f0", frames(""), false, 8, 2)).toEqual([]);
    expect(preloadWindow("f0", [], false, 8, 2)).toEqual([]);
  });
});

describe("the single keys of the step", () => {
  it("steps with the arrow keys, also while one is held", () => {
    expect(transportAction(press("ArrowLeft"))).toBe("previous");
    expect(transportAction(press("ArrowRight"))).toBe("next");
    expect(transportAction(press("ArrowRight", { repeat: true }))).toBe("next");
  });
  it("plays and pauses with Space and excludes with X, once per press", () => {
    expect(transportAction(press(" "))).toBe("togglePlay");
    expect(transportAction(press("x"))).toBe("toggleExclude");
    expect(transportAction(press("X"))).toBe("toggleExclude");
    expect(transportAction(press(" ", { repeat: true }))).toBeNull();
    expect(transportAction(press("x", { repeat: true }))).toBeNull();
  });
  it("leaves a key with any modifier to the others (the loupe, the menu, the browser)", () => {
    for (const extra of [{ shiftKey: true }, { ctrlKey: true }, { altKey: true }, { metaKey: true }]) {
      expect(transportAction(press("ArrowLeft", extra))).toBeNull();
      expect(transportAction(press(" ", extra))).toBeNull();
      expect(transportAction(press("x", extra))).toBeNull();
    }
  });
  it("ignores every other key", () => {
    for (const key of ["ArrowUp", "ArrowDown", "a", "Enter", "Escape", "Tab"]) expect(transportAction(press(key))).toBeNull();
  });
});
