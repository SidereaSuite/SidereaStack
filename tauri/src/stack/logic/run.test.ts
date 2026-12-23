import { describe, expect, it } from "vitest";
import { announcement, durationText, grownLog, needsDetails, stepFraction } from "./run";
import type { RunState } from "../types";

const state = (patch: Partial<RunState>): RunState => ({
  runId: 1, phase: "running", startedAt: 0, finishedAt: null, frameCount: 12, mastersOnly: false, overall: 0, currentStep: null, steps: [],
  logCount: 0, alignmentCount: 0, message: null, durationSeconds: null, results: [], builtMasters: [], warnings: [], logFile: null,
  rejectionMaps: [], projectFolder: null, ...patch,
});

describe("announcement", () => {
  it("speaks the start and the ends, never the progress in between", () => {
    expect(announcement(null, state({}))).toBe("Started with 12 frames");
    expect(announcement(state({}), state({ overall: 0.5 }))).toBeNull();
    expect(announcement(state({}), state({ phase: "done", durationSeconds: 187 }))).toBe("Done in 3:07");
    expect(announcement(state({}), state({ phase: "failed", message: "No disk" }))).toBe("Failed: No disk");
    expect(announcement(state({}), state({ phase: "cancelled" }))).toBe("Cancelled");
  });
  it("speaks a new run even when the phase looks the same", () => {
    expect(announcement(state({ runId: 1 }), state({ runId: 2 }))).toBe("Started with 12 frames");
  });
  it("does not speak the saving phase", () => {
    expect(announcement(state({}), state({ phase: "saving" }))).toBeNull();
  });
});

describe("durationText", () => {
  it("counts minutes, and hours when there are some", () => {
    expect(durationText(59.6)).toBe("1:00");
    expect(durationText(3723)).toBe("1:02:03");
    expect(durationText(-4)).toBe("0:00");
  });
});

describe("stepFraction", () => {
  it("is the share of frames a step has done, never above 1", () => {
    expect(stepFraction({ logName: "a", title: null, completed: 3, total: 12 })).toBe(0.25);
    expect(stepFraction({ logName: "a", title: null, completed: 14, total: 12 })).toBe(1);
    expect(stepFraction({ logName: "a", title: null, completed: 1, total: 0 })).toBe(0);
  });
});

describe("grownLog", () => {
  const line = (text: string) => ({ at: 0, text });
  it("appends the increment", () => {
    expect(grownLog([line("a")], [line("b"), line("c")], 3).map((l) => l.text)).toEqual(["a", "b", "c"]);
  });
  it("starts over when the log of a new run is shorter than the one held", () => {
    expect(grownLog([line("a"), line("b"), line("c")], [line("x")], 1).map((l) => l.text)).toEqual(["x"]);
  });
});

describe("needsDetails", () => {
  it("asks when lines, alignments or the run changed", () => {
    expect(needsDetails({ runId: 1, log: 2, alignments: 0 }, state({ logCount: 2 }))).toBe(false);
    expect(needsDetails({ runId: 1, log: 2, alignments: 0 }, state({ logCount: 3 }))).toBe(true);
    expect(needsDetails({ runId: 1, log: 2, alignments: 0 }, state({ logCount: 2, alignmentCount: 1 }))).toBe(true);
    expect(needsDetails({ runId: 1, log: 2, alignments: 0 }, state({ runId: 2, logCount: 2 }))).toBe(true);
  });
});
