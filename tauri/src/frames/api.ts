// The bridge of the Frames step to Rust (`src-tauri/src/frames/commands.rs`): one function per command. A command that fails rejects
// with a text. The pictures come as raw bytes (a few 32-bit numbers, then RGBA), never as JSON.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  ClearSummary,
  Edited,
  FrameMenu,
  FrameRow,
  FramesEvent,
  FramesSnapshot,
  Library,
  LoupePicture,
  LoupeRequest,
  MastersList,
  Matrix,
  Picture,
  SessionNodeMenu,
  Sessions,
  TableAnswer,
  TableRequest,
  Transfer,
  Validity,
  EditAction,
} from "./types";

export const snapshot = (): Promise<FramesSnapshot> => invoke("frames_snapshot");
export const table = (request: TableRequest): Promise<TableAnswer> => invoke("frames_table", { request });
export const rows = (request: TableRequest, start: number, end: number): Promise<FrameRow[]> => invoke("frames_rows", { request, start, end });
export const urls = (request: TableRequest): Promise<string[]> => invoke("frames_urls", { request });
export const menu = (urls: string[], request: TableRequest): Promise<FrameMenu> => invoke("frames_menu", { urls, request });
export const sessionMenu = (key: string): Promise<SessionNodeMenu | null> => invoke("frames_session_menu", { key });
export const edit = (action: EditAction): Promise<Edited> => invoke("frames_edit", { action });
export const undo = (): Promise<FramesSnapshot> => invoke("frames_undo");
export const redo = (): Promise<FramesSnapshot> => invoke("frames_redo");
export const save = (): Promise<FramesSnapshot> => invoke("frames_save");
export const add = (paths: string[]): Promise<void> => invoke("frames_add", { paths });
export const cancelImport = (): Promise<void> => invoke("frames_cancel_import");
export const locate = (folder: string): Promise<FramesSnapshot> => invoke("frames_locate", { folder });

export const matrix = (): Promise<Matrix> => invoke("frames_matrix");
export const sessions = (wanted: string | null): Promise<Sessions> => invoke("frames_sessions", { wanted });
export const sessionAction = (index: number): Promise<Edited> => invoke("frames_session_action", { index });

export const library = (): Promise<Library> => invoke("frames_library");
export const projectMasters = (): Promise<MastersList> => invoke("frames_project_masters");
export const renameMaster = (id: string, name: string): Promise<void> => invoke("frames_rename_master", { id, name });
export const masterValidity = (id: string, project: boolean, validity: Validity | null): Promise<void> =>
  invoke("frames_master_validity", { id, project, validity });
export const importMasters = (paths: string[]): Promise<string[]> => invoke("frames_import_masters", { paths });
export const removeMaster = (id: string, project: boolean): Promise<FramesSnapshot> => invoke("frames_remove_master", { id, project });
export const removeLibrary = (): Promise<number> => invoke("frames_remove_library");
export const masterToLibrary = (id: string, moving: boolean): Promise<FramesSnapshot> => invoke("frames_master_to_library", { id, moving });
export const changeLibraryFolder = (folder: string | null, transfer: Transfer): Promise<void> =>
  invoke("frames_change_library_folder", { folder, transfer });

/** Shows the files in Finder, Explorer or Files. */
export const reveal = (paths: string[]): Promise<void> => invoke("frames_reveal", { paths });
/** The header cards of one frame's file. */
export const frameHeader = (path: string): Promise<{ name: string; format: string; cards: { keyword: string; value: string; comment: string }[] }> => invoke("frames_header", { path });

export const folderHoldsLibrary = (folder: string): Promise<boolean> => invoke("frames_folder_holds_library", { folder });

const words = (bytes: ArrayBuffer, count: number): number[] => Array.from(new Uint32Array(bytes.slice(0, count * 4)));

/** The preview of a frame: width and height of the picture and of the frame, then RGBA. */
export async function preview(url: string, autoStretch: boolean): Promise<Picture> {
  const bytes = await invoke<ArrayBuffer>("frames_preview", { url, autoStretch });
  const [width, height, frameWidth, frameHeight] = words(bytes, 4);
  return { width, height, frameWidth, frameHeight, rgba: new Uint8ClampedArray(bytes.slice(16)) };
}
export const prefetch = (urls: string[]): Promise<void> => invoke("frames_prefetch", { urls });

/** The loupe crop at a spot of the frame. */
export async function loupe(request: LoupeRequest): Promise<LoupePicture> {
  const bytes = await invoke<ArrayBuffer>("frames_loupe", { request });
  const [width, height, x, y, regionWidth, regionHeight, frameWidth, frameHeight] = words(bytes, 8);
  return { width, height, region: { x, y, width: regionWidth, height: regionHeight }, frameWidth, frameHeight, rgba: new Uint8ClampedArray(bytes.slice(32)) };
}
export const closeLoupe = (): Promise<void> => invoke("frames_close_loupe");

/** Tells the window what the import and the project do on their own; returns the function that stops listening. */
export const onEvent = (handler: (event: FramesEvent) => void): Promise<UnlistenFn> => listen<FramesEvent>("frames-event", (event) => handler(event.payload));

/** What Clear Project would take out, for its question. */
export const clearSummary = (): Promise<ClearSummary> => invoke("frames_clear_summary");
/** Empties the open project for a fresh start (frames, masters of the project, cache); the project is saved. */
export const clearProject = (): Promise<FramesSnapshot> => invoke("frames_clear_project");
/** Opens the project's `logs` folder in Finder, Explorer or Files. */
export const showLogs = (): Promise<void> => invoke("frames_show_logs");
