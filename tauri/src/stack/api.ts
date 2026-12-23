// The bridge of the Stack step to Rust (`src-tauri/src/stack/commands.rs`). A command that fails rejects with a text.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { Adoption, Guard, MosaicDto, MosaicEdit, OverviewDto, QueueDto, Reading, RunDetails, RunState, SettingsEdit, StackSnapshot, TriedVariant, VariantEdit, VariantsDto, VariantTag } from "./types";

export const snapshot = (): Promise<StackSnapshot> => invoke("stack_snapshot");
export const overview = (): Promise<OverviewDto> => invoke("stack_overview");
export const mosaic = (): Promise<MosaicDto | null> => invoke("stack_mosaic");
export const edit = (change: SettingsEdit): Promise<void> => invoke("stack_edit", { edit: change });
export const editMosaic = (change: MosaicEdit): Promise<void> => invoke("stack_edit_mosaic", { edit: change });
export const solveTile = (tile: string): Promise<void> => invoke("stack_solve_tile", { tile });
export const start = (typedNames: Record<string, string>): Promise<number> => invoke("stack_start", { typedNames });
export const cancel = (): Promise<void> => invoke("stack_cancel");
export const runState = (): Promise<RunState> => invoke("stack_run_state");
export const runDetails = (logFrom: number): Promise<RunDetails> => invoke("stack_run_details", { logFrom });
export const saveRejectionMap = (index: number, path: string): Promise<void> => invoke("stack_save_rejection_map", { index, path });
export const clearCache = (): Promise<void> => invoke("stack_clear_cache");
export const variants = (): Promise<VariantsDto> => invoke("stack_variants");
export const editVariants = (change: VariantEdit): Promise<void> => invoke("stack_variants_edit", { edit: change });
export const tryVariant = (session: string, column: string): Promise<TriedVariant> => invoke("stack_try_variant", { session, column });
export const variantTag = (path: string): Promise<VariantTag | null> => invoke("stack_variant_tag", { path });
export const useVariant = (id: string): Promise<Adoption> => invoke("stack_use_variant", { id });
export const discardOtherVariants = (path: string): Promise<string[]> => invoke("stack_discard_other_variants", { path });
/** The result and the other results of its run for the same filter (the project's own first). */
export const resultsOfRun = (path: string): Promise<string[]> => invoke("stack_results_run", { path });
export const deleteResult = (path: string): Promise<void> => invoke("stack_results_delete", { path });
export const monitorSample = (): Promise<Reading> => invoke("stack_monitor_sample");
/** The person is back: the badge of a stack that ended in the background goes. */
export const attentionClear = (): Promise<void> => invoke("stack_attention_clear");
export const guard = (): Promise<Guard> => invoke("stack_guard");
export const stopForQuit = (): Promise<void> => invoke("stack_stop_for_quit");

export const queueState = (): Promise<QueueDto> => invoke("queue_state");
export const queueAdd = (folders: string[]): Promise<string[]> => invoke("queue_add", { folders });
export const queueAddOpenProject = (): Promise<string[]> => invoke("queue_add_open_project");
export const queueRemove = (id: string): Promise<void> => invoke("queue_remove", { id });
export const queueClearFinished = (): Promise<void> => invoke("queue_clear_finished");
export const queueStart = (): Promise<void> => invoke("queue_start");
export const queueStopAfterCurrent = (): Promise<void> => invoke("queue_stop_after_current");
export const queueCancelAll = (): Promise<void> => invoke("queue_cancel_all");
export const queueCancel = (id: string): Promise<void> => invoke("queue_cancel", { id });

/** The light events of the run (`stack-event`: the state without the log) and of the queue (`stack-queue-event`). */
export const onRunEvent = (handler: (state: RunState) => void): Promise<UnlistenFn> => listen<RunState>("stack-event", (event) => handler(event.payload));
export const onQueueEvent = (handler: (queue: QueueDto) => void): Promise<UnlistenFn> => listen<QueueDto>("stack-queue-event", (event) => handler(event.payload));
/** A tile's reference started or ended its solving (`stack-mosaic-changed`). */
export const onMosaicEvent = (handler: () => void): Promise<UnlistenFn> => listen("stack-mosaic-changed", () => handler());
