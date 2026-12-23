# Settings

Open the settings with **Siderea Stack → Settings…** (macOS), **Edit → Settings…** (Windows and Linux), or with <kbd>⌘</kbd><kbd>,</kbd> / <kbd>Ctrl</kbd><kbd>,</kbd>. They are defaults: what Siderea Stack
starts with, not what happens to the image in front of you right now.

The settings open in a window of their own, so your image windows stay as they are. There is no **OK** button: every change is saved the moment you make it and applies to all windows at once. <kbd>Esc</kbd> closes the window. The controls are in four groups: **Appearance**, **Images**, **Stacking** and **GraXpert**.

## Where the settings are kept

Siderea Stack keeps them in the file `settings.json` in the app's folder (`…/de.kuhlmay.siderea.stack/`): on macOS under `~/Library/Application Support/`, on Windows under `%APPDATA%\`, on Linux under `~/.config/`. The list of recent projects and the stack queue are saved next to it. The [master library](./window#master-library) lives in the app's data folder (on Linux `~/.local/share/` instead of `~/.config/`) unless you choose another folder below.

On the Mac, the first start of this app takes over the settings and the recent projects of the earlier Siderea Stack for the Mac. After that the two do not share anything.

## Language

| Option | Effect |
|--------|--------|
| **System** | Siderea Stack uses the language of your system if it is translated, English otherwise. |
| **English** | The app and this help are in English. |
| **Deutsch** | The app and this help are in German. |

A new language applies at once; there is no restart. The built-in help follows the same choice.

## Appearance

| Setting | Default | Effect |
|---------|---------|--------|
| **Appearance** | System | **System** follows your system (light or dark), **Light** and **Dark** fix it. **Red Light** is for the night at the telescope: every color of the app becomes a red on near black, so no blue or green light disturbs your dark adaptation; the image keeps its colors. The change applies at once to every window. The area behind the images stays dark in every choice, so you judge faint nebulosity against black. |
| **Text Size** | 100 % | Scales the text and the controls of the main window to 100, 115, 130 or 150 %. |

Both choices are in the title bar of the main window too, at the right of the step bar, and change the same setting. A new text size applies at once; there is no restart.

## Display

Images are shown with an automatic stretch, for display only: it never changes the pixel data, the history or the export. Astro images are linear and look almost black without it.

How the auto-stretch works: per channel it takes the median
and the median absolute deviation (MAD) of the pixel values. For a color image, the three channels share one curve (the averages of their medians and MADs), which keeps the color balance. The MAD times 1.4826 estimates the noise σ
(Hampel, 1974). The black point sits 3 σ below the median, and the midtones are chosen so that the median
lands at 0.25 on screen, using the same midtones curve as [Histogram Stretch](/modules/histogram-stretch).

## Live preview

While you move a slider, the module shows its result on a reduced copy of the image (1600 pixels on the longer side), so even large images react quickly. **Apply** always processes the full image.

## Histogram

**Logarithmic scale** decides whether the histogram in the settings of a module (for example Histogram Stretch) uses a logarithmic or a linear y-axis. The logarithmic
scale is the default because the histogram of a linear astro image is one tall spike at the left.

## Status bar

**Show system usage** (on by default) shows the CPU load and the memory of Siderea Stack in the status bar, see [The status bar](/guide/window#the-status-bar). Switching it off also stops measuring them.

## iPhone and iPad

On a Mac with iCloud Drive, **Mirror results to iCloud Drive** (on by default, in the **Stacking** group) copies every finished stack and its preview to
iCloud Drive for Siderea Viewer on iPhone and iPad, see [Siderea Viewer on iPhone and iPad](/guide/ios). A project can also
switch it off for itself in the Stack step. The switch appears only on a Mac where iCloud Drive is set up; on Windows and Linux there is no Siderea Viewer and no switch.

## Compute threads

**Compute threads** (in the **Stacking** group, **Automatic** by default) limits how many processor threads Siderea Stack may use for its calculations, for stacking and for processing alike. **Automatic** uses every core; the other choices go from 1 up to the number of cores of your computer. Lower it if you want to keep some power for other programs while a stack runs. A change takes full effect after a restart; the window says so.

## Mosaic

**Largest mosaic** (2.4 GB by default, up to 32 GB) is how much memory the finished mosaics of all filters of a run may take together. The app holds a
result three times while you work on it, so the default suits a computer with 16 GB; raise it on one with more memory. The pixel limit of one
mosaic image follows from it (200 million pixels at 2.4 GB). A mosaic above the limit is refused before it starts, see
[Mosaic](/guide/stacking#mosaic). The checks follow a change of the limit at once.

## Master Library

| Setting | Default | Effect |
|---------|---------|--------|
| **Master library folder** | Automatic (inside the app's data folder) | The folder that holds the [master library](./window#master-library), the masters of all projects. **Choose…** picks a folder, for example on an external drive, to keep them there. **Use automatic** goes back to the folder inside the app's data folder. The masters a project builds stay in the project's own `masters` folder. |

**Delete Library…** deletes every master the library lists and its `index.json` after a question; all other files in the folder stay, FITS files that are no masters included, and projects that used one of the masters build it from their frames again. This cannot be undone. If a master cannot be deleted (a locked file, a drive that went away), the others are deleted and the library's index stays, so the remaining masters keep their names.

When you change the folder and the library holds masters, Siderea Stack asks what happens to them if the new folder has no library yet: **Move Masters** (the old folder is emptied of them; a master whose file name already exists in the new folder with different content stays in the old folder, nothing is overwritten or deleted), **Copy Masters** (the old ones stay) or **Start Empty**. A folder that already holds a master library (an `index.json` from an earlier use) is taken over as it is. If the library was written by a newer version of Siderea Stack, moving and copying are refused; only **Start Empty** works. If the drive with the folder is not connected, the Master Library list says so instead of looking empty; connect it again or choose another folder.

## Tools

| Setting | Default | Effect |
|---------|---------|--------|
| **GraXpert program** | Automatic | The program that **Open in GraXpert** starts. Automatic looks for `GraXpert*.app` in `/Applications` and `~/Applications` on the Mac; for `GraXpert.exe` in the `Programs` folder of your user, `Program Files` and `Program Files (x86)` on Windows; for `graxpert` on the `PATH`, in a few usual folders and for a `GraXpert*.AppImage` in `~/Applications` and `~/Downloads` on Linux. **Choose…** picks another program, **Use automatic** goes back. |
| **Exchange folder** | Automatic (project cache or temporary folder) | The folder the image is exchanged in: Siderea Stack writes the file for GraXpert there and watches it for the result. By default `cache/graxpert` in the project, without a project a temporary folder. |

See [Open in GraXpert](/guide/graxpert).
