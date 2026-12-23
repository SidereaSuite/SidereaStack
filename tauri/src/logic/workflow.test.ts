import { describe, expect, it } from "vitest";
import { isDone, modulesInStep, nextStep, stepNumber, stepOfModule, stepShowsImageWindows, WORKFLOW_STEPS } from "./workflow";

const module = (id: string, workflowStep: string) => ({ id, workflowStep });

describe("the steps", () => {
  it("are the seven of the Swift app in its order", () => {
    expect(WORKFLOW_STEPS.map((step) => step.title)).toEqual(["Frames", "Analyze", "Stack", "Linear", "Stretch", "Finish", "Export"]);
    expect(stepNumber("frames")).toBe(1);
    expect(stepNumber("export")).toBe(7);
  });
  it("lead to the next one, and Export to none", () => {
    expect(nextStep("linear")).toBe("stretch");
    expect(nextStep("export")).toBeNull();
  });
});

describe("modulesInStep", () => {
  const modules = [
    module("builtin.invert", "stretch"),
    module("builtin.histogram-stretch", "stretch"),
    module("builtin.future-stretch", "stretch"),
    module("builtin.crop", "linear"),
    module("builtin.saturation", "finish"),
  ];
  it("lists the recommended order first and a module that is not listed after them", () => {
    expect(modulesInStep("stretch", modules).map((entry) => entry.id)).toEqual([
      "builtin.histogram-stretch",
      "builtin.invert",
      "builtin.future-stretch",
    ]);
  });
  it("has no modules in the steps without a module list", () => {
    expect(modulesInStep("export", modules)).toEqual([]);
    expect(modulesInStep("frames", modules)).toEqual([]);
  });
  it("puts a module by the step the table names, not the one its category says", () => {
    expect(stepOfModule(module("builtin.channel-shift", "finish"))).toBe("linear");
    expect(stepOfModule(module("builtin.unknown", "finish"))).toBe("finish");
    expect(stepOfModule(module("builtin.unknown", "nonsense"))).toBeNull();
  });
});

describe("stepShowsImageWindows", () => {
  it("is true for the processing steps, and for Frames, Analyze and Stack without a project", () => {
    for (const step of ["linear", "stretch", "finish"] as const) expect(stepShowsImageWindows(step, true)).toBe(true);
    for (const step of ["frames", "analyze", "stack"] as const) expect(stepShowsImageWindows(step, false)).toBe(true);
  });
  it("is false where a page of its own takes the place of the windows", () => {
    for (const step of ["frames", "analyze", "stack"] as const) expect(stepShowsImageWindows(step, true)).toBe(false);
    expect(stepShowsImageWindows("export", false)).toBe(false);
  });
});

describe("isDone", () => {
  const modules = [module("builtin.crop", "linear"), module("builtin.invert", "stretch")];
  it("checks off a processing step once one of its modules is in the history", () => {
    const progress = { appliedModuleIds: ["builtin.invert"], isExported: false };
    expect(isDone("stretch", progress, modules)).toBe(true);
    expect(isDone("linear", progress, modules)).toBe(false);
  });
  it("checks off Export when the image was exported and never the steps of the frames", () => {
    expect(isDone("export", { appliedModuleIds: [], isExported: true }, modules)).toBe(true);
    expect(isDone("stack", { appliedModuleIds: ["builtin.crop"], isExported: true }, modules)).toBe(false);
  });
});
