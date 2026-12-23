# Getting started

Siderea Stack takes an image of the night sky and runs it through processing steps, one at a time. Each step is
kept in the history, so you can always go back.

![The Siderea Stack window with the step bar on top, the Stretch step with the tool panel and the settings of a module on the left, and the image in its own window](/images/window.jpg)

## Install

Siderea Stack is one app for macOS, Windows and Linux. Get the installer for your system from the download page.

- **macOS:** open the disk image and drag **Siderea Stack** to your **Applications** folder. If macOS does not open the app on the first start because it is not notarized, right-click the app, choose **Open** and confirm.
- **Windows:** run the installer. It installs Microsoft's WebView2 runtime along with the app if your PC does not have it yet. If Windows SmartScreen warns about an unsigned build, choose **More info**, then **Run anyway**.
- **Linux:** install the `.deb` or `.rpm` package with your package manager, or take the AppImage: make the file executable and run it. The app needs WebKitGTK 4.1 on your system.

## Your first image

1. Open an image: click **Open Image…** in the start dialog, choose **File ▸ Open Image…** (<kbd>⌘</kbd><kbd>O</kbd> / <kbd>Ctrl</kbd><kbd>O</kbd>), or drag a FITS or XISF file from Finder (Windows: Explorer, Linux: your file manager) onto the window. The image opens in an image window on the dark area in the middle.
2. Pick a step in the step bar at the top, for example **5 Stretch** (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>5</kbd> / <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>5</kbd>). The tool panel on the left now shows the modules of that step as tiles.
3. Click a module in the tool panel. Its settings appear below the panel, in the same column. Move a slider and the image shows the result at once as a live preview; **Before** and **After** above the settings switch between the image as it is and the preview. Click **Apply** (<kbd>⌘</kbd><kbd>↩</kbd> / <kbd>Ctrl</kbd><kbd>Enter</kbd>) to keep the result, or **Reset** to start over. The info button in the header of the settings opens the help page of the module.
4. Every applied step is an entry in the history strip below the image. Click an entry to go back to that state, or use **Undo** and **Redo** at the left of the strip (<kbd>⌘</kbd><kbd>Z</kbd> / <kbd>Ctrl</kbd><kbd>Z</kbd>).
5. Open step **7 Export**, pick a preset such as **Share** or **Archive** or set format, size and stretch yourself, check the preview and click **Export…**. The result is a JPEG, a 16-bit PNG or TIFF, or a 32-bit float TIFF, FITS or XISF file.

## Your first stack

1. Click **New Project…** in the start dialog, choose a name and a place for the project folder, and open step **1 Frames** in the step bar (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>1</kbd> / <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>1</kbd>). Click **Add Frames…** or **Add Folders…**, or drop the folders with your lights, darks, flats and bias from Finder (Windows: Explorer, Linux: your file manager) onto the window.
2. The sidebar lists the sessions and the groups. Check in the table that every frame is in the right group and session, then click **Next: Analyze**.
3. Siderea Stack measures the lights and marks the ones with clouds, trailed stars or a bright sky, with the reason. Click a frame to see it in the preview, and move through the table with <kbd>↑</kbd> and <kbd>↓</kbd>. Right-click a frame and choose **Exclude from Stack** to leave it out, or click **Exclude All Marked**. Double-click a frame, or press <kbd>Enter</kbd> on it, to open it as an image and look closer.
4. Click **Next: Stack**, look at the checks and the masters, and click **Start Stacking**. The result is saved in the project and opens as an image; click **Next: Linear** and carry on with step 4.

See [The Frames step](/guide/window#the-frames-step), [Analyze frames](/guide/analyze) and [Stacking](/guide/stacking) for the details.

You can use Siderea Stack with the keyboard; [Accessibility](/guide/accessibility) lists all keyboard shortcuts for every system and the current limits. Every step and every module has an info button that opens its page of this documentation in the help window, also offline.

::: tip Why does my image look so dark?
Astro images are linear: almost all the signal sits in the darkest few percent of the range. Siderea Stack
stretches the preview for display only. The pixel data stays linear until you stretch it yourself, for
example with [Histogram Stretch](/modules/histogram-stretch).
:::
