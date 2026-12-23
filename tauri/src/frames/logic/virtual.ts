// The rows of a long table that are drawn: only those in view and a few around them, so a project of 5,000 frames costs the same as one
// of 50.

export interface Window {
  /** The first row drawn and the one after the last. */
  start: number;
  end: number;
  /** The space above the first drawn row and below the last, in pixels (the scrollbar still spans the whole table). */
  before: number;
  after: number;
}

/** The rows to draw for a scroll position. `overscan` rows more than the view needs are drawn on each side. */
export function visibleWindow(count: number, rowHeight: number, scrollTop: number, viewHeight: number, overscan = 8): Window {
  if (count <= 0 || rowHeight <= 0) return { start: 0, end: 0, before: 0, after: 0 };
  const first = Math.floor(Math.max(0, scrollTop) / rowHeight);
  const last = Math.ceil((Math.max(0, scrollTop) + Math.max(0, viewHeight)) / rowHeight);
  const start = Math.min(count, Math.max(0, first - overscan));
  const end = Math.min(count, Math.max(start, last + overscan));
  return { start, end, before: start * rowHeight, after: (count - end) * rowHeight };
}

/** The scroll position that brings row `index` fully into view, or the current one when it already is. */
export function scrollToReveal(index: number, rowHeight: number, scrollTop: number, viewHeight: number): number {
  const top = index * rowHeight;
  if (top < scrollTop) return top;
  if (top + rowHeight > scrollTop + viewHeight) return top + rowHeight - viewHeight;
  return scrollTop;
}

/** The pages of `pageSize` rows that a window needs and the cache does not hold yet. */
export function missingPages(start: number, end: number, pageSize: number, held: (page: number) => boolean): number[] {
  if (end <= start) return [];
  const pages: number[] = [];
  for (let page = Math.floor(start / pageSize); page <= Math.floor((end - 1) / pageSize); page++) if (!held(page)) pages.push(page);
  return pages;
}
