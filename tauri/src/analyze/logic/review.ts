// What the Analyze step shows when it is opened for a review (Swift `AnalyzeModel.reviewFrames`): only the frames that were selected in the
// Frames step, with a button back to all of them.

import type { TableRequest } from "../types";

/** The question that shows only `urls`; an empty list shows everything. */
export function reviewRequest(request: TableRequest, urls: readonly string[]): TableRequest {
  return { ...request, only: urls.length > 0 ? [...urls] : null };
}

/** Whether the table is narrowed to a review. */
export const isReview = (request: TableRequest): boolean => request.only !== null;

/** The sort after a click on a heading: ascending first, the same column again turns it around. */
export function toggleSort(current: TableRequest["sort"], key: NonNullable<TableRequest["sort"]>["key"]): NonNullable<TableRequest["sort"]> {
  return current?.key === key ? { key, ascending: !current.ascending } : { key, ascending: true };
}
