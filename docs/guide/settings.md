# Settings

Open the settings with **Siderea Stack → Settings…** (macOS), **File → Settings…** or the gear button in the toolbar (Windows), or with <kbd>⌘</kbd><kbd>,</kbd> / <kbd>Ctrl</kbd><kbd>,</kbd>. They are defaults: what Siderea Stack
starts with, not what happens to the image in front of you right now.

The window has a sidebar with categories, like the macOS System Settings: **General** (language, appearance, status bar), **Image** (display, live preview, histogram), **Stacking** (the mosaic limit), **iPhone and iPad** and **Tools**.

## Language

| Option | Effect |
|--------|--------|
| **System** | Siderea Stack uses the language of your system (macOS or Windows) if it is translated, English otherwise. |
| **English** | The app and this help are in English. |
| **Deutsch** | The app and this help are in German. |

A new language takes effect after a restart. When you change it, the settings show **Takes effect after
restarting Siderea Stack.** with a **Restart Now** button. The built-in help follows the same choice.

## Appearance

| Setting | Default | Effect |
|---------|---------|--------|
| **Color Scheme** | System | **System** follows macOS or Windows (Light or Dark, on the Mac also automatically at sunset), **Light** and **Dark** fix it. **Red Light** (Mac) is for the night at the telescope: every color of the app becomes a red on near black, so no blue or green light disturbs your dark adaptation; frame kinds and module icons are then told apart by their names and shapes, and the image keeps its colors. The title bar and the menus of macOS stay as the system draws them. The change applies at once to every window, sheet and menu. The area behind the image stays dark in every scheme, so you judge faint nebulosity against black. |
| **Text Size** | 100 % | Scales the text and the controls of the main window to 100, 115, 130 or 150 %: fonts, rows, bars, buttons, columns, tiles and the least window size grow with it. The help window and this settings window keep their size. |

A new text size takes effect after a restart. When you change it, the settings show **Takes effect after restarting
Siderea Stack.** with a **Restart Now** button, as for the language. The help pages zoom with a pinch, independent of this setting.
**Increase Contrast** in System Settings works in both color schemes. On Windows a contrast theme (Settings → Accessibility → Contrast themes) replaces the colors of the window.

Sheets such as **Sessions and Calibration** and **Manage Sessions** (on Windows windows of their own) can be resized by dragging their edges; in a small sheet their content scrolls. On the Mac, scroll bars follow the macOS setting **Show scroll bars** (System Settings → Appearance).

## Display

| Setting | Default | Effect |
|---------|---------|--------|
| **Auto-stretch new images** | off | Every image you open starts with the auto-stretch of the preview switched on. Astro images are linear and look almost black without it, so switch it on if you want to see them stretched right away; the **Auto** pill in the image window's title bar does it per image. |
| **Link channels** | on | The auto-stretch uses one shared curve for all three color channels, which keeps the color balance. Off stretches each channel on its own. Only available while auto-stretch is on. |

The **Auto-Stretch** item in the View menu and the **Linked Channels** button in the toolbar change only the
current session, for the active image. The **Auto** pill in an [image window's](/guide/window#image-windows)
title bar switches that window alone. Opening the next image applies the defaults from the settings again. Neither
setting changes the pixel data, the history or the export.

How the auto-stretch works: per channel (or once for all channels when they are linked) it takes the median
and the median absolute deviation (MAD) of the pixel values. The MAD times 1.4826 estimates the noise σ
(Hampel, 1974). The black point sits 3 σ below the median, and the midtones are chosen so that the median
lands at 0.25 on screen, using the same midtones curve as [Histogram Stretch](/modules/histogram-stretch).

## Live preview

| Setting | Default | Effect |
|---------|---------|--------|
| **Live preview by default** | on | Modules show their result while you move a slider. The **Live Preview** button in the Module Settings window (for Stretch and Curves: in the tool panel) switches it for the current session. A changed default applies from the next launch of Siderea Stack. |
| **Preview size** | 2048 px | The longest side of the reduced copy the live preview works on: 1024, 2048 or 4096 px. |

Smaller sizes react faster on large images, larger sizes show more detail. **Apply** always processes the
full image, whatever the preview size.

## Histogram

**Logarithmic scale** decides whether the histogram uses a logarithmic or a linear y-axis. The logarithmic
scale is the default because the histogram of a linear astro image is one tall spike at the left. The
**LOG** / **LIN** button on the histogram changes this setting too, so Siderea Stack remembers the last scale you
used.

## Status bar

**Show system usage** (on by default) shows the CPU load and memory of Siderea Stack, the disk space of the open project and
the disk space of its linked frames in the status bar, see [The status bar](/guide/window#the-status-bar). Switching it off also stops measuring CPU and memory; the project and frame sizes are
measured anyway.

## iPhone and iPad

**Mirror results to iCloud Drive** (on by default) copies every finished stack, a preview and the frame report, and the solved reference frame with its sky objects, to
iCloud Drive for Siderea Viewer on iPhone and iPad, see [Siderea Viewer on iPhone and iPad](/guide/ios). A project can also
switch it off for itself in the Stack step.

## Mosaic

**Largest mosaic** (2.4 GB by default, up to 32 GB) is how much memory the finished mosaics of all filters of a run may take together. The app holds a
result three times while you work on it, so the default suits a Mac with 16 GB; raise it on a Mac with more memory. The pixel limit of one
mosaic image follows from it (200 million pixels at 2.4 GB). A mosaic above the limit is refused before it starts, see
[Mosaic](/guide/stacking#mosaic). The checks follow a change of the limit at once.

## Master Library

| Setting | Default | Effect |
|---------|---------|--------|
| **Folder** | Default (inside the app's folder) | The folder that holds the [master library](./window#master-library), the masters of all projects. Choose a folder on an external drive to keep them there. **Default** goes back to the folder inside the app. The masters a project builds stay in the project's own `masters` folder. |

**Delete Library…** deletes every master the library lists and its `index.json` after a question; all other files in the folder stay, FITS files that are no masters included, and projects that used one of the masters build it from their frames again. This cannot be undone. The button is disabled while a stack or the stack queue is running. If a master cannot be deleted (a locked file, a drive that went away), the others are deleted and the library's index stays, so the remaining masters keep their names.

When you change the folder and the library holds masters, Siderea Stack asks what happens to them if the new folder has no library yet: **Move Masters** (the old folder is emptied of them; a master whose file name already exists in the new folder with different content stays in the old folder, nothing is overwritten or deleted), **Copy Masters** (the old ones stay) or **Start Empty**. A folder that already holds a master library (an `index.json` from an earlier use) is taken over as it is. If the library was written by a newer version of Siderea Stack, moving and copying are refused; only **Start Empty** works. If the drive with the folder is not connected, the Master Library list says so instead of looking empty; connect it again or choose another folder.

## Tools

| Setting | Default | Effect |
|---------|---------|--------|
| **GraXpert** | Automatic | The app that **Open in GraXpert** starts. Automatic looks for `GraXpert*.app` in `/Applications` and `~/Applications` on the Mac, for `GraXpert*.exe` in `Program Files`, `Program Files (x86)` and `%LOCALAPPDATA%\Programs` (and one folder below them) on Windows; **Choose…** picks another, **Automatic** goes back. |
| **Exchange folder** | Project cache or temporary folder | The folder the image is exchanged in: Siderea Stack writes the file for GraXpert there and watches it for the result. By default `cache/graxpert` in the project, without a project a temporary folder. |

See [Open in GraXpert](/guide/graxpert).
