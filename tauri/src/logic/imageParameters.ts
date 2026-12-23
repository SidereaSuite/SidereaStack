// Image parameters (Recombine Stars, Luminance Combine): a module that combines the open image with another open image. The rules are
// those of the Swift app (`ParameterControl` `.image`, `Workspace.resetParameters`, `Workspace.isOffered`): the choice lists the other
// open images in the order they were opened, a fresh module starts on the first of them, a window that closed leaves the choice empty
// and the module then refuses with its own message. Rust finds the pixels of the chosen window (`Documents::resolving_images`).

import { needsOtherImage, type ImageReference, type ModuleInfo, type ParameterDescriptor, type ParameterValues } from "./parameters";

/** One open image window as an image parameter sees it. */
export interface ImageWindow {
  id: string;
  /** How the window is named (the file name or the title of an image without a file). */
  title: string;
  /** The file the image comes from, empty for an image without one. */
  path: string;
}

/** The window of each image parameter by parameter id, as the inspector's menu chose it. Rust takes it before name and file. */
export type ImageChoices = Record<string, string>;

export const imageParametersOf = (module: ModuleInfo): ParameterDescriptor[] => module.parameters.filter((descriptor) => descriptor.kind.type === "image");

/** The tool panel offers a module that combines two images only while another image is open (Swift: `Workspace.isOffered`). */
export const isOffered = (module: ModuleInfo, windowCount: number): boolean => windowCount > 1 || !needsOtherImage(module);

/** The images an image parameter can point at: every open window but the active one (an image is not combined with itself), in the
 * order the windows were opened. */
export const otherImages = (windows: readonly ImageWindow[], activeId: string | null): ImageWindow[] => windows.filter((window) => window.id !== activeId);

/** What a step stores of the chosen window: its name and file, never its pixels (Rust: `ImageReference`). */
export const referenceTo = (window: ImageWindow): ImageReference => (window.path ? { title: window.title, path: window.path } : { title: window.title });

/** The window an image parameter shows as chosen: the one still open and not the active one; otherwise none. */
export const chosenWindow = (choices: ImageChoices, parameterId: string, others: readonly ImageWindow[]): string => {
  const id = choices[parameterId];
  return id !== undefined && others.some((window) => window.id === id) ? id : "";
};

/** `values` and the choices of a module that starts: every image parameter is on the first other image, so a module that combines two
 * images works at once (Swift: `resetParameters`). Without another image the parameters keep their default (no image). */
export function withDefaultImages(
  module: ModuleInfo,
  values: ParameterValues,
  others: readonly ImageWindow[],
): { values: ParameterValues; choices: ImageChoices } {
  const first = others[0];
  const choices: ImageChoices = {};
  if (!first) return { values, choices };
  const result = { ...values };
  for (const descriptor of imageParametersOf(module)) {
    result[descriptor.id] = { image: referenceTo(first) };
    choices[descriptor.id] = first.id;
  }
  return { values: result, choices };
}

/** The choices of the image parameters that point at a window which is still one of the `others`: what Rust gets next to the values. */
export function openChoices(choices: ImageChoices, others: readonly ImageWindow[]): ImageChoices {
  return Object.fromEntries(Object.entries(choices).filter(([, id]) => others.some((window) => window.id === id)));
}
