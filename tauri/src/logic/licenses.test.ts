import { describe, expect, it } from "vitest";
import aboutToml from "../../../about.toml?raw";
import denyToml from "../../../deny.toml?raw";
import list from "../assets/third-party-licenses.json";
import { loadLicenses } from "./about";

/** The quoted entries of the array `key = [ ... ]` in a TOML file (the lists of licences, one per line). */
function arrayOf(toml: string, key: string): string[] {
  const body = new RegExp(`^${key} = \\[([^\\]]*)\\]`, "m").exec(toml)?.[1] ?? "";
  return [...body.matchAll(/"([^"]+)"/g)].map((m) => m[1]!);
}

/** Whether an SPDX expression ("MIT", "MIT OR Apache-2.0", "A AND B", "A WITH exception") is satisfied by the allowed identifiers. */
function isAllowed(expression: string, allowed: string[]): boolean {
  const tokens = expression.match(/\(|\)|[^\s()]+/g) ?? [];
  let pos = 0;
  const or = (): boolean => {
    let ok = and();
    while (tokens[pos] === "OR") {
      pos += 1;
      ok = and() || ok;
    }
    return ok;
  };
  const and = (): boolean => {
    let ok = term();
    while (tokens[pos] === "AND") {
      pos += 1;
      ok = term() && ok;
    }
    return ok;
  };
  const term = (): boolean => {
    const token = tokens[pos++];
    if (token === undefined) return false;
    if (token === "(") {
      const ok = or();
      if (tokens[pos] === ")") pos += 1;
      return ok;
    }
    if (tokens[pos] === "WITH") pos += 2;
    return allowed.includes(token.replace(/\+$/, ""));
  };
  return or() && pos === tokens.length;
}

/** Added by hand in `scripts/gen-licenses.mjs`: not Cargo or npm dependencies, so deny.toml does not know them. LGPL 2.1 combines with the GPL 3.0 (LibRaw is used unmodified);
 * the Open Font License covers the fonts embedded in the report. */
const BY_HAND = ["LGPL-2.1-only", "OFL-1.1"];

describe("the list of third-party licences", () => {
  const allowed = arrayOf(denyToml, "allow");

  it("reads the allow list of deny.toml, which about.toml repeats entry for entry", () => {
    expect(allowed).toContain("MIT");
    expect(arrayOf(aboutToml, "accepted")).toEqual(allowed);
  });

  it("holds only licences that deny.toml allows, besides the two added by hand", () => {
    const refused = list.sections.filter((s) => !BY_HAND.includes(s.license) && !isAllowed(s.license, allowed)).map((s) => s.license);
    expect(refused).toEqual([]);
  });

  it("names LibRaw under the LGPL 2.1 and IBM Plex Sans under the OFL, each with its licence text", () => {
    const sectionOf = (name: string) => list.sections.find((s) => s.packages.some((p) => p.name === name));
    expect(sectionOf("LibRaw")).toMatchObject({ license: "LGPL-2.1-only" });
    expect(sectionOf("LibRaw")?.text).toContain("GNU LESSER GENERAL PUBLIC LICENSE");
    expect(sectionOf("IBM Plex Sans")).toMatchObject({ license: "OFL-1.1" });
    expect(sectionOf("IBM Plex Sans")?.text).toContain("SIL OPEN FONT LICENSE");
  });

  it("lists Rust crates and npm packages, every one with a name, a version and a licence text", () => {
    const names = list.sections.flatMap((s) => s.packages.map((p) => p.name));
    expect(names).toEqual(expect.arrayContaining(["serde", "rayon", "tauri", "vue", "@tauri-apps/api"]));
    for (const section of list.sections) {
      expect(section.text.trim(), section.license).not.toBe("");
      for (const p of section.packages) expect(`${p.name} ${p.version}`).toMatch(/\S \d/);
    }
  });

  it("is what the window loads", async () => {
    expect(await loadLicenses()).toEqual(list.sections);
  });
});
