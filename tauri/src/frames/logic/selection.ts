// What a click and an arrow key do to the selection of the frame table (the behaviour of a macOS `Table` with multiple selection): a plain
// click selects one row, Command (Control on Windows and Linux) toggles one, Shift extends from the anchor, and the arrow keys move.

export interface Selection {
  /** The selected frames, by url. */
  urls: ReadonlySet<string>;
  /** The row a Shift range starts from: the one that was clicked last without Shift. */
  anchor: number | null;
  /** The row the keyboard is on. */
  focus: number | null;
}

export const NO_SELECTION: Selection = { urls: new Set(), anchor: null, focus: null };

export interface Modifiers {
  /** Command on the Mac, Control elsewhere. */
  toggle: boolean;
  shift: boolean;
}

/** The selection after a click on row `index` of `all` (the urls of the table in its order). */
export function click(selection: Selection, index: number, all: readonly string[], modifiers: Modifiers): Selection {
  const url = all[index];
  if (url === undefined) return selection;
  if (modifiers.shift && selection.anchor !== null) {
    const from = Math.min(selection.anchor, index);
    const to = Math.max(selection.anchor, index);
    const range = new Set(all.slice(from, to + 1));
    // Command and Shift together add the range to what is selected.
    const urls = modifiers.toggle ? new Set([...selection.urls, ...range]) : range;
    return { urls, anchor: selection.anchor, focus: index };
  }
  if (modifiers.toggle) {
    const urls = new Set(selection.urls);
    if (!urls.delete(url)) urls.add(url);
    return { urls, anchor: index, focus: index };
  }
  return { urls: new Set([url]), anchor: index, focus: index };
}

/** The selection after a right click: the row keeps the selection when it is in it, else it becomes the selection. */
export function contextClick(selection: Selection, index: number, all: readonly string[]): Selection {
  const url = all[index];
  if (url === undefined || selection.urls.has(url)) return selection;
  return { urls: new Set([url]), anchor: index, focus: index };
}

/** The selection after an arrow key (`delta` rows up or down; `extend` is Shift); `Home` and `End` pass a large delta. */
export function move(selection: Selection, delta: number, all: readonly string[], extend: boolean): Selection {
  if (all.length === 0) return selection;
  const from = selection.focus ?? (delta > 0 ? -1 : all.length);
  const target = Math.min(all.length - 1, Math.max(0, from + delta));
  if (extend && selection.anchor !== null) return click(selection, target, all, { toggle: false, shift: true });
  return click(selection, target, all, { toggle: false, shift: false });
}

export function selectAll(all: readonly string[]): Selection {
  return { urls: new Set(all), anchor: all.length > 0 ? 0 : null, focus: all.length > 0 ? all.length - 1 : null };
}

/** The selection with only the frames the table still shows (a frame another filter hides is no longer selected). */
export function prune(selection: Selection, all: readonly string[]): Selection {
  const shown = new Set(all);
  const kept = [...selection.urls].filter((url) => shown.has(url));
  if (kept.length === selection.urls.size) return selection;
  return { urls: new Set(kept), anchor: null, focus: null };
}

/** The urls to act on in table order: the selection as the person sees it. */
export function ordered(selection: Selection, all: readonly string[]): string[] {
  return all.filter((url) => selection.urls.has(url));
}
