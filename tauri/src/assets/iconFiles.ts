// The URLs of the SVG icons (copied once from the Swift asset catalogs; these files are now the source). Vite inlines small files as data URLs,
// which the content security policy allows for images (`img-src data:`).

const single = import.meta.glob<string>("./icons/*.svg", { query: "?url", import: "default", eager: true });
const parts = import.meta.glob<string>("./module-icons/*.svg", { query: "?url", import: "default", eager: true });

const byName = (files: Record<string, string>): Map<string, string> =>
  new Map(Object.entries(files).map(([path, url]) => [path.replace(/^.*\//, "").replace(/\.svg$/, ""), url]));

const singleIcons = byName(single);
const partIcons = byName(parts);

/** The URL of a single-colour icon (`open`, `undo`, `invert`). */
export const iconUrl = (name: string): string | undefined => singleIcons.get(name);

/** The URL of one part of a coloured module icon (`channels.r`). */
export const iconPartUrl = (name: string, part: string): string | undefined => partIcons.get(`${name}.${part}`);

export const iconNames = (): string[] => [...singleIcons.keys()];
export const iconPartNames = (): string[] => [...partIcons.keys()];
