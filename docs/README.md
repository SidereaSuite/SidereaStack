# Siderea Stack documentation

User documentation for Siderea Stack, written once as Markdown and shown in two places:

- **Website** — built with VitePress from this folder, hosted on Dokploy at https://docs.siderea.de.
- **In the app** — the same built site is bundled into the app as offline help. The Help menu, a help button on
  each workflow step and one on each module's settings open the matching page in a help window (see "In-app help" below).

The docs describe the Tauri app (one app for macOS, Windows and Linux, folder `tauri/`). Both languages are maintained from the start: English at the root, German under `de/`. The site is not a
developer reference — architecture and conventions stay in `CLAUDE.md` and `DESIGN.md`.

## Commands

```bash
pnpm --dir docs install
pnpm --dir docs dev       # local preview with hot reload
pnpm --dir docs build     # static site in docs/.vitepress/dist
```

`pnpm dev` listens on localhost only; do not add `--host` on a network you do not trust: the locked Vite 5 / esbuild 0.21 dev server has known advisories (dev only,
nothing of it ships) until VitePress moves to a newer Vite.

## Structure

```
docs/
├── index.md                      home page (en)
├── guide/                        workflows and concepts (en)
├── modules/<kebab-name>.md       one page per processing module (en)
├── de/                           the same tree in German
├── public/images/                screenshots, shared by both languages
└── .vitepress/                   config (nav, sidebar per locale) and the Carbon theme
```

## Documentation per ticket

Every ticket that changes something a user can see or do updates the docs **in the same commit** — in
both languages. A ticket counts as done only when its docs are done.

| The ticket … | Update |
|--------------|--------|
| adds a module | new `modules/<kebab-name>.md` + `de/modules/<kebab-name>.md`, rows in both `modules/index.md`, sidebar entries in `.vitepress/config.ts` |
| changes a module's parameters or behavior | that module's page in both languages |
| adds or changes a file format | `guide/file-formats.md` in both languages |
| changes the window, a workflow step or a shortcut | the matching `guide/` page, screenshot if the layout changed |
| adds, moves or removes a keyboard shortcut or a menu item, or changes what a screen reader or the display settings do | `guide/accessibility.md` in both languages: the shortcut tables list every shortcut of the menus (a column for macOS and one for Windows and Linux) and of the focus-bound keys, and the limits section says what does not work yet |
| changes anything a user can see or do (any of the rows above, or a fix a user would notice) | one line under **Unreleased** in `whats-new.md` and under **Unveröffentlicht** in `de/whats-new.md`, see "What's new" below |
| is internal only (refactoring, tests, build) | nothing |

The Jira ticket lists the pages it touches under **Dokumentation**.

## What's new

`whats-new.md` (German: `de/whats-new.md`) is the changelog for users: one section per released version, newest first,
`## <version> — <YYYY-MM-DD>`, below it `### New`, `### Improved`, `### Fixed` (German: `### Neu`, `### Verbessert`,
`### Behoben`), each only when it has entries.

- A ticket adds its line under `## Unreleased` / `## Unveröffentlicht` at the top, with the same subsections; create the
  heading if it is not there. Both languages carry the same entries.
- One line per change a user notices, written like the rest of the docs: what you can now do or what no longer goes wrong,
  UI labels in bold, a link to the page that explains it. No ticket numbers, no code names, no internal work.
- Start a line with a short bold title and a colon (`**Focus ring**: …`, after the **Mac only:** or **Windows only:** marker if there
  is one): the app's start page shows that title with the first sentence under it, and leaves out a line without a bold run.
- A follow-up fix of a change that is still under **Unreleased** changes that line instead of adding a **Fixed** line.
- On a release, `/release mac <version>` renames **Unreleased** to the version and date and fills in what is missing
  from the commits since the last tag. The push to `main` publishes it on the website.
- Versions up to 0.9.x describe the earlier Swift Mac app, the viewer app for iPhone and iPad and the WinUI Windows app; their lines
  keep their **Mac only:** / **Windows only:** markers and badges and are not rewritten. From the first release of the Tauri app on, a
  line applies to macOS, Windows and Linux alike. Only what is limited to one system gets a marker: **macOS only:**, **Windows only:** or
  **Linux only:** (German: **Nur macOS:**, **Nur Windows:**, **Nur Linux:**). The badge line of a new version says nothing about the
  system unless the version exists for one system only (`<Badge type="warning" text="macOS only" />`).
- Every released version has one badge line right under its heading (a blank line before it), saying which apps have it:
  `<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />` when both are tagged (`v<version>` and
  `windows-v<version>`), otherwise `<Badge type="warning" text="Mac only" />` or `<Badge type="warning" text="Windows only" />`
  (German: `Nur Mac`, `Nur Windows`). `/release mac` and `/release windows` set or update it. Keep it on its own line: the
  apps read the `## <version> — <date>` heading for their What's new column and skip any other line.

