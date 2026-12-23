import { describe, expect, it } from "vitest";

// `Icon.vue` paints its root `<span class="icon">` with `background: currentColor` through an SVG mask. Vue gives a child
// component's root element the scope id of its parent too, so a parent's scoped `.icon` rule also matches that span: a
// `background: transparent` there makes every icon in the component invisible (the toolbar's window buttons were blank).
const sources = import.meta.glob<string>("./**/*.vue", { query: "?raw", import: "default", eager: true });

describe("icons inside other components", () => {
  it("are not matched by a scoped .icon rule of the component around them", () => {
    const offenders = Object.entries(sources)
      .filter(([path]) => !path.endsWith("/Icon.vue"))
      .filter(([, source]) => {
        const style = source.match(/<style scoped>([\s\S]*?)<\/style>/)?.[1] ?? "";
        return /<Icon[\s>]/.test(source) && /(^|[\s,}])\.icon(?![\w-])/m.test(style);
      })
      .map(([path]) => path);
    expect(offenders).toEqual([]);
  });
});
