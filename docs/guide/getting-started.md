# Getting started

Siderea Stack takes an image of the night sky and runs it through processing steps, one at a time. Each step is
kept in the history, so you can always go back.

![The Siderea Stack window with the step bar on top, the Stretch step and a before and after preview](/images/window.jpg)

## Requirements

- **macOS:** a Mac with macOS 26 or later.
- **Windows (prototype):** a PC with Windows 11 (64-bit), see [Siderea Stack on Windows](#siderea-on-windows-prototype).

## Your first image

1. Click **Open** in the toolbar and choose a FITS, XISF, TIFF, PNG, JPEG or camera RAW file, or drag the file from Finder (Windows: Explorer) onto the canvas.
2. Pick a step in the bar at the top, for example **5 Stretch**.
3. Click a module in the tool panel, set its values in the **Module Settings** window that opens and click **Apply**.
4. Click **Undo** to drop the last step, or look at all steps in the history strip (the **History** button in the toolbar).
5. Open step **7 Export** (or click **Export** in the toolbar), pick a preset such as **Share** or **Archive** or set format, size and stretch yourself, check the preview and click **Export**. The result is a JPEG, a 16-bit PNG or TIFF, or a 32-bit float TIFF, FITS or XISF file.

## Your first stack

1. Open a project (**New Project…** in the start dialog) and stay in step **1 Frames**. Click **Add Frames…** or drop the folders with your lights, darks, flats and bias from Finder (Windows: Explorer) onto the window.
2. The sidebar lists the sessions and the groups. Check in the table that every frame is in the right group and session, then click **Next: Analyze**.
3. Siderea Stack measures the lights and marks the ones with clouds, trailed stars or a bright sky, with the reason. Click a frame to see it large in the preview; press <kbd>Space</kbd> to play through the lights, or <kbd>←</kbd> and <kbd>→</kbd> to step. Press <kbd>X</kbd> to leave the shown frame out of the stack, or click **Exclude All Marked**. The single keys work while the table or the preview image has the focus; the **Frame** menu has the same commands with shortcuts that work anywhere in the step (<kbd>⌘</kbd><kbd>[</kbd>, <kbd>⌘</kbd><kbd>]</kbd>, <kbd>⇧</kbd><kbd>⌘</kbd><kbd>P</kbd>, <kbd>⌘</kbd><kbd>E</kbd>; on Windows <kbd>Ctrl</kbd> takes the place of <kbd>⌘</kbd> and <kbd>Shift</kbd> of <kbd>⇧</kbd>). Double-click a frame to open it as an image and look closer.
4. Click **Next: Stack**, look at the checks and the masters, and click **Start Stacking**. The result is saved in the project and opens as an image; click **Next: Linear** and carry on with step 4.

See [The Frames step](/guide/window#the-frames-step), [Analyze frames](/guide/analyze) and [Stacking](/guide/stacking) for the details.

You can use Siderea Stack with the keyboard and, on the Mac, with VoiceOver; [Accessibility](/guide/accessibility) lists all keyboard shortcuts for both systems and the current limits.

::: tip Why does my image look so dark?
Astro images are linear: almost all the signal sits in the darkest few percent of the range. Siderea Stack
stretches the preview for display only. The pixel data stays linear until you stretch it yourself, for
example with [Histogram Stretch](/modules/histogram-stretch).
:::

## Siderea Stack on Windows (prototype) {#siderea-on-windows-prototype}

The Windows version is a prototype. It runs the same processing core as the Mac app in a window of the same design, with the same workflow steps, modules and file formats. It is less tested than the Mac app, and it is not signed.

Two ways to get it; both need nothing else installed:

- **Installer.** Run `Siderea-Stack-<version>-Win.exe`. It installs for you alone by default (no administrator rights, into `%LOCALAPPDATA%\Programs\Siderea`); a dialog at the start also offers all users (`C:\Program Files\Siderea`). It adds a Start menu entry, optionally a desktop icon, and an entry under **Settings > Apps** that removes it again. Running a newer setup replaces the installed version. Uninstalling removes the program but leaves your projects and the settings, master library and crash log in `%LOCALAPPDATA%\Siderea`.
- **ZIP.** Unzip `Siderea-Stack-<version>-Win.zip` into a folder, for example `C:\Users\<you>\Siderea`, and start `Siderea.exe` from there. Nothing is written into that folder, so it can be read-only.

Because the program is not signed, Windows SmartScreen may show **Windows protected your PC** for a download. Choose **More info**, then **Run anyway**.

Only one Siderea Stack runs when you start it with files: `Siderea.exe <path>` hands the path to the window that is already open and brings it to the front. A session or an edit project is a folder named `<name>.sidereasession` or `<name>.sidereaedit`. Windows opens every folder in Explorer on a double-click whatever its name, so the installer adds **Open with Siderea Stack** to the right-click menu of these two kinds of folder (a task on its page; on Windows 11, under **Show more options**). A frame project folder has no such menu entry: use **Open Project…**, or drop it on the window.

What is different from the Mac app:

- **The menus are under the title bar.** **File**, **Edit**, **View**, **Image**, **Frame**, **Stack**, **Window** and **Help** have the commands of the Mac menu bar, and each item shows its shortcut. <kbd>Ctrl</kbd> takes the place of <kbd>⌘</kbd>; [Accessibility](/guide/accessibility#keyboard) lists the shortcuts of both systems, and a few Mac shortcuts differ on Windows. **Settings…** is in the **File** menu, **About Siderea Stack** in **Help**. The window remembers its size and place, the open step, the history strip and the width of the tool panel.
- **Explorer instead of Finder.** Wherever these pages say Finder, Windows uses Explorer (**Show in Explorer**).
- **Where things are kept.** The settings, the master library and the crash log (`crash.log`, which says why Siderea Stack closed unexpectedly) are in `%LOCALAPPDATA%\Siderea`.
- **Projects remember paths only.** Windows has no bookmarks. A frame that you moved is found again with **Locate Missing Frames…**, and a recent project whose folder moved is dimmed in the start dialog: open it with **Open Project…**.
- **Camera RAW** that you open as an image is developed by Siderea Stack itself (LibRaw with a simple white balance), not by the system, so the colors can differ from the Mac. Stacking reads the undeveloped sensor data on both systems.
- **Not available yet:** some of the screen reader extras listed in [Accessibility](/guide/accessibility), and the sizes of the project and its frames in the status bar.