## Module pages

The file name is the module id without the `builtin.` prefix: `builtin.histogram-stretch` →
`modules/histogram-stretch.md`. The app derives the help URL from the id, so the name must match exactly
and must never change once released (same rule as the id).

Every module page has the same sections, in this order:

1. `# <Name>` — the name shown in the app in that language. The German app keeps some astro terms in
   English (Histogram Stretch, Arcsinh Stretch), so those German pages carry the English name too.
2. `**Step:** <workflow step>` (German: `**Schritt:**`, with the step name as in the German app)
3. One paragraph: what it does and why you would use it.
4. `## Parameters` — table with range, default and effect, names exactly as in the app.
5. `## How it works` — the math in plain words, a formula in a code block if it helps.
6. `## Tips` or `## When to use it` — optional.

## Writing

- Address the reader directly ("you" / "du"). Short sentences.
- UI labels are written exactly as in the app and in bold: **Apply**, **Undo**. German pages use the German
  UI terms exactly as in the app's German translations (**Anwenden**, **Widerrufen**, **Einstellungen…**;
  the source is `tauri/src/locales/de.json`). Astro terms that the German app keeps in English
  (Stretch, Auto-Stretch, Histogram, Histogram Stretch, Arcsinh Stretch,
  MAD, Median …) stay English there. The menus use the catalog's German names on every system (Datei, Bearbeiten,
  Ansicht, Bild, Fenster, Hilfe; Siderea Stack → Einstellungen… on the Mac, Bearbeiten → Einstellungen… elsewhere). Prose is German; only labels follow this rule.
- One vocabulary in the app and in the docs (SIDEREA-131): **frame** is a capture inside a project, **image** only what is
  open in an image window, **session** a group of lights (and the flats, darks and bias assigned to it); an automatic
  session comes from one capture night, but the UI never calls a session a "night". German: *Frame*, *Bild*, *Session*;
  *Aufnahme* only for the moment of capture (*Aufnahmezeit*), never for a frame. Saved window layouts are *Sitzung* in
  German, to keep them apart.
- Three systems (macOS, Windows and Linux): name a shortcut for macOS and for Windows and Linux, `⌘S / Ctrl+S`, as `<kbd>⌘</kbd><kbd>S</kbd> / <kbd>Ctrl</kbd><kbd>S</kbd>` (German: `Strg`, `Umschalt`, `Eingabe`, `Entf`); the shortcut tables on the Accessibility page have a column per system. Take shortcuts and menu titles from the command table `tauri/src/logic/commands.ts` and the catalogs `tauri/src/locales/{en,de}.json`, never from memory. Say Finder (Windows: Explorer, Linux: the file manager) and add a short note where a system differs or lacks something. The Mac has the system menu bar; Windows and Linux draw the same menus in the window (German **Datei**, **Bearbeiten**, **Ansicht**, **Bild**, **Fenster**, **Hilfe**); Settings sits in the app menu on the Mac and in **Edit** elsewhere, About in the app menu and in **Help**. The German app shows the step names Frames, Analysieren, Stacken, Linear, Stretch, Finish, Exportieren.
- Screenshots go into `public/images/`, taken from the dark app window, at 2× resolution.
- Body text renders at 18px; don't override it.

## In-app help

The Tauri app bundles `docs/.vitepress/dist` as the resource folder `help` (`bundle.resources` in `tauri/src-tauri/tauri.conf.json`;
`beforeBuildCommand` builds the docs first) and shows it in a help window: a web view on the custom URL scheme `siderea-help://localhost/`
(on Windows `http://siderea-help.localhost/`), served from the files by `tauri/src-tauri/src/help/`, so VitePress' absolute asset paths,
clean URLs and the language switch work offline. A development run without a bundled copy reads `docs/.vitepress/dist` of the checkout; with
no build at all the window says how to build the docs. Links that leave the docs open in the browser. The app in Red Light turns the help red.

The page for a module is `<locale>/modules/<kebab-name>`, with `de/` while the app runs in German and the root otherwise. Every workflow
step has a help button; its page and heading anchor are in `help/pages.rs` (Linear, Stretch and Finish share `modules/`; Frames and Export
point at `guide/window#the-frames-step` and `#the-export-step`, German `#der-schritt-frames` and `#der-schritt-export`). The Rust tests
`tauri/src-tauri/tests/help_pages.rs` check that every page and anchor exists in both languages, so renaming a heading that a step points at
has to change that mapping. The Swift app's `HelpPage` maps the same paths.

## Hosting

Dokploy (app `docs`) builds `docs/Dockerfile` and serves the site at https://docs.siderea.de. A push to `main` that touches
`docs/` should deploy it again, but the auto-deploy does not always fire: if a change is not on the website a few minutes
after the push, deploy the app by hand in Dokploy.
