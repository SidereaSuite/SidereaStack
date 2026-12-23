// The nights of a master's validity (SIDEREA-217): the package reads and writes `yyyy-MM-dd`, the dialog shows a date field.

import type { Validity } from "../types";

const NIGHT = /^\d{4}-\d{2}-\d{2}$/;

export const isNight = (text: string): boolean => {
  if (!NIGHT.test(text)) return false;
  const [year, month, day] = text.split("-").map(Number);
  const date = new Date(Date.UTC(year, month - 1, day));
  return date.getUTCFullYear() === year && date.getUTCMonth() === month - 1 && date.getUTCDate() === day;
};

/** What the dialog starts with: the stored nights, today (in `today`) where there is none and the limit is unlimited. */
export interface ValidityForm {
  from: string;
  until: string;
  fromUnlimited: boolean;
  untilUnlimited: boolean;
}

export function formOf(current: Validity, today: string): ValidityForm {
  return {
    from: current.from ?? today,
    until: current.until ?? today,
    fromUnlimited: current.from === null,
    untilUnlimited: current.until === null,
  };
}

export function validityOf(form: ValidityForm): Validity {
  return { from: form.fromUnlimited ? null : form.from, until: form.untilUnlimited ? null : form.until };
}

/** The start lies after the end. */
export function isReversed(form: ValidityForm): boolean {
  const chosen = validityOf(form);
  return chosen.from !== null && chosen.until !== null && chosen.from > chosen.until;
}

/** A field that holds no valid night cannot be saved. */
export function isSavable(form: ValidityForm): boolean {
  const chosen = validityOf(form);
  return [chosen.from, chosen.until].every((night) => night === null || isNight(night)) && !isReversed(form);
}

/** The day of today in the zone `timeZone` as a night text. */
export function todayIn(timeZone: string, now: Date = new Date()): string {
  try {
    return new Intl.DateTimeFormat("en-CA", { timeZone, year: "numeric", month: "2-digit", day: "2-digit" }).format(now);
  } catch {
    return now.toISOString().slice(0, 10);
  }
}
