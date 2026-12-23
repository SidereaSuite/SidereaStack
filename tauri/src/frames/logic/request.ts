// The table's question to Rust: which sessions and groups the sidebar chose, and the sort of the columns.

import type { FilterRequest, GroupId, SortKey, SortRequest, TableRequest } from "../types";

export const ALL_SESSIONS = "all";

export const emptyFilter = (): FilterRequest => ({ scopes: [], groups: [], tiles: [], only: null });
export const emptyRequest = (): TableRequest => ({ filter: emptyFilter(), sort: null });

/** A click on a session of the sidebar: it replaces the choice, Command-click adds it or takes it away. All Sessions clears the choice. */
export function pickSession(filter: FilterRequest, key: string, additive: boolean): FilterRequest {
  if (key === ALL_SESSIONS) return { ...filter, scopes: [], only: null };
  const chosen = filter.scopes.includes(key);
  if (additive) return { ...filter, only: null, scopes: chosen ? filter.scopes.filter((scope) => scope !== key) : [...filter.scopes, key] };
  return { ...filter, only: null, scopes: chosen && filter.scopes.length === 1 ? [] : [key] };
}

/** A click on a group of the sidebar, the same way. */
export function pickGroup(filter: FilterRequest, group: GroupId, additive: boolean): FilterRequest {
  const chosen = filter.groups.includes(group);
  if (additive) return { ...filter, only: null, groups: chosen ? filter.groups.filter((entry) => entry !== group) : [...filter.groups, group] };
  return { ...filter, only: null, groups: chosen && filter.groups.length === 1 ? [] : [group] };
}

/** "All Frames": nothing chosen. */
export const showAll = (): FilterRequest => emptyFilter();

/** Whether the sidebar shows anything chosen. */
export const isFiltered = (filter: FilterRequest): boolean => filter.scopes.length + filter.groups.length + filter.tiles.length > 0 || filter.only !== null;

/** A click on a column heading: the column becomes the sort, ascending; the same column again turns it around. */
export function toggleSort(current: SortRequest | null, key: SortKey): SortRequest {
  return current?.key === key ? { key, ascending: !current.ascending } : { key, ascending: true };
}

/** The `aria-sort` value of a heading. */
export function ariaSort(current: SortRequest | null, key: SortKey): "ascending" | "descending" | "none" {
  if (current?.key !== key) return "none";
  return current.ascending ? "ascending" : "descending";
}

/** Whether a sidebar entry is chosen. */
export const sessionChosen = (filter: FilterRequest, key: string): boolean => (key === ALL_SESSIONS ? filter.scopes.length === 0 : filter.scopes.includes(key));
export const groupChosen = (filter: FilterRequest, group: GroupId): boolean => filter.groups.includes(group);

/** The sessions of the filter that no longer exist are dropped (a merged or deleted session). */
export function pruneFilter(filter: FilterRequest, sessionKeys: readonly string[]): FilterRequest {
  const known = new Set(sessionKeys);
  const scopes = filter.scopes.filter((key) => known.has(key));
  return scopes.length === filter.scopes.length ? filter : { ...filter, scopes };
}

/** The same question: the table does not have to be asked again. */
export const sameRequest = (a: TableRequest, b: TableRequest): boolean => JSON.stringify(a) === JSON.stringify(b);
