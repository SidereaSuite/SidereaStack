// The language of the window (SIDEREA-252): the catalogs of `../locales/{en,de}.json`, `t()` for the texts and the choice of the language.
//
// The catalogs are the String Catalog of the Swift app, taken over once from it: a key is the English text (or a symbolic
// key such as `files.menu.session`) exactly as in the Swift app, so `t("Open Image…")` is `Text("Open Image…")`. A value is a text, or a plural
// `{ plural, one, other }`; its arguments are the numbered placeholders `{1}`, `{2}`, ... (the position of the argument, so a translation may
// reorder them) and a literal brace is `{{` or `}}`. A key that does not exist fails the build (`MessageKey`); one that has no German text
// shows in English.
//
// The core's texts (module names, labels, messages) are translated in Rust (`stack_core::l10n`); the window shows them as they come. The
// language of both sides is one: the window tells Rust the language of the system (`api.setSystemLanguage`), Rust follows the setting.

import { ref } from "vue";
import de from "../locales/de.json";
import en from "../locales/en.json";

export const LANGUAGES = [
  { code: "en", name: "English" },
  { code: "de", name: "Deutsch" },
] as const;

export type Language = (typeof LANGUAGES)[number]["code"];
export type MessageKey = keyof typeof en;
/** An argument of a text: a string is shown as it is, a whole number without a thousands separator. A number with decimals goes through `decimalText`. */
export type Arg = string | number;

type Message = string | { plural: number; one: string; other: string };
type Messages = Record<string, Message>;

const catalogs: Record<Language, Messages> = { en: en as Messages, de: de as Messages };

/** The messages of a language as the app reads them (for the checks of the files). */
export const messagesOf = (language: Language): Messages => catalogs[language];

export const isLanguage = (value: unknown): value is Language => LANGUAGES.some((l) => l.code === value);

/** The first language of a list of preferences (`navigator.languages`: "de-DE", "fr", ...) that the app has; English when none is. This is
 * what "System" in the settings means, and the rule `Language::from_preferences` of Rust follows. */
export function pickLanguage(preferred: readonly string[]): Language {
  for (const tag of preferred) {
    const primary = tag.toLowerCase().split(/[-_]/)[0];
    const found = LANGUAGES.find((l) => l.code === primary);
    if (found) return found.code;
  }
  return "en";
}

/** The language of the system as the web view reports it. */
export const systemLanguage = (): Language => pickLanguage(typeof navigator === "undefined" ? [] : (navigator.languages ?? [navigator.language]));

/** The language the window shows now; every text that reads it through `t()` follows when it changes. */
export const language = ref<Language>("en");

/** Takes a language for the window and its `lang` attribute. The settings decide which (`resolveLanguage`). */
export function setLanguage(next: Language): void {
  language.value = next;
  if (typeof document !== "undefined") document.documentElement.lang = next;
}

/** The language a setting stands for: `system` is the one of the system, the others are themselves. */
export const resolveLanguage = (setting: "system" | Language): Language => (setting === "system" ? systemLanguage() : setting);

const SETTING_KEY = "siderea-stack-next.language";

/** Takes the language the last run chose before the first paint, so the window does not start in English and then switch. The setting itself
 * is Rust's (`settings.json`); this is only its copy, kept the way the appearance and the text size are. */
export function startLanguage(): void {
  let stored: string | null = null;
  try {
    stored = localStorage.getItem(SETTING_KEY);
  } catch {
    // No storage (a test, a browser that refuses it): the system language is used.
  }
  setLanguage(resolveLanguage(stored === "en" || stored === "de" ? stored : "system"));
}

/** Keeps the setting for the next start (`startLanguage`). */
export function rememberLanguageSetting(setting: "system" | Language): void {
  try {
    localStorage.setItem(SETTING_KEY, setting);
  } catch {
    // No storage: the next start follows the system until Rust has answered.
  }
}

/** Fills `{1}`, `{2}`, ... of a template; `{{` and `}}` are braces, a placeholder without an argument stays. */
export function fill(template: string, args: readonly Arg[]): string {
  return template.replace(/\{\{|\}\}|\{(\d+)\}/g, (whole, position?: string) => {
    if (whole === "{{") return "{";
    if (whole === "}}") return "}";
    const arg = args[Number(position) - 1];
    return arg === undefined ? whole : String(arg);
  });
}

/** The text of a message in a language: English where the language has no entry, the key itself where nothing has. */
export function textIn(lang: Language, key: string, args: readonly Arg[] = []): string {
  const message = catalogs[lang][key] ?? catalogs.en[key];
  if (message === undefined) return key;
  if (typeof message === "string") return fill(message, args);
  const count = Number(args[message.plural - 1]);
  return fill(new Intl.PluralRules(lang).select(count) === "one" ? message.one : message.other, args);
}

/** A number with `decimals` decimals in the way of a language: `1.5` in English, `1,5` in German (Swift: `formatted(.number.precision(...))`
 * where the number is shown to a person; what is written to a file, a log or a cache key never goes through this). */
export function decimalIn(lang: Language, value: number, decimals: number): string {
  const text = value.toFixed(decimals);
  return lang === "de" ? text.replace(".", ",") : text;
}

/** `decimalIn` in the language of the window. */
export const decimalText = (value: number, decimals: number): string => decimalIn(language.value, value, decimals);

/** The text of a key in the language of the window, with its arguments (Swift: `Text("…")` and `String(format:)`). */
export const t = (key: MessageKey, ...args: Arg[]): string => textIn(language.value, key, args);

/** The text of a key the backend sends (`tr_key` in Rust): a key the catalog does not have, or a value that is no key at all, stays as it is. */
export const translate = (key: string): string => textIn(language.value, key);

/** The name of the app as the title bar and the app menu show it: a name is not translated, it is a value of the texts that carry it. */
export const APP_NAME = "Siderea Stack";

/** Marks a key that is used later (in a table, a command, a menu): `t(key)` follows, and the check of the catalogs sees the literal. */
export const msg = (key: MessageKey): MessageKey => key;
