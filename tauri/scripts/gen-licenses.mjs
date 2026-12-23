// `pnpm gen:licenses` (SIDEREA-271): writes src/assets/third-party-licenses.json, the licence texts of everything the app contains that is not its
// own: the Rust crates (cargo-about, ../about.toml), the production npm packages of the window, and by hand LibRaw and IBM Plex Sans, which
// are not Cargo or npm dependencies. The About window shows the file. It is committed, so a build needs neither cargo-about nor a network;
// run the script again after a dependency changed. `licenses.test.ts` checks the file against deny.toml.
//
// Needs cargo-about once: cargo install cargo-about --locked --features cli

import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const appDir = fileURLToPath(new URL("..", import.meta.url));
const repoDir = fileURLToPath(new URL("../..", import.meta.url));
const output = join(appDir, "src/assets/third-party-licenses.json");

/** The Rust crates as `{ name, version, license, url, text }`, one entry per crate. */
function crateLicenses() {
  const out = execFileSync("cargo", ["about", "generate", "--config", "about.toml", "--workspace", "--format", "json"], {
    cwd: repoDir,
    encoding: "utf8",
    maxBuffer: 256 * 1024 * 1024,
  });
  return JSON.parse(out).licenses.flatMap((license) =>
    license.used_by.map(({ crate }) => ({
      name: crate.name,
      version: crate.version,
      license: license.id,
      url: crate.repository ?? "",
      text: license.text,
    })),
  );
}

/** The files that count as the licence text of an npm package. */
const LICENCE_FILE = /^(licen[cs]e|copying|notice)(\.|-|$)/i;

function npmLicenseText(dir) {
  if (!existsSync(dir)) return "";
  return readdirSync(dir)
    .filter((name) => LICENCE_FILE.test(name) && !/\.(js|ts|json)$/.test(name))
    .sort()
    .map((name) => readFileSync(join(dir, name), "utf8").trim())
    .filter((text) => text !== "")
    .join("\n\n");
}

/** The production npm packages (what Vite can bundle; dev dependencies are tools), from `pnpm licenses list --prod`. */
function npmLicenses() {
  const out = execFileSync("pnpm", ["licenses", "list", "--prod", "--json"], { cwd: appDir, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
  return Object.entries(JSON.parse(out)).flatMap(([license, entries]) =>
    entries.flatMap((entry) =>
      entry.versions.map((version, i) => ({
        name: entry.name,
        version,
        license,
        url: entry.homepage ?? "",
        text: npmLicenseText(entry.paths[i] ?? entry.paths[0] ?? ""),
      })),
    ),
  );
}

/** What is vendored or embedded and so unknown to Cargo and npm; the texts are the files kept next to the code. */
function handAdded() {
  const read = (path) => readFileSync(join(repoDir, path), "utf8").trim();
  return [
    {
      name: "LibRaw",
      version: "0.22.2",
      license: "LGPL-2.1-only",
      url: "https://www.libraw.org",
      // LibRaw is dual-licensed (LGPL 2.1 and CDDL 1.0); Siderea uses it under the LGPL 2.1.
      text: read("crates/libraw/vendor/LibRaw/LICENSE.LGPL"),
    },
    {
      name: "IBM Plex Sans",
      version: "3.005",
      license: "OFL-1.1",
      url: "https://github.com/IBM/plex",
      text: read("crates/io/src/export/overlay/fonts/IBMPlexSans-OFL.txt"),
    },
  ];
}

// One section per distinct licence text: a licence that hundreds of crates share is stored once, with the list of its users.
const sections = new Map();
for (const p of [...crateLicenses(), ...npmLicenses(), ...handAdded()]) {
  const text = p.text.replaceAll("\r\n", "\n").trim();
  const key = `${p.license}\n${text}`;
  const section = sections.get(key) ?? { license: p.license, text, packages: [] };
  section.packages.push({ name: p.name, version: p.version, url: p.url });
  sections.set(key, section);
}
const ordered = [...sections.values()].sort((a, b) => a.license.localeCompare(b.license) || b.packages.length - a.packages.length || a.text.localeCompare(b.text));
for (const section of ordered) {
  section.packages.sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));
}

writeFileSync(output, `${JSON.stringify({ sections: ordered }, null, 1)}\n`);
console.log(`third-party-licenses.json written: ${ordered.reduce((n, s) => n + s.packages.length, 0)} packages in ${ordered.length} licence texts.`);
