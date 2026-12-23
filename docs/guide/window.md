# The window

Siderea Stack is one app for macOS, Windows and Linux. The step bar at the top guides you through a typical astrophotography workflow. Four of the seven steps (1 Frames, 2 Analyze, 3 Stack and 7 Export) fill the whole window with a page of their own. The other three (4 Linear, 5 Stretch and 6 Finish) show a tool panel and a place for the module's settings on the left, the image windows in the middle and the history strip below.

| Part | What it does |
|------|--------------|
| **Toolbar** | The bar at the top, which is also the title bar. On the left the zoom (**Fit** and **100 %**) and the window tools: **Tile Windows**, **Cascade Windows**, **Compare Windows**, **Blink**, **Save Session…** and **Open Session…**. In the middle the step bar. On the right the choices **Appearance** (**System**, **Light**, **Dark** or **Red Light**) and **Text Size** (100, 115, 130 or 150 %). The empty parts of the bar move the window. |
| **Step bar** | In the middle of the toolbar: the seven workflow steps **1 Frames**, **2 Analyze**, **3 Stack**, **4 Linear**, **5 Stretch**, **6 Finish** and **7 Export**, see [The workflow steps](#the-workflow-steps). |
| **Tool panel** | The top of the left column in the steps 4 to 6: the [Image section](#the-image-section) and the step's modules, in the recommended order, as square tiles with the icon, the name under it and the number in the corner, three to a row. At the bottom the button **Next: …** opens the next step. Click a tile to open the module, click it again to close it. Without an open image the tiles are greyed out. With the keyboard, <kbd>Tab</kbd> moves into the tiles, the arrow keys move from tile to tile (<kbd>←</kbd> / <kbd>→</kbd> one tile, <kbd>↑</kbd> / <kbd>↓</kbd> one row) and <kbd>Space</kbd> or <kbd>Return</kbd> opens the module. The open module's tile is marked with an accent border and keeps the colors of its icon, see [Module icon colors](#module-icon-colors). |
| **Inspector** | Below the tool panel: the settings of the open module. Its header shows the module's icon and name, the help button, the buttons **After** and **Before** (see [Before and after](#before-and-after)) and a close button (×). Below that come the controls of the module (see [Parameters](#parameters)), the **Mask** choice for modules that take a mask, a line about the live preview, and the buttons **Reset** and **Apply**. **Apply** is also <kbd>⌘</kbd><kbd>Return</kbd> / <kbd>Ctrl</kbd><kbd>Enter</kbd> (**Image → Apply Module**), which works from any part of the window. Only one module is open at a time. [Histogram Stretch](/modules/histogram-stretch), [Arcsinh Stretch](/modules/arcsinh-stretch) and [Curves](/modules/curves) show their histogram or curve at the top of the inspector. <kbd>Return</kbd> alone only confirms the value in a field. |
| **Canvas** | The dark work area. Every image you open gets its own window on it, see [Image windows](#image-windows). The pixel coordinates and values under the cursor are shown in the status bar. |
| **History strip** | The strip below the canvas with **Undo**, **Redo**, one entry per step of the active image, and the buttons **Copy Steps…** and **Paste Steps**. See [History and undo](#history-and-undo). |
| **Status bar** | The name and size of the active image, how much CPU and memory Siderea Stack uses, a message about the last action, the zoom, the pixel values under the pointer and the desktops, see [The status bar](#the-status-bar). |

Frames, Analyze, Stack and Export have no tool panel and no canvas: they fill the whole window, see [The Frames step](#the-frames-step), [The Analyze step](#the-analyze-step), [The Stack step](#the-stack-step) and [The Export step](#the-export-step). The column on the left of the steps 4 to 6 has a fixed width that grows with **Text Size**.

On the Mac the menus are in the system menu bar: the app menu (with **Settings…** and **Quit Siderea Stack**), **File**, **Edit**, **View**, **Image**, **Window** and **Help**. On Windows and Linux the same menus are drawn in a bar inside the window, under the title bar, with one difference: there is no app menu, so **Settings…** is in **Edit**, **Quit** is in **File** and **About Siderea Stack** is in **Help**. The shortcuts of all three systems are in [Accessibility](/guide/accessibility#keyboard).

## The workflow steps

The step bar in the middle of the toolbar lists the seven steps from raw frames to a finished file. The open step is
highlighted, a finished step shows a check mark instead of its number. Click any step at any time: the order is a
recommendation, not a requirement. The shortcuts are <kbd>⌥</kbd><kbd>⌘</kbd><kbd>1</kbd> to <kbd>⌥</kbd><kbd>⌘</kbd><kbd>7</kbd> / <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>1</kbd> to <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>7</kbd> (the **View** menu lists them).
In a narrow window only the open step shows its name. A project remembers the step that was open when you left it and comes back to it; without a project the window starts in **4 Linear**. The help button (an info icon) in the header of every step, and in the header of the inspector, opens the part of this help that explains that step or module. **Help → Siderea Stack Help** (<kbd>⌘</kbd><kbd>?</kbd> / <kbd>Ctrl</kbd><kbd>?</kbd>) opens the help at its start page. In the help window **Help → Back** and **Forward** go through the pages you looked at (the items are greyed out when there is none to go to), and **Find…** opens the search of the help.

| Step | What you do there | Check mark |
|------|-------------------|------------|
| **1 Frames** | Add frames, sort them into groups and sessions and leave frames out. The step fills the window, see [The Frames step](#the-frames-step). | never |
| **2 Analyze** | Measure the lights, find the bad ones (clouds, wind, tracking errors) and decide which stay in the stack. The step fills the window, see [The Analyze step](#the-analyze-step). | never |
| **3 Stack** | Check what the project would stack, decide on masters, set the options and start the run. The step fills the window, see [The Stack step](#the-stack-step). | never |
| **4 Linear** | Everything that should happen before stretching: [Debayer](/modules/debayer) (only for a single raw image), [Crop](/modules/crop), [Rotate](/modules/rotate), [Resample](/modules/resample), [Channel Shift](/modules/channel-shift), [Gradient Removal](/modules/gradient-removal), [Background Neutralization](/modules/background-neutralization), [Color Calibration](/modules/color-calibration), [Deconvolution](/modules/deconvolution). | a module of this step was applied to the open image |
| **5 Stretch** | Make the image visible: [Histogram Stretch](/modules/histogram-stretch), [Arcsinh Stretch](/modules/arcsinh-stretch), [Curves](/modules/curves), [Invert](/modules/invert). | a module of this step was applied |
| **6 Finish** | The final touches: [Luminance Combine](/modules/luminance-combine) (needs a second open image), [Saturation](/modules/saturation), [Green Removal](/modules/green-removal), [Noise Reduction](/modules/noise-reduction), [Unsharp Mask](/modules/unsharp-mask), [Star Reduction](/modules/star-reduction), [Remove Stars](/modules/remove-stars), [Recombine Stars](/modules/star-recombine). | a module of this step was applied |
| **7 Export** | Write the image of the active window as a file: choose format, stretch, size, name and folder and look at the result first, see [The Export step](#the-export-step). | the image was written with **File → Export TIFF (16 bit)…** or **Export PNG (16 bit)…** and has not changed since |

In the three processing steps the modules stand in the recommended order, each with its number, as tiles in rows of three. At the bottom of the
panel the button **Next: …** opens the next step. Opening another step closes the open module. Modules and check marks of
the processing steps refer to the image in the active window.

![Step 4 Linear: the Image section and the modules in the recommended order, the stacked image in its window](/images/step-linear.jpg)

![Step 6 Finish: the final touches](/images/step-finish.jpg)

**Editing a single image** (without stacking) starts at step 4: open the image with **Open** (or drop the file onto the window), and leave Frames, Analyze and Stack
alone. The **Image** section at the top of the panel of steps 4 to 6 shows the image on the canvas, see [The Image section](#the-image-section). Debayer is the first module of Linear for a raw image from a color camera.

## The Export step

Step **7 Export** writes the image of the active window as a file. The settings are in the column on the left; the area
on the right shows the picture the file will contain, with the stretch, the size and the [overlay](#the-overlay) already applied, and below
the format settings the size in pixels and the size of the file. The image windows are hidden while the step is open and come back when you
open another step. The step bar, <kbd>⌥</kbd><kbd>⌘</kbd><kbd>7</kbd> / <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>7</kbd> and the **Export** tile of the Image section open it; the file is written with the **Export…** button
in the **Destination** group. **File → Export TIFF (16 bit)…** (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>E</kbd> / <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>E</kbd>) and **Export PNG (16 bit)…** do not open the step: they ask for a file name and write the image as displayed.

![Step 7 Export: the settings on the left, the picture of the file on the right](/images/step-export.jpg)

| Setting | What it does |
|---------|--------------|
| **Presets** | One click for the usual cases. **Share**: JPEG, quality 90, long edge 2048 px, as displayed. **Archive**: FITS 32-bit float, linear, original size. **Print**: TIFF 16-bit, as displayed, original size. As soon as you change a setting, **Custom** is marked instead. |
| **Format** | FITS, XISF or TIFF with 32-bit float, TIFF or PNG with 16 bit, JPEG with 8 bit, see [Exporting](./file-formats#exporting). |
| **Quality** | Only for JPEG: 50 to 100 %. A higher value gives a larger file. |
| **Stretch** | **As displayed** writes the picture as the canvas shows it: the stretch of Auto-Stretch is baked into the pixels, and values are limited to 0–1. **Linear** writes the data as it is; most programs show it very dark. |
| **Size** | **Original**, a long edge of 4096, 2048 or 1024 px, or **Custom** with a number of pixels in the field **Long edge**. The short edge follows the aspect ratio. Siderea Stack never enlarges an image, and a raw single-color mosaic that is not yet debayered is never resized. |
| **Name** | The title of the image, with characters a file name cannot hold (`/ : \ * ? " < > \|` and control characters) replaced by "-", the same rule as for the names of masters. A name that is too long for a file name is shortened (a file name holds 255 bytes; umlauts and emoji take more than one). The extension is added from the format. <kbd>Return</kbd> in the field exports. |
| **Destination** | The `export` folder of the project (shown as **Project Folder**), or any folder you choose with **Choose Folder…**. Without a project the first export asks for a folder. |

The line below the settings gives the size of the picture in pixels and the size of the file. For FITS and XISF the file size is exact; for TIFF it is the pixel data plus a
few kilobytes, and for PNG and JPEG a rough guess marked **about**, because it depends on how much noise the image has. The picture is a reduced copy of the image, so it stays quick while you change settings; it can look a little softer than the file.

If a file of that name exists, Siderea Stack asks whether to **Replace** it, **Keep Both** (the new file gets a number) or
**Cancel**; <kbd>Return</kbd> answers **Keep Both**, so it never replaces a file by accident. After an export the button **Show in Finder** (Windows: **Show in Explorer**, Linux: **Show in Files**) shows the file. If the file cannot be written, a message names the reason. Siderea Stack remembers the settings you used last for the next time.

JPEG, 16-bit TIFF and PNG are written in the sRGB color space (single-channel images in a gray profile with the sRGB curve), so every program shows them like the canvas does. TIFF
32-bit is tagged linear.

### The overlay

The **Overlay** section of the Export step's column puts text, a border and logos onto the exported picture: the object's name and the nights it was
captured in, the equipment, a frame around the picture, your signature. Everything you set here shows live in the picture of the file, drawn by the
same code that writes the file, so what you see is what you get. The overlay belongs to the project and is saved with it; there is one overlay per project. The **Overlay** switch turns it on and shows its controls.

Only the formats made for viewing take an overlay: **JPEG**, **PNG 16-bit** and **TIFF 16-bit**. **FITS**, **XISF** and **TIFF 32-bit** are data formats
and are always written as they are; with one of them chosen the column says that this format takes no overlay. The overlay is part of the pixels, so it
cannot be removed from the file afterwards. The frame report never carries an overlay.

**Blocks.** The **Blocks** list holds what is drawn, from the top to the bottom of the list: the later a block, the further on top. **Add Text** and **Add Logo…** add a block and select it; **Move Block Up**, **Move Block Down** and **Remove Block** work on the selected block. A text block is added at the bottom left with the text `{Objekt}`, a logo at the bottom right.

**A text block** has a multi-line text field, the **Font** (the app draws with its own font, IBM Plex Sans, so the picture looks the same on every computer) and its **Face** (**Regular** or **Bold**), the **Size** as a percentage of the picture's height, the **Color** and **Opacity**, the **Line Spacing**, the **Alignment** of the lines
(**Left**, **Center**, **Right**), an optional **Shadow** and an optional **Outline** that keeps light text legible on a bright sky. Besides fixed words you can type placeholders
in braces; **Insert Placeholder** puts one at the cursor and shows what each one says right now for this project:

| Placeholder | Stands for |
|-------------|------------|
| `{Objekt}` | The object's name: from the header of the image, else from the first stacked light |
| `{Zeitraum}` | The months of the observation, from the capture dates of the stacked lights: "March 2025", "March and April 2025", "December 2024 and January 2025" |
| `{Gesamtzeit}` | The total exposure of the stacked lights in minutes: "220 minutes" |
| `{Kamera}` | The camera (`INSTRUME` of the first light) |
| `{Teleskop}` | The telescope (`TELESCOP` of the first light) |
| `{Filter}` | The filters of the stacked lights, separated by commas |
| `{Brennweite}` | The focal length from the header, "530 mm" |
| `{Datum}` | The first night of the observation, written out: "March 30, 2026" |

The names are German in every language, because they are the text you type. Upper and lower case do not matter. A line that names a placeholder the project has no value for loses the separators next to it
("{Kamera} · {Teleskop}" with no telescope becomes just the camera), and a line with nothing left is left out; a text with a typo in a name shows the typo. Frames you excluded from the stack do not count. An image that is opened on its own, without
frames in the project, fills the placeholders from its own header. The text is written in the language of the app.

**Position and size** are the same for a text and a logo block. The **Anchor** is a 3 × 3 grid of buttons: the block sits at the corner, the edge or the middle you pick, **Margin X** and **Margin Y** set its distance from the anchored edge
(for the centered direction of an anchor they move the block to the right and down). With a border, **Anchor to** chooses whether the grid refers to the **Picture** or to the **Whole Canvas**, border included, so a text can sit in the border.
All lengths (size, margins, border width, shadow and outline) are percentages of the picture's height, so the overlay looks the same in the preview, in a 2048 px file and at the original size.

**A logo block** is a picture from a PNG, JPEG or TIFF file of at most 2 MB and 16 megapixels, for example a signature or a logo with transparency. The file is stored in the project, so the project still has it on another computer. You set its **Height**,
**Opacity** and position; **Tint** paints every visible part of it in one color and keeps its transparency, handy for a black signature on a dark sky; **Choose File…** replaces the picture and keeps the rest. A file that is too large, has too many pixels or is no picture is refused with a message.

**Border.** The **Border** slider adds a frame around the picture, with its **Color** next to it. The picture is not cropped: the file grows by the border,
and the size under the settings includes it.

**Moving blocks on the picture.** Click a block in the picture to select it (it gets an outline in the accent color), or select it in the list. Drag a block to move it: this changes its margins, never its anchor, and the picture catches up a moment after you let go. With the picture focused
(click it, or press <kbd>Tab</kbd>), the arrow keys move the selected block in small steps, with <kbd>Shift</kbd> in large ones; <kbd>Tab</kbd> and <kbd>Shift</kbd><kbd>Tab</kbd> select the next and the previous block and go on to the next control after the last one.
Everything can also be set with the keyboard in the column. See [Accessibility](./accessibility#keys-that-need-the-focus).

#### Overlay presets

A **preset** is a saved overlay: blocks, texts, positions, border and logos. Presets belong to the app, not to a project, so one you made for a small object (large text, a lot of room around the object in the middle) or for a wide field is there in every project. The **Preset** menu at the top of the Overlay section lists them; **Starter** ships with the app and imitates four lines at the bottom left on a black border: the copyright, the object and the months, the telescope and camera, the total exposure and filters. Replace **© Your Name** in your own copy.

Choosing a preset puts its overlay into the project, which also remembers the choice and everything you change afterwards. While the project's overlay differs from its preset the line below the menu says **Changed**: **Update Preset** writes your changes into the preset, so every project that chooses it gets them (the **Starter** preset cannot be changed: duplicate it first), and **Reset** takes the changes back. **None** in the menu keeps the overlay as it is and forgets the preset.

The gear button next to the menu holds **Save as Preset…** (the project's overlay under a name you give; a name that is taken gets a number), **Rename…**, **Duplicate** (also for **Starter**), **Delete…** (projects that used it keep their overlay), **Import…** and **Export…**. Presets are plain JSON files with their logos embedded, so **Export…** and **Import…** carry a preset between your computers, whatever system they run. A file from a newer version of Siderea Stack, or with settings this version does not know, is still imported, and a message names what was ignored. Your own presets are kept in the `Siderea/OverlayPresets` folder inside the data folder of your system (macOS: `~/Library/Application Support`, Windows: `%APPDATA%`, Linux: `~/.local/share`).

### The frame report

Below the overlay the column has a **Frame Report** section (shown while a project is open). It writes a report on the frames that went into one
stack: a **PDF** for reading and printing (tagged for screen readers) and a **CSV** with the list of files for a spreadsheet. Every stack that
finishes saves a record of what went into it next to its result file in the `results` folder
(`<result>.frames.json`), so the report can be made at any time, also after you changed or removed frames, masters or
sessions. Stacks from before this feature have no record; the section says so and cannot write a report for them. Deleting a
result deletes its record, too.

| Setting | What it does |
|---------|--------------|
| **Stack Result** | The stack the report is about. With several filters every filter's stack has its own report with only its own lights and the calibration used for them. A stack without a record is listed as *(no report)*. |
| **Level** | **Overview** is one A4 page for a typical project: the project and the result, the nights it spans and the total exposure, tiles for the numbers of lights, flats, darks, bias and nights, a table with what was captured each night, and the calibration of each session as the window **Sessions and Calibration** showed it when the stack was made (own frames, shared, All Sessions, a finished master from the library or the project, without flat, missing; a round warning mark where that window warned, with the warnings listed below). A project with very many nights or sessions continues on further pages; a table that goes over a page break starts again with its heading and header, and no row is cut. A calibration table with more columns than fit on the page at a readable width (many filters and exposure times) is split into several tables, "Calibration (1 of 2)" and so on, each with the session column again. **Detailed** adds, from a new page, which calibration each group of lights got (for a flat or dark built from frames also the bias it was corrected with) and every file by night and type, one row each: capture time of day in UTC and in the project's time zone (the night's heading names the date; **+1d** or **−1d** marks a time on a later or earlier calendar day than the evening that names the night), exposure, filter, gain, sensor temperature, status (**Used**, **Reference**, **Skipped**, **Excluded**, **Session excluded**, **File not found**) and, where the Analyze step has stored them, FWHM, stars and score. The reason a frame was skipped stands in full under its row. Frames of another session than the night's own (the flats of All Sessions, say) are listed in a block of their own. The header of the table repeats on every page. |
| **Export Report** | Writes `<result> – Frames.pdf` and `<result> – Frames.csv` into the destination chosen above. If a file of that name exists, both get the same number ("… – Frames 2.pdf"); nothing is replaced. The file names always end in "Frames", also in the German app, so reports of one project sort together whatever the language. **Show in Finder** (Windows: **Show in Explorer**, Linux: **Show in Files**) shows the files. |

Nights are the nights Siderea Stack uses everywhere: a night runs from local noon to the next local noon, and the capture time of a camera RAW frame counts
as UTC, because its file carries the camera's clock reading without a time zone (the report marks these times with a dagger). The CSV always lists
every file, whichever level the PDF has. It is UTF-8 with a byte order mark and quoted as RFC 4180 asks; the columns are separated by commas and numbers have a decimal point. Text that a spreadsheet would read as a formula (a file name that starts with `=`, `+`, `-` or `@`) gets an apostrophe in front; numbers are not changed.

**The PDF is a tagged PDF (PDF/UA):** it has a language and a title, headings in order, real tables with column and row headers and a reading order a screen reader can follow; the fonts are embedded. A table that goes over a page break repeats its header on the next page. See [Accessibility](./accessibility#the-frame-report).

When the stack's reference frame was [solved](./analyze#what-is-in-the-image), the top of the report has a **Field** line with the centre of the picture (right ascension and declination), its size in degrees and the pixel scale, a line **Main objects** with up to five of the most prominent objects in the field in the language of the report (*M 42 · Orion Nebula*, *M 42 · Orionnebel*), and the name of the reference frame the solution comes from. A stack without a solved reference frame has no such lines; the CSV is not changed.

The report is written in the language of the app, and the writing runs in the background: **Export Report** shows a progress line until the files are there.

## The status bar

The status bar at the bottom of the window shows, from left to right: the name and size of the active image (or **No image**), what Siderea Stack costs your computer, a message about the last action (**Working…** while it is busy), the zoom, the position and values of the pixel under the pointer, and the desktop tiles, see [Desktops](#desktops). What it costs your computer is updated every two seconds:

| Value | Meaning |
|-------|---------|
| **CPU** | The load of Siderea Stack as a share of the whole processor; the number in brackets is how many cores it has (**CPU (12)**). All cores together: 100 % means every core is fully busy, so six busy cores of twelve read 50 %. It turns to the accent color when Siderea Stack keeps nearly every core busy (90 % and more). |
| **RAM** | The memory Siderea Stack currently holds. |

Hold the pointer over a value for an explanation. **Show system usage** in the
[settings](/guide/settings#status-bar) hides both values.

## Image windows

Every image you open (a file, an edit project or a finished stack) appears in a window of its own on the canvas. Open
the same file twice and you get two windows, which is the easy way to compare an image before and after an edit. Drop files onto the window or use **File → Open Image…**
(<kbd>⌘</kbd><kbd>O</kbd> / <kbd>Ctrl</kbd><kbd>O</kbd>); an image does not need a project.

The buttons in the title bar of an image window, from left to right:

| Button | What it does |
|--------|--------------|
| **Close** | Closes the window. If the image has edits that you neither exported nor saved as an edit project or session, Siderea Stack asks first. |
| **Minimize** | Shrinks the window to a small tile with a thumbnail in the bar at the bottom of the canvas. Click the tile to bring the window back to where it was; a click with the middle mouse button closes the window. |
| **Roll Up** | Shrinks the window to its title bar; the button then reads **Roll Down**. A double-click on the title bar does the same. |
| **Maximize** | Lets the window fill the canvas; the button then reads **Restore Size**. |

The title bar also shows the file name and the current zoom, for example "Fit · 11 %" while the image follows the window size, or "50 %" after you zoomed.

Drag the title bar to move a window and drag its edges or corners to resize it. Click a window to make it the active one:
it gets the colored frame, and the tool panel, the toolbar, **Undo**, the Export step and the status bar work on it. The first click only makes the window active; the next one works in the image. Making another window active closes the open module, because a module belongs to one image. The windows always stay on the canvas.

Everything also works without the pointer, through the menu **Window** (the windows are not separate system windows, so the
system's window commands do not reach them). With the focus on a title bar, the arrow keys move the window by 10 points (<kbd>Alt</kbd> and an arrow key by 1), and <kbd>Shift</kbd> with an arrow key changes its size instead. <kbd>⌘</kbd><kbd>W</kbd> / <kbd>Ctrl</kbd><kbd>W</kbd> (**File → Close Image**) closes the active image.

In the menu **Window**:

| Command | What it does |
|---------|--------------|
| **Stack Queue** | Opens the window of the [stack queue](/guide/stacking#stack-queue). |
| **Tile Windows** | Arranges all visible windows of the shown desktop side by side in equal cells. The toolbar button does the same. |
| **Cascade Windows** | Staggers the windows, each a little right of and below the one behind it. The toolbar button does the same. |
| **Sync Views** | A switch (checked while on, off at the start; it needs two windows). While it is on, every window of the shown desktop shows the zoom and the part of the image of the active one: zooming or panning the active window moves the others, and a window you bring to the front gives the others its view. Windows on other desktops keep theirs. |
| **Compare Windows**, **Link Compared Windows**, **Blink Compared Images** | See [Comparing windows](#comparing-windows). |
| **Next Image Window**, **Previous Image Window** | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>→</kbd> / <kbd>⌥</kbd><kbd>⌘</kbd><kbd>←</kbd> on the Mac, <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>→</kbd> / <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>←</kbd> on Windows and Linux (also <kbd>⌘</kbd><kbd>`</kbd> / <kbd>Ctrl</kbd><kbd>`</kbd> and, with <kbd>Shift</kbd>, backwards): make the next or previous visible window the active one. Repeating it visits every visible window. Below the commands the menu lists the images of the shown desktop by name; choosing one makes it active and brings it back from the minimized bar. |
| **Minimize Image** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>M</kbd> / <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>M</kbd>: shrinks the active window to the minimized bar, like the **Minimize** button. |
| **Move Image Window** | The submenu has **Left**, **Right**, **Up** and **Down** and moves the active window by 10 points: <kbd>⌃</kbd><kbd>⌘</kbd> and an arrow key on the Mac, <kbd>Alt</kbd><kbd>Shift</kbd> and an arrow key on Windows and Linux. Needs a window in its normal state (not rolled up or maximized). |
| **Resize Image Window** | The submenu has **Wider**, **Narrower**, **Taller** and **Shorter** and changes the size of the active window by 10 points: <kbd>⌃</kbd><kbd>⇧</kbd><kbd>⌘</kbd> and an arrow key on the Mac, <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>Shift</kbd> and an arrow key on Windows and Linux. <kbd>→</kbd> is wider, <kbd>←</kbd> narrower, <kbd>↓</kbd> taller, <kbd>↑</kbd> shorter. The window stays on the canvas and does not get smaller than its minimum size. |
| **Move Image to Desktop** | Moves the active window to another desktop: the submenu lists the other desktops and **New Desktop**. |
| **New Desktop**, **Desktop 1** … | Add a desktop and switch between them, see [Desktops](#desktops). |

The image window commands of this menu work in the steps that show the image windows (Linear, Stretch and Finish). On the Mac the menu also has the system's **Minimize**, **Zoom** and **Bring All to Front**, which act on the Siderea Stack window itself.

**File → Save Session…** saves all windows with their places, sizes, zoom and the steps of each image; **File → Open
Session…** (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>O</kbd> / <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>O</kbd>) adds the windows of a saved session to the ones that are open; the toolbar has buttons for both. See [Sessions](/guide/file-formats#sessions).
When you quit Siderea Stack, it asks first if the project has unsaved frame changes (**Save**, **Don't Save** or **Cancel**), if a stack is
running or frames are being added (quitting stops them), or if an image has edits that no export, edit project or session holds.
Return never picks the choice that throws something away.

### Comparing windows

**Compare Windows** (the toolbar button or **Window → Compare Windows**) puts the windows of the shown desktop into a **comparison**, with the active window as the lead; a second click ends it. It needs at least two windows. Under the title bar of every window in a comparison is a strip with the name of the image and these buttons:

| Button | What it does |
|--------|--------------|
| **Unlink** / **Link** | While the comparison is linked, its windows share the zoom and the part of the image shown (the same relative middle, so images of one size show the same pixels). Zoom or scroll in the active window and the others follow. **Unlink** lets every window go its own way; **Link** (in any window) puts them all on the view of that window again. |
| **Blink** | The window flips through the images of the comparison one after the other, at the zoom and position it has, so the differences jump out. The choice next to it sets how long each image stays: 0.5, 1, 1.5 or 2 seconds. <kbd>Space</kbd> holds the blink on the image shown (the button then reads **Paused**) and starts it again; <kbd>←</kbd> and <kbd>→</kbd> show the previous or next image. The button stops it. The title bar and the strip name the image shown, and the pixel readout is that of the image shown. The other windows stay as they are. Blinking ends when another window becomes the active one. |

The menu **Window** has the same as **Blink Compared Images** and **Unlink Compared Windows** / **Link Compared Windows** for the active window. A window leaves the comparison when you close it or apply a step in it (it no longer shows the image the others are compared with), and a comparison of one window is over.

### Comparing the variants of a stack

When a run stacked [variants](./stacking#stack-variants), the results of each filter, the project's own and its variants', open next to each other, tiled on the shown desktop, as a comparison with the buttons above. The strip of each of these windows names the variant the window shows (*Project* for the project's own assignment) and has one more button:

| Button | What it does |
|--------|--------------|
| **Use This Variant** | Makes the variant's calibration the project's and this result the active image. See [Stack variants](./stacking#stack-variants). The variant in use shows the tag **In use** instead, and **Discard Other Variants** deletes the results of the other variants. |

To bring a comparison back later, open the [Stack step](#the-stack-step), find the result in its **Results** list and choose **Open with Its Variants**; it opens the results of the same run for that filter side by side.

## Desktops

When one canvas gets crowded, spread the windows over several desktops, for example the stack and its stages on one,
the finished image and its comparisons on another. Each desktop is a canvas of its own with its own windows; the tool
panel, the toolbar and the status bar always work on the active window of the desktop you are looking at. Siderea Stack has
up to nine desktops and starts with one.

The desktop switcher sits at the right end of the status bar: one tile per desktop, the shown one in the accent color.
A dot on a tile means there are windows on that desktop. A desktop can have a name, such as "Stacking" or
"Color": its tile shows it next to the number, cut short with "…" if it is long, and the tooltip and the menu
**Window** show it in full. In the menu an entry reads number and name, for example
"2 · Stacking"; a desktop without a name is called "Desktop 2".

| To … | Do this |
|------|---------|
| switch to a desktop | Click its tile, press <kbd>⌃</kbd><kbd>⌥</kbd><kbd>1</kbd> to <kbd>⌃</kbd><kbd>⌥</kbd><kbd>9</kbd> on the Mac (<kbd>⌃</kbd><kbd>1</kbd> to <kbd>⌃</kbd><kbd>9</kbd> belong to macOS and its Spaces) or <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>1</kbd> to <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>9</kbd> on Windows and Linux (<kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>1</kbd> to <kbd>7</kbd> are the workflow steps there), or choose its entry in the menu **Window**, which has one entry for each desktop that exists. |
| add a desktop | Click the dashed tile with the plus, or choose **Window → New Desktop**. The new desktop is shown right away. The plus disappears at nine desktops. |
| name a desktop | Double-click its tile, or right-click it and choose **Rename…**. Type the name (up to 40 characters) and press <kbd>Return</kbd>; <kbd>Esc</kbd> leaves it as it was. An empty name removes the name, and the desktop is called "Desktop 2" again. |
| remove a desktop | Right-click its tile and choose **Remove Desktop**. The desktops behind it move up, so the numbers always follow the order. The last desktop cannot be removed. |

The right-click menu of a tile also has **Switch to …** and **New Desktop**.

If a desktop still has windows when you remove it, Siderea Stack asks where the images should go: to another desktop (the
one to its left is preselected) or **Discard Images**, which closes them. When some of those images have edits that you
neither exported nor saved as an edit project or session, the question says how many, because discarding loses
them. An empty desktop is removed without a question.

To move a window to another desktop, choose **Window → Move Image to Desktop** and the desktop, or **New Desktop** to put it on a new one. At nine desktops **New Desktop** is greyed out. The desktop you are looking at stays, and the window appears on the other one.

Opening a file or finishing a stack puts the new window on the desktop you are looking at. **Tile Windows**, **Cascade Windows** and **Compare Windows** only
affect the windows of the shown desktop. **File → Save Session…** keeps every window together with its desktop, plus
the number of desktops, their names and the one that was shown. **Open Session…** brings them back on their desktops when no image is
open; with images already open, all windows of the session are added to the shown desktop.

## Zoom and pan

Pinch on the trackpad to zoom (on Windows and Linux hold <kbd>Ctrl</kbd> and turn the mouse wheel; on the Mac <kbd>⌘</kbd> or <kbd>⌥</kbd> with the scroll zooms, too), or use the menu **View**. The commands and the toolbar buttons work on the active window:

| Command | macOS | Windows and Linux |
|---------|-------|-------------------|
| **Zoom In** | <kbd>⌘</kbd><kbd>+</kbd>, also <kbd>⌘</kbd><kbd>=</kbd> | <kbd>Ctrl</kbd><kbd>+</kbd>, also <kbd>Ctrl</kbd><kbd>=</kbd> |
| **Zoom Out** | <kbd>⌘</kbd><kbd>−</kbd> | <kbd>Ctrl</kbd><kbd>−</kbd> |
| **Fit in Window** (toolbar: **Fit**) | <kbd>⌘</kbd><kbd>0</kbd> | <kbd>Ctrl</kbd><kbd>0</kbd> |
| **Actual Size** (toolbar: **100 %**) | <kbd>⌘</kbd><kbd>1</kbd> | <kbd>Ctrl</kbd><kbd>1</kbd> |

**Zoom In** and **Zoom Out** step through fixed zoom levels (5, 10, 12.5, 25, 50, 100, 200 % and on up to 3200 %). The toolbar shows the zoom of the active window next to the buttons, and the status bar shows it too; the window's title bar reads **Fit · n %** while the image is fitted. A double-click on the image switches between **Fit** and 100 % around the pointer.
To move a zoomed image, drag it or scroll with two fingers (on Windows and Linux with the mouse wheel, with <kbd>Shift</kbd> for sideways).
From 100 % up the pixels are shown as hard squares, so you see the real data instead of a smoothed copy.

## Stacking

**3 Stack** in the step bar (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>3</kbd> / <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>3</kbd>) opens step 3, [Stack](#the-stack-step),
where you combine the frames of the open project into one image. The step works on the project and on the master
library, not on a list of its own. A project without lights builds only master frames there. See [Stacking](/guide/stacking).

## Projects

A project is the list of frames you collected for a stack, sorted into Lights, Darks, Flats and Bias (and Unsorted, for
frames Siderea Stack could not classify). These commands are in the **File** menu:

| Command | macOS | Windows and Linux |
|---------|-------|-------------------|
| **New Project…** | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>N</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>N</kbd> |
| **Open Project…** | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>O</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>O</kbd> |
| **Save Project** | <kbd>⌘</kbd><kbd>S</kbd> | <kbd>Ctrl</kbd><kbd>S</kbd> |

Frames are added in the [Frames step](#the-frames-step), with its buttons **Add Frames…** and **Add Folders…** or by dropping files and folders onto the step.

The **File** menu also has the commands for the open project, so you can reach them from any step: **New Stack…** (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>N</kbd> / <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>N</kbd>) opens the Stack step and **Review Frames…** (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>R</kbd> / <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>R</kbd>) opens the Analyze step with all lights. **Add Frames to Project…** (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>I</kbd> / <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>I</kbd>) and **Add Folders to Project…** (<kbd>⌥</kbd><kbd>⇧</kbd><kbd>⌘</kbd><kbd>I</kbd> / <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>Shift</kbd><kbd>I</kbd>) do what the two buttons of the Frames step do and then show that step, where the frames arrive. **Sessions and Calibration…** (only while the project has lights) and **Manage Sessions…** open their windows over the step you are in. **Import Master Frames…** puts finished bias, dark and flat frames into the master library. **Show Logs in Finder** (**Show Logs in Explorer** on Windows, **Show Logs in Files** on Linux) opens the project's `logs` folder. **Clear Project…** lists what it takes out and asks before it does anything: every frame and everything decided about them (sessions, chosen masters, the reference frame), the project's own master frames and the cache, except the undo history of the image windows. The frame files themselves, the results, the exports and the project's name and settings stay. It cannot be undone and is not available while a stack runs.

A project is a folder and takes its name from it. **New Project…** asks for the name and the place of the project folder in one file dialog and creates the folder with its subfolders; **Open Project…** takes a project folder. The project remembers where the frames are, it does not copy them; see
[Project folders](/guide/file-formats#project-folders). You see and edit the frames in the [Frames step](#the-frames-step).

The project looks after its windows by itself: a moment after you open, move or close an image window or change its steps, the open windows are saved with the project, and they come back when you open the project again. **Save Project** (and the **Save Project** button of the Frames step) also writes the changes of the Frames step: the frames, their groups, sessions and exclusions. The button is only available while there are unsaved frame changes, which the text *Unsaved changes* next to it tells. When you leave a project (opening another one, **Switch Project…** or quitting), the frames are saved first.

### The start dialog

Siderea Stack shows the start dialog when you start it, and whenever no project and no image is open. You can start working in two ways: open a project, or open an image without a project.

- **Continue Last Project** opens the project you used last, with one click. If its folder is gone, the button offers
  the next project on the list instead.
- **New Project…** asks for a name and a place and creates the project folder there.
- **Open Project…** opens a project folder you choose.
- **Open Image…** opens an image without a project and gives way to it.
- **Recent Projects** lists the last ten projects with their names and folders. A click opens one without asking for
  the folder again. A project is dimmed when its folder can no longer be found (deleted, or on a drive that is not connected); remove it from the list with the × button.
  Each entry shows the date you last opened the project on its right.

The version stands at the top. Where the window is wide enough, a column on the right shows **New in** the
current version, with its highlights from the [What's new](/whats-new) page and a **See All Changes** link that opens it.

In the menu, **File → Open Recent Project** offers the same list and **File → Switch Project…** saves the open project
and brings the start dialog back. Opening or creating another project saves the open one first, too. An image you open
with **File → Open Image…** while a project is open goes with that project, so its exports go to the project's `export` folder; switching the project closes all
images, and if one has unsaved edits, Siderea Stack asks first. While a stack runs you cannot switch projects: **New Project…**, **Open Project…**, **Open Recent Project** and
**Switch Project…** then show a message instead of acting; cancel the run or let it finish first.

### Adding frames

**Add Frames…** (in the Frames step) opens a panel where you choose FITS or camera RAW files. **Add Folders…** opens a panel for folders only, where you can select several at once; the frames in all of them, including their subfolders, are added. You can also drop files and folders from Finder (Windows: Explorer, Linux: your file manager) onto the Frames step; folders are
searched including their subfolders and other files are ignored. Siderea Stack reads only the file headers and puts every frame
into a group:

1. by its `IMAGETYP` keyword, if it has one;
2. otherwise by the name of its folder or the folder above it, such as `Darks` or `Flats`. The names are the same as in
   the [Stack step](/guide/stacking#adding-frames);
3. frames that say nothing at all go to **Unsorted**, so you can see which frames still need a decision. Frames in
   **Unsorted** are not stacked, and the checks remind you of them.

The [Stack step](/guide/stacking) stacks the frames of the same project, sorted the same way.

A file that is already in the project is not added a second time, even if you choose it twice, for example once
directly and once through its folder, or through a symbolic link. Links inside a folder are followed: a link to a file
adds that file, a linked folder is searched like any other. Hidden files and folders are skipped. Dark flats are not supported yet and are reported, like files that are not FITS or
camera RAW files or cannot be read: after the import, a message lists the first of them with the reason.

Large folders take a while. The bar of the Frames step shows **Adding frames** with the number of files read so far and the number
found. The × button next to it (**Cancel Adding Frames**) stops the import; the frames read until then stay in the project.

### The Frames step

Step **1 Frames** uses the whole window instead of a tool panel and the canvas. The image windows and the history strip
are hidden while it is open and come back when you open another step. It has two parts: the sidebar on the left and the
table of frames with its preview next to it. The step is for collecting and sorting: add frames, put them into groups and
sessions, leave frames out of the stack. Looking at the frames and judging them is the job of the
[Analyze step](#the-analyze-step).

![Step 1 Frames: the sidebar with sessions and groups, and the table of frames](/images/step-frames.png)

**The preview** next to the table (below it by default) shows the frame you select for a first look. Frames are shrunk for it (a Bayer mosaic is debayered, camera RAW is read as sensor data). The **Auto-Stretch** switch in the preview's bar turns the stretch on or off; it holds for every frame you select next, in this step only. With no frame, several frames or a missing frame selected, the preview says so. A double click on a row still opens the frame as an image.

The four icons at the right of the preview's bar move it: **left of the table**, **right of it**, **above** or **below** (the default); Siderea Stack remembers the choice. Click or drag on the preview to open the **loupe**, as in the [Analyze step](#the-analyze-step): a marker shows the magnified pixels and a panel in a corner shows them from the full-resolution frame, with the **Stars** or **Preview** view and a zoom of 2×, 4× or 8×. The arrow keys move the loupe while the preview has the focus. The loupe stays at the same spot when you select another frame; <kbd>Esc</kbd> or the close button closes it.

**The bar on top** has the buttons **Add Frames…**, **Add Folders…** and **Save Project** (available while the project has unsaved changes, which the text *Unsaved changes* next to it tells; the same goes for **File → Save Project**), the **Undo** and **Redo** buttons of the project, **Locate Missing Frames…** while frames are missing, then the counts of what the table shows, such as
"126 frames · 2 sessions · 1 marked · 0 excluded" (*marked* is what the [analysis](/guide/analyze) found), and **Next: Analyze**,
which opens step 2. The help button of the step sits next to it. A click on a session, a group or **All Frames** in the sidebar changes which frames the table shows. While frames are added, the bar shows **Adding frames** and the progress.

**The sidebar** has these parts. Below the headings you choose which frames the table shows:

- **Sessions** lists **All Frames** first (it shows everything and is selected when you open the step), then the automatic sessions (one for each capture night), the sessions you made yourself and *No Date*, and last *All Sessions*, each with
  its number of frames, see [Sessions](#sessions).
- **Groups** lists Lights, Darks, Flats and Bias, and Unsorted as soon as a frame is in it. Each kind of frame has its own
  color and icon: Lights are yellow, Darks violet, Flats cyan and Bias green. Unsorted stays neutral.
- The buttons **Manage Sessions…** and **Sessions and Calibration…** open the two windows of the same names, see [Sessions](#sessions).
- **Project** holds **Project Masters** and **Master Library**. Choose one and it fills the middle of the step instead of the table, see [Master library](#master-library).

A click on a session or a group shows just that one; <kbd>⌘</kbd>-click / <kbd>Ctrl</kbd>-click adds it to the ones shown or takes it out, and a
click on the only one shown goes back to all. A session and a group combine: the entry *20 Apr 2026* and the entry
*Flats* show the flats of that night. Which entries are selected is not saved in the project.

The stacks a project has made are not in this step: they are the **Results** list of the [Stack step](#the-stack-step). **Project Masters** lists the master frames in the project's `masters` folder, by type; a stack saves the masters it
builds there, named after the [Master Names](/guide/stacking#settings); the tag **In use** marks the one the project uses;
the × button deletes the file after asking, and if the project uses it, the question says so and the project builds that
master from its frames again. **Master Library** lists the masters of all projects, see
[Master library](#master-library). Accepting or declining a master for the project, per dark exposure time and per flat
filter, is done in the [Stack step](/guide/stacking#masters-from-the-project-and-the-library).

**The table** has one row per frame. Click a column heading to sort by it, click again to reverse; frames without a value
(no exposure time, say) always come last. Without a sort the frames are ordered by group, then session, then
time of capture.

| Column | Shows |
|--------|-------|
| **File** | The file name; a missing file is struck through. |
| **Status** | A check mark for a frame that was measured and is fine, a red warning for a frame the [analysis](/guide/analyze#when-a-frame-is-marked) marked, with the worst reason (*FWHM 40 % above the median*), *Kept anyway* for a marked frame you keep, a warning for a frame that a warning of the [Checks](./stacking#checks) names, such as a different gain or size (the message is the text, and a tooltip), *Skipped:* and the reason for a frame the last stack skipped, *Excluded* or *Session excluded*, *File not found*, or the reason a file could not be read. The status only reads the stored measurements and never starts a measurement; a frame that has none shows nothing yet. When several apply, the first in this order wins: not found, skipped, session excluded, excluded, could not be read, marked, kept anyway, check warning. |
| **Session**, **Time** | The session and the local time of capture from `DATE-OBS` (a dash without one). The hour that repeats when the clocks go back shows its zone, so the two 02:40 of that night differ (*02:40 CEST*, *02:40 CET*). Flats, darks and bias that belong to all sessions or to several have the date in front (*19 Apr 2026 18:00*), because no night tells the day. A camera RAW frame carries a dagger (*22:00 †*): its time is the camera's clock, not UTC, and the tooltip says so. Frames are ordered by the real moment of capture, a RAW frame taken at 22:00 camera time before a FITS frame taken at 21:30 UTC when the project's zone is Berlin in summer; the clock of a RAW frame is read in the project's time zone for that. |
| **Group**, **Filter**, **Exposure**, **Gain**, **Temp.** | From the header. A value the header does not give is a dash. |
| **Tile** | Only in a project that stacks a [mosaic](/guide/stacking#mosaic): the tile a light belongs to. |

Excluded frames and missing frames are dimmed. The skipped mark disappears when the next stack starts, when you remove the
frame or open another project. Marks of the checks follow the current checks, change with the project and are not saved.

Click a row to select a frame; <kbd>⇧</kbd>-click selects a range and <kbd>⌘</kbd>-click / <kbd>Ctrl</kbd>-click adds or removes one. With the keyboard, <kbd>↑</kbd> and <kbd>↓</kbd> move the selection (with <kbd>Shift</kbd> they extend it), <kbd>Page Up</kbd>, <kbd>Page Down</kbd>, <kbd>Home</kbd> and <kbd>End</kbd> jump, <kbd>⌘</kbd><kbd>A</kbd> / <kbd>Ctrl</kbd><kbd>A</kbd> selects all frames shown and <kbd>Return</kbd> opens the frame, like a double click.

**The context menu** of a frame acts on the selected frames, or on the one you click if it is not selected. Open it with a right click, or with the menu key (<kbd>Shift</kbd><kbd>F10</kbd>) while the table has the focus. The menu bar has the same commands as the menu **Frame** while the Frames step is open, with shortcuts (listed in [Accessibility](/guide/accessibility#keyboard)); they act on the selected frames and say **No Frames Selected** when there are none. The context menu offers:

- **Move to …** (one entry per group) puts them into another group. You can also drag the selected frames onto a group in the sidebar; the group
  lights up while they are over it. Moving is useful when `IMAGETYP` was wrong or missing, in particular for the frames in
  **Unsorted**.
- Under **Session** (lights) you put them into another session, under **Sessions** (flats, darks, bias) you assign them to one or more sessions, see [Sessions](#sessions). In a mosaic project a **Tile** heading puts lights into a tile by hand.
- **Exclude from Stack** / **Include in Stack** leaves them out of the stack or takes them back. An excluded frame stays in
  its group and in the project; its context menu offers **Include in Stack**. Stacking, the checks and the master
  suggestions leave excluded frames out, and the Stack step counts only the frames that are stacked, with the excluded
  ones in brackets. The file itself is never changed or deleted, and **Save Project** keeps the choice.
- **Keep Anyway** / **Remove Keep** keeps a frame in the stack that the [analysis](/guide/analyze#exclude-all-marked-and-keep-anyway) marked, or takes that back.
- **Review Selected Frames** (several lights) opens the [Analyze step](#the-analyze-step) with only the selected lights in its table.
- **Open as Image** (one frame) opens the frame as an image window on the canvas, exactly as if you had dropped the file onto it, and switches to
  step 4, so you can look at it closely and process it. RAW files are developed like any opened RAW file. A double click on a frame (or <kbd>Return</kbd> with it selected) does the same.
- **Show File Header…** (one FITS or XISF frame) opens the complete header of the file in a window, see [The Image section](#the-image-section).
- **Show in Finder** (Windows: **Show in Explorer**, Linux: **Show in Files**) shows the selected files in the file manager; files that are missing cannot be shown there.
- **Locate Missing Frames…** appears while frames of the project are missing, for example after you moved the folder or the drive (also as a button in the bar on top). Choose the folder they are in now: Siderea Stack looks in it and its subfolders for every missing frame by file name (the folders the file sat in make a match surer) and links the ones it finds again, with their group, session and exclusion kept. A name that fits several files equally well is left alone. The bar says how many were found and how many are still missing; **Undo** takes it back.
- **Remove from Project** takes the frames out of the project. The files stay on disk. There is no confirmation, but
  **Undo** (<kbd>⌘</kbd><kbd>Z</kbd> / <kbd>Ctrl</kbd><kbd>Z</kbd>) brings the frames back, see [Undo in the project](#undo-in-the-project).

Files and folders dragged from Finder (Windows: Explorer, Linux: your file manager) onto the step are added like with **Add Frames…**.

A frame whose file Siderea Stack could not find when it opened the project is shown with its name struck through, the status
"File not found" and a warning mark. You can move and remove it like any other frame. If you save the project it is
kept; once the file is back, adding it again makes it a normal frame.

#### Sessions

A **session** is one night of capture **of your lights**. Siderea Stack sorts the lights into sessions by their capture date (`DATE-OBS`), so
lights taken on several nights are kept apart in the sidebar. A night runs from noon to noon, in the **time zone of the project** (a new project gets the time zone of your computer; change it under **Manage Sessions…** with the **Time Zone** menu, for example for a remote observatory):
frames taken at 22:00 and at 03:00 the next morning belong to the same night, and 12:00 starts the next one. A session is
named after the evening it began, such as *20 Apr 2026*. Lights without a readable `DATE-OBS` go to the session *No Date*; a `DATE-OBS` that ends in `Z` or a zero offset (`+00:00`) is read as UTC, but one that names another time zone (such as `+02:00`) counts as not readable, because it is meant to be UTC. A night in which you only took flats, darks or bias is **not** a session.

A light is in exactly one session. **Flats, darks and bias are in no session of their own.** Until you assign them, they are in
**All Sessions**, which serves every session you have now and the ones you add later, because a flat or dark library does not depend
on the night. You can assign them to one session or to **several**: they then count for each of these sessions and for no other. The sidebar lists the
automatic sessions from the oldest, then sessions you made yourself, *No Date*, and All Sessions last; a frame assigned to several sessions is listed
under each of them. [Stacking](./stacking#sessions) calibrates every session with the flat, dark and bias assigned to it (or the ones of
All Sessions) and stacks all sessions together. Filters are never mixed: lights only get flats of their filter, however the flats are assigned.

To change the session of lights, select them and open the context menu; under the heading **Session** it lists:

- Each session of the project; a check mark shows the one all selected lights are in. A light is in one session, so a click moves them there.
- **New Session…** asks for a name, makes an empty session with that name and puts the frames into it.
- **Back to Automatic Session** takes back your choice, so the lights follow the rule above again.

To assign flats, darks or bias, select them and open the context menu; under the heading **Sessions** it lists:

- **All Sessions** at the top; a check mark shows that every selected frame is in it. Choosing it takes back any assignment.
- Below it every session of the project is listed with a check mark for each one **all** selected frames are assigned to, and a dash for one only some of them are
  assigned to. A click on a session adds it to the frames, or, when all of them have it, takes it out again. Click two sessions to assign
  the frames to both. Take out the last one and the frames are in All Sessions again.
- If the selection contains a light, the menu is the one for lights: each frame goes into the one session you click.

In the Stack step the flat cell of the [session overview](./stacking#the-session-overview) has the same menu for the flats of its filter.
The window [Sessions and Calibration](./stacking#sessions-and-calibration) shows all sessions against their flat, dark and bias at once and does the same
assignments in a popover per cell. Open it with the button **Sessions and Calibration…** in the sidebar. Without light frames the button is off, and its tooltip says why.
The window [Manage Sessions](./stacking#manage-sessions) lists the sessions of your lights with their numbers, calibration and a note, and renames, merges, excludes and deletes them in one place.
Open it with the **Manage Sessions…** button under the sessions in the sidebar or with **Manage Sessions…** in the context menu of a session.

Changing a session marks the project as changed; the files are not touched. A night without lights disappears from the
list. A session you made yourself stays, empty, until you delete it.

**The session menu.** Right-click a session in the sidebar to manage the whole session, with its frames in all groups:

- **Rename…** asks for a name that replaces the date in titles and in the names of masters. The field starts with the name
  you gave before; a night without one shows its date in grey instead, so the date is not mistaken for a name. An empty name
  goes back to the date. The session keeps its identity, so nothing in the stacking cache is calculated again. *No Date* and *All Sessions*
  cannot be renamed.
- **Merge Into** lists the other sessions and moves all frames of this session into the one you choose. The session then
  disappears, and a session you made yourself is deleted. *Back to Automatic Session* on those frames undoes it for each frame.
  Flats, darks and bias assigned to several sessions get the session you merge into in its place (once, if they had it already).
  What you decided for the session follows its frames where the session you merge into has not decided itself: a master you
  accepted or declined for it, and running its lights without a flat. Where it has, its own decision stays, and the rest is dropped.
  Running without a flat follows only where the session you merge into has no flat for that filter; if it has one, its lights keep it and the choice is dropped.
  Deleting a session you made yourself drops its decisions as well.
- **Exclude from Stack** leaves the whole session out of the stack: its lights, and the flats, darks and bias you assigned **only** to it.
  Calibration frames that are also assigned to a session you still stack stay and serve that one. The frames themselves are not marked as excluded,
  so **Include in Stack** brings back exactly what was there. The session
  is shown dimmed and struck through, its frames say *Session excluded*. Darks and bias in All Sessions still serve the other
  sessions. The Checks, the session overview and the frame counts of the Stack step follow what is stacked.
- **Delete Session** removes a session you made yourself while no light is in it. Flats, darks and bias assigned to it leave it: a set of
  sessions loses this one, and frames that were assigned only to it are in All Sessions again.

*All Sessions* has no menu. *No Date* can be excluded and merged, but not renamed. The same actions, plus a note for each session, are in the window
[Manage Sessions](./stacking#manage-sessions); **Manage Sessions…** at the end of the session menu opens it on this session.

### The Image section

The tool panel of steps 4 to 6 starts with the **Image** section. Click its
header to close or open it; it is open when you start Siderea Stack. It starts with four square tiles in one row: **Open**, **Export**, **RAW** and **GraXpert**. Hover a tile to see its full name: **Open Image…**, **Export…** (opens the
[Export step](#the-export-step)) and **Open in GraXpert**. **Open** does the same as **File → Open Image…**, **Export** the same as the step bar's **7 Export**
(it needs an image), **Open in GraXpert** does the same as **Image → Open in GraXpert**: it hands the image to GraXpert and takes the result back as a history step, see [Open in GraXpert](/guide/graxpert). The tile **RAW** is greyed out and does nothing. The tiles are greyed out while Siderea Stack is busy, and **Open in GraXpert** also while it cannot run.
Below the tiles are the facts about the current
image: the file name, its size, whether it is mono or RGB, and what the file
header says: the Bayer pattern, exposure time, gain, sensor temperature, filter, observation date (`DATE-OBS`) and
frame type. A value the image does not have is not listed. Without an image the section shows no facts; the tiles to open one stay.

**File → Show File Header…** (<kbd>⌘</kbd><kbd>I</kbd> / <kbd>Ctrl</kbd><kbd>I</kbd>) opens the complete header of the image's file (FITS or XISF) in a window: every card in file
order with keyword, value and comment, including `COMMENT` and `HISTORY` cards and keywords Siderea Stack does not use. The window has a
search field (<kbd>⌘</kbd><kbd>F</kbd> / <kbd>Ctrl</kbd><kbd>F</kbd>) that narrows the lines to those whose keyword, value or comment contains the text, and
**Copy**, which puts the shown lines on the
clipboard, one card per line with keyword, value and comment separated by tabs. <kbd>Esc</kbd> clears the search and, with the field empty, closes
the window. Cards are shown as they are written: a `HIERARCH` keyword and a long string continued over `CONTINUE` cards
appear as raw lines, not as one combined value. The command is unavailable for an image that has no file (a stack) or whose file is not FITS or XISF. The same command is
in the context menu of a frame in the [Frames step](#the-frames-step), so you can look into a file without opening it.

### The Analyze step

Step **2 Analyze** fills the whole window like Frames. It measures every light at full resolution (stars, FWHM, roundness, signal, sky background), draws the
values of a night in a chart, lists them in a table next to a preview of the shown frame, and marks the frames that stand out against the others of
their filter and exposure time, with the reason. **Exclude All Marked** leaves them out of the stack, **Keep Anyway** keeps one you want; nothing happens by itself.
The measuring starts when you open the step and goes on in the background; **Next: Stack** opens step 3. **Review Selected Frames** in the context menu of the Frames step opens the step with only those lights. All of it is described in [Analyze frames](/guide/analyze).

### The Stack step

Step **3 Stack** fills the whole window and stacks the open project. It shows what the run would take (the frames per group
and filter, with **Edit in Frames** back to step 1), the checks, the sessions and the masters with **Use**, **Decline** and **Reset**,
and has the settings, the cache (sizes and **Clear Cache**) and the **Start Stacking** button. Once a run was started, the progress,
the log and the outcome of the run are shown below, and the **Results** list holds the stacks saved in the project's `results` folder, newest first, each with its name, date and size; a
finished stack is saved there automatically, and a click opens it; **Delete Result** deletes the file from the disk after
asking. After a stack, **Next: Linear** opens step 4 with the result. The run goes on when you
open another step. **Stack Queue…** and **Window → Stack Queue** open the queue of projects. All of it is described in [Stacking](/guide/stacking#the-stack-step).

## Master library

Siderea Stack can keep finished master bias, dark and flat frames for good, so you build them once and use them in later
sessions. **Import…** on the **Master Library** page of the Frames step (also **Import Master Frames…** when the library is empty) opens a panel where you choose one or more FITS files. A file is accepted if
its header says `MASTER = T`, which Siderea Stack writes into the masters it builds, and `IMAGETYP` is Bias, Dark or Flat. Siderea Stack copies
the file into its library; your original stays where it is. Files that are no masters are not imported, and after the
import a message lists the first of them with the reason.

For each master the library remembers its type, the camera (`INSTRUME`), gain, sensor temperature, exposure time, image
size, the filter (flats), the date it was built and the number of frames it was built from. The lists in **Project
Masters** and **Master Library** mark each master with a badge for its type (Bias, Dark or Flat) in the color of that group in the Frames list, and show the night the frames were captured in (*Night of 20 Apr 2026*, from `DATE-OBS`, read like the proposed
master name and the [sessions](#sessions)), and the day the master was built (*Created 9 Sep 2001*) only when the header has no capture date. Older masters do not name the
camera or the number of frames; these stay empty. By default the library is the `Masters` folder in the data folder of Siderea Stack; you can keep it in another folder, on an external drive for example, with **Choose…** on the **Master Library** page or in the [settings](/guide/settings#master-library). **Reset** goes back to the default folder. Besides importing, a stack can add the
masters it builds to the library: turn on **Add new masters to the library** in the
[stacking settings](/guide/stacking#settings). A project with only darks, flats or bias builds just the masters, see
[Building masters without lights](/guide/stacking#building-masters-without-lights).

### Viewing the library

The entry **Master Library** under **Project** in the sidebar of the Frames step lists the library by type: Bias, Darks and Flats, each with its count. A type without masters is not shown. For
each master you see:

- its name (the file name it came with, unless you renamed it) and, if the open project uses it, the tag **In use**;
- exposure time, gain and sensor temperature, for example "180 s · g120 · −10.1 °C"; file names, folders and the cache
  always keep the point, like `master-dark-0.05s.fits`;
- the filter (flats), the camera, the number of frames it was built from and the night its frames were captured in (*Night of 20 Apr 2026*: the
  night of the earliest `DATE-OBS` among them in the project's time zone, or in UTC for a master made from camera RAW frames; *Created …* with the day it was built if the header has no capture date). Whatever the
  header does not say is left out.

Click a master to select it. **Rename** (the button, a double-click or <kbd>Return</kbd> on the master) edits the name in place: <kbd>Return</kbd> saves, <kbd>Esc</kbd>
cancels, and an empty name is ignored. It only changes the name Siderea Stack shows; the FITS file is not touched.
The × button (**Delete**) asks first, because it removes the master from the library for good and cannot be undone. If the open
project uses the master, the question says so, and the project then builds that master from its frames again. Your original file, if you imported one, is never touched. **Delete Library…** at the top of the page removes the whole library after asking.

### Moving a project master into the library

In the **Project Masters** list, the button **Move to Master Library** on a master moves it into the **Master Library**: it is copied there with its name and the validity you set, and only when that worked is the file deleted from the project's `masters` folder. If the project used the master, it uses the library's one from then on, so you do not need it in the project any more. If the library already holds a copy, the project's file is just removed. **Add to Master Library** copies the master and leaves the project's file where it is; a master the library holds a copy of shows the tag **In Library**.

### Validity of a master

Every master, in the **Master Library** and in the **Project Masters**, has a period of nights it is valid for: from one night to another, each end open (**Unlimited**). The line under the master says it in words (*Valid without limit*, *Valid from 20 Apr 2026*, *Valid from … until …*); click it, or click **Validity…** on the master, to change it. The dialog has **From** and **Until** with the choice **Unlimited** for each, and **Use Standard** to go back to the default.

- **Darks and bias** are valid without limit by default, because they hold for a camera for good. When you take new ones, set an **Until** night on the old ones: they then stay in the list but are not suggested for later nights.
- **A flat** is valid from the night it was taken in, without an end, because it holds as long as the optics stay as they are. When you change the optics (a new filter, a cleaned sensor, a refocused lens), set an **Until** night on the old flat.
- A night is the evening a session began on, in the project's time zone, the same night the Sessions are counted in.

A master is only **suggested** for the sessions whose nights all lie in its period, in the [Sessions and Calibration window](./stacking) and in the Stack step. A master whose period misses a night is listed as one that does not fit, with the reason (*Valid until 31 Mar 2026, the lights are from the night of 20 Apr 2026*), and you can still choose it by hand; the Stack step then warns that it does not fit. Lights without a date in their header leave the validity out of the check. For a Project Master the period is kept in `validity.json` in the `masters` folder of the project. A project master that a stack run builds again under the same name replaces the old file and goes back to the standard validity of its kind; set the period again if you still want a limit.

Without masters the section says "No masters" and tells you how to get some: the button **Import Master Frames…**, or
**Add new masters to the library** in the Stack step. Below the list, **Import…** opens the same import panel, and
**Go to Stack** switches to the Stack step, where suggestions are accepted or declined.

### Matching masters

For the lights of a project Siderea Stack can look for fitting masters in the project and the library, so darks and flats need not be
stacked again. It compares what the headers say with the lights of the project: their most common gain (or ISO, if they name no gain), their mean sensor temperature, the size of the first light, and the camera they name.
It does that for each master the lights need: a dark is compared with the exposure time of the lights it is for (each exposure time has its own
row), a flat with the filter of its lights (each filter has its own row).

| Master | Has to match |
|--------|--------------|
| Dark | gain, sensor temperature (within 2 °C), exposure time (within 1 %) |
| Flat | filter, gain, image size |
| Bias | gain, image size |

Where neither the master nor the lights name a gain, the ISO takes its place in this table; a gain is never compared with an ISO. A master built from DSLR frames remembers its ISO in the library; masters added before that version do not, and their ISO counts as not named.

- The candidates are the masters of the project's own `masters` folder and those of the library. The result names where
  each one comes from, **Project** or **Library**.
- A master dark that has its bias removed may have another exposure time, because Siderea Stack scales it. It needs a bias for
  that: bias frames in the project or a master bias that you accepted for it.
- The filter of a flat is compared with the filter of the lights it is for; if they name none, with the filter of the
  project's own flats.
- The camera (`INSTRUME`) is compared for all three types, ignoring upper and lower case. A master from another camera
  does not fit if the master and the lights both name a camera. If the lights name none, the camera is not compared at
  all; if only the master names none, it counts as not compared (next point).
- A value that the master or the lights do not name is not compared, and such a master ranks behind the ones that do.
- Several fitting masters are ranked: the closest to the lights first, then the newest. For a master that does not fit,
  Siderea Stack knows which values differ.

A project remembers, for bias, dark and flat separately, whether you accepted a master from the project or the library
or declined to use one. The choice is saved in the project; older projects simply have none. A master that is assigned to
a project replaces the **Master Bias**, **Master Dark** or **Master Flat** step of a stack for that type: those frames
are not combined again, and the master from the project or the library is used as if it had just been built. You accept or decline a
master in the **Masters** block of the [Stack step](/guide/stacking#masters-from-the-project-and-the-library).
## Module icon colors

The icons of the modules are drawn in color, in the tiles of the tool panel, in the entries of the history strip and in the header of the inspector, where the icon stands in front of the module's name. Invert stays monochrome, and so do the toolbar, the menus and every icon that is not a module's. The colors follow the Appearance you chose.

| Color | Means |
|-------|-------|
| Red, green, blue | The color channels, and the red, green and blue cells and dots of a sensor or a saturation control |
| Yellow | Stars (**Star Reduction**, **Remove Stars**, **Recombine Stars**) |
| Teal | The part of a geometry module that moves: the corner of **Crop**, the arrow of **Rotate and Flip**, the arrows of **Bin and Scale**, the picker line of **Background Neutralization** |
| Amber | The brightness curve of a stretch or of **Gradient Removal** |
| Violet | Fine detail: the rays of **Noise Reduction**, the pupil of the eye in **Unsharp Mask**, the frame of **Deconvolution** |
| Blue to orange | The background of **Gradient Removal**: the sky and its glow |

The open module's tile keeps these colors: only the plain parts of its icon change with the tile, the colors do not turn to the accent color.

## Parameters

Every slider has a number field next to it. It shows four decimals, one decimal for parameters that reach 100
or more, and whole numbers for lengths in pixels. Type a value for precise work; use the slider for a quick feel.
For parameters with a very large range of values (for example Stretch) the slider works logarithmically, so
small values get as much room as large ones; the number field always shows and accepts the real value.
**Reset** puts all parameters of the open module back to their defaults. A module that takes a mask has a **Mask** choice below its controls, see [Masks](/guide/masks).

The preview updates while you drag a slider. It is calculated on a reduced copy of the image, so it stays
responsive; **Apply** always calculates at full resolution. If the preview cannot be calculated, the reason appears as a line of text
in the inspector; while it is being calculated the line says **Previewing…**. Whether the live preview is on for a new image and the size of the reduced copy are set under [Live preview](/guide/settings#live-preview) in the settings.
A size given in pixels (for example an erosion size of 1 px) can be smaller on the reduced copy than the module allows;
the module then rounds it up, so the preview shows more of the effect than **Apply** will. A note says
so when that happens.
A module whose effect depends on the size of the pixels, [Deconvolution](/modules/deconvolution), is previewed differently: at full resolution on the part of the image you see, drawn over the rest.

When you zoom in beyond the reduced copy, [Background Neutralization](/modules/background-neutralization) is also calculated at full resolution on the part you see, and drawn over the reduced preview. What the module measures on the whole image (the background levels) is measured once, so the part shows what **Apply** gives. The sharp part follows when you scroll or zoom and appears a moment after you stop.

### Before and after

While a live preview is shown, the buttons **After** and **Before** in the header of the inspector choose what the active image window shows: **After** is the live preview, **Before** is the image as it is now. Both are drawn at the same size and place, so you can compare every pixel, also when you zoom in or scroll; switch between them to see the change. Both buttons are greyed out while there is no preview picture. The preview is gone as soon as the module is closed, or you apply or
undo a step.

## History and undo

Each applied module adds a step to the history. **Undo** (<kbd>⌘</kbd><kbd>Z</kbd> / <kbd>Ctrl</kbd><kbd>Z</kbd>) removes the last step,
**Redo** (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>Z</kbd> / <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>Z</kbd>) puts back the step you removed last; applying a new module ends what
could be redone. In a text field the same keys undo and redo the typing instead. The original file on disk
is never changed.

**View → History** (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>H</kbd> / <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>H</kbd>) shows or hides the history strip below the image; Siderea Stack remembers the choice. Undo and Redo keep working with the strip hidden.

### Copy steps to another image

To treat several images the same way, for example to crop the luminance and the color result of a stack identically, copy the steps from one image and paste them onto the others.

1. Right-click a step in the history strip, or click **Copy Steps…** in the strip or choose **Edit → Copy Steps…** (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd> / <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>C</kbd>) for the active image. A dialog lists every step of the image with a check box. From a step in the strip, that step and all before it are ticked; from the menu or the button, all steps. Untick what you do not want.
2. Click **Copy**. The ticked steps wait in Siderea Stack until you copy again; nothing goes to the system clipboard.
3. Bring the image you want to change to the front and choose **Edit → Paste Steps** (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>V</kbd> / <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>V</kbd>) or click **Paste Steps** in the history strip. You can paste onto any number of images.

The steps are applied one after another with the values they were copied with (the same crop margins, the same Gradient Removal settings), each as a step of its own in the history.

- **Another size.** The values are applied as they are, pixel for pixel, so the steps may not line up on an image of another size.
- **Masks.** A star mask is copied as its settings and made again on the new image. A step with a painted mask takes the painted mask along and uses it on the new image; that works only when the image has the size the mask was painted for at that point. Otherwise the paste is refused and the message names the step.
- **Two images.** A step that combines the image with a second one, such as [Luminance Combine](/modules/luminance-combine), cannot be copied: the dialog lists it greyed out, with the reason.
- **All or nothing.** If a step fails on the new image, none of the pasted steps stay, and the message names the step by its position and name and says why it failed.

### Undo in the project

In the Frames step **Undo** and
**Redo** (the buttons in the bar and the **Edit** menu) act on the project instead of the image: the button names the edit, for example **Undo Exclude Frames**.
These edits can be undone: moving frames to another group, excluding and including frames or sessions, **Keep Anyway**,
assigning to a session and going back to the night of capture, creating, renaming, merging and deleting sessions, session notes,
**Run Without Flat**, the choice of a master, **Remove from Project** and adding frames. Siderea Stack remembers the last 100 edits until you
close the project. If you undo every edit since the last save, the project counts as unchanged again. Deleting a master file
cannot be undone and ends what could be undone before it. Files on disk are never touched by Undo. In a text field the keys still
undo the typing first.

The history strip lists the original file and the applied steps, oldest first, each with the icon of its module. A step made by another program (GraXpert) shows **External program** instead. Click an entry to jump to that step; the steps after it stay available to **Redo** until you apply something new. The strip is shown in the steps that show the canvas, whenever an image is open.

## Settings

Language, the auto-stretch defaults, the live preview size and the histogram scale are in the
[settings](/guide/settings) (<kbd>⌘</kbd><kbd>,</kbd> / <kbd>Ctrl</kbd><kbd>,</kbd>). The **Appearance** and **Text Size** choices are in the toolbar as well.

## Display and accessibility

All shortcuts and what a screen reader reads are on the page [Accessibility](/guide/accessibility).

**Appearance** in the toolbar (and the settings) chooses **System**, **Light**, **Dark** or **Red Light**, a red-on-dark scheme for use at the telescope; the canvas stays dark in every one of them. **Text Size** scales the text and the controls of the whole window to 100, 115, 130 or 150 %. While you drag files over the window, the area under the pointer gets a thick accent frame.
