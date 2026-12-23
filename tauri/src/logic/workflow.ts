// The seven workflow steps and which module belongs to which (Swift: `WorkflowStep` and `Workflow` in SidereaSession/Workflow.swift).
// The order is a recommendation: every step can be opened at any time. A module that is not listed here follows at the end of the step
// its own `workflowStep` names (Rust: `ProcessingModule::workflow_step`), so adding a module needs no entry here and no UI code.

import { msg, t, type MessageKey } from "../i18n";

export type WorkflowStepId = "frames" | "analyze" | "stack" | "linear" | "stretch" | "finish" | "export";

export const WORKFLOW_STEPS: readonly { id: WorkflowStepId; title: MessageKey }[] = [
  { id: "frames", title: msg("Frames") },
  { id: "analyze", title: msg("Analyze") },
  { id: "stack", title: msg("Stack") },
  { id: "linear", title: msg("Linear") },
  { id: "stretch", title: msg("Stretch") },
  { id: "finish", title: msg("Finish") },
  { id: "export", title: msg("Export") },
];

/** The steps that list processing modules. */
export const isProcessing = (step: WorkflowStepId): boolean => step === "linear" || step === "stretch" || step === "finish";

/** Whether the image windows are on screen in a step: with a project, Frames, Analyze and Stack are pages of their own, and so is Export (`App.vue`). */
export const stepShowsImageWindows = (step: WorkflowStepId, hasProject: boolean): boolean =>
  step === "export" ? false : hasProject ? isProcessing(step) : true;

/** 1 for Frames ... 7 for Export, as shown in the step bar. */
export const stepNumber = (step: WorkflowStepId): number => WORKFLOW_STEPS.findIndex((entry) => entry.id === step) + 1;

export const stepTitle = (step: WorkflowStepId): string => {
  const entry = WORKFLOW_STEPS.find((candidate) => candidate.id === step);
  return entry ? t(entry.title) : step;
};

/** The step after this one, `null` for Export. */
export function nextStep(step: WorkflowStepId): WorkflowStepId | null {
  const index = WORKFLOW_STEPS.findIndex((entry) => entry.id === step);
  return WORKFLOW_STEPS[index + 1]?.id ?? null;
}

/** The recommended order of the built-in modules per step, by module id. */
export const RECOMMENDED_ORDER: Partial<Record<WorkflowStepId, readonly string[]>> = {
  linear: [
    "builtin.debayer", "builtin.crop", "builtin.rotate", "builtin.resample", "builtin.channel-shift", "builtin.gradient-removal",
    "builtin.background-neutralization", "builtin.color-calibration", "builtin.deconvolution",
  ],
  stretch: ["builtin.histogram-stretch", "builtin.arcsinh-stretch", "builtin.curves", "builtin.invert"],
  finish: [
    "builtin.luminance-combine", "builtin.saturation", "builtin.green-removal", "builtin.noise-reduction", "builtin.unsharp-mask",
    "builtin.star-reduction", "builtin.remove-stars", "builtin.star-recombine",
  ],
};

/** What the workflow needs to know of a module (a part of `ModuleInfo`). */
export interface WorkflowModule {
  id: string;
  workflowStep: string;
}

/** The step of a module: the table first, then the step the module itself names. */
export function stepOfModule(module: WorkflowModule): WorkflowStepId | null {
  for (const [step, ids] of Object.entries(RECOMMENDED_ORDER)) if (ids?.includes(module.id)) return step as WorkflowStepId;
  return WORKFLOW_STEPS.find((entry) => entry.id === module.workflowStep)?.id ?? null;
}

/** The modules of a step in the recommended order: the listed ones first, then the others in registry order. Empty for the steps
 * without modules. */
export function modulesInStep<T extends WorkflowModule>(step: WorkflowStepId, modules: readonly T[]): T[] {
  if (!isProcessing(step)) return [];
  const listed = RECOMMENDED_ORDER[step] ?? [];
  const first = listed.flatMap((id) => modules.filter((module) => module.id === id));
  const rest = modules.filter((module) => !listed.includes(module.id) && stepOfModule(module) === step);
  return [...first, ...rest];
}

/** What the step bar checks off. The steps Frames, Analyze and Stack have no panel in this app yet, so they are never done. */
export interface WorkflowProgress {
  /** The ids of the modules applied to the open image, in history order. */
  appliedModuleIds: readonly string[];
  /** The open image was exported since its last change. */
  isExported: boolean;
}

export function isDone(step: WorkflowStepId, progress: WorkflowProgress, modules: readonly WorkflowModule[]): boolean {
  switch (step) {
    case "frames":
    case "analyze":
    case "stack":
      return false;
    case "export":
      return progress.isExported;
    default:
      return progress.appliedModuleIds.some((id) => {
        const module = modules.find((candidate) => candidate.id === id);
        return module !== undefined && stepOfModule(module) === step;
      });
  }
}
