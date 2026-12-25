# What's new

What changed for you in each version of Siderea Stack, newest first. Siderea Stack for the Mac and Siderea Viewer for iPhone and iPad share
one version number.

The Windows app uses the same numbers. A line that starts with **Windows only:** is about the Windows app alone; the
other lines are about the Mac app and the viewer app, and the Windows app has them in the same version unless a line
says otherwise. Windows has no 0.5.1 (0.5.2 follows 0.5.0 there) and no 0.6.2 to 0.6.4 (0.7.0 follows 0.6.1 and has what they brought); the Mac app has no 0.8.1 (0.8.2 follows 0.8.0 there), and it started with 0.2.0 and 0.2.1, before the first
Mac version below. The badge under each version says which apps have it: **Mac** and **Windows**, or **Mac only** /
**Windows only** until the other app has caught up.

## 1.0.2 — 2026-12-25

<Badge type="tip" text="macOS · Windows · Linux" />

### Improved

- **Overlays and the frame report in the suite's design**: the dimming outside a crop, the labels on the image and the export frame use the shared Carbon values in every appearance (darker in **Red light**), and the frame report prints its accent in Carbon's darker orange.

## 1.0.1 — 2026-12-24

<Badge type="tip" text="macOS · Windows · Linux" />

### New

- **Install and update through Siderea Launcher**: from this version on, Siderea Launcher can install Siderea Stack on macOS, Windows and Linux and keep it up to date. Every update is signed, and the launcher checks the signature before it installs anything.

## 1.0.0 — 2026-12-24

<Badge type="tip" text="macOS · Windows · Linux" />

### New

- **One app for macOS, Windows and Linux**: Siderea Stack is rebuilt on a new core and runs on all three systems with the same steps, modules and file formats. Everything below this version describes the earlier Mac and Windows apps; from here on, a line applies to every system unless it starts with **macOS only:**, **Windows only:** or **Linux only:**. See [Getting started](/guide/getting-started).
- **A menu bar with every command, and shortcuts for each system**: the menus **File**, **Edit**, **View**, **Image**, **Frame**, **Stack**, **Window** and **Help** hold the commands of the app, with the shortcuts of the Mac app (<kbd>⌘</kbd>) and their <kbd>Ctrl</kbd> and <kbd>Alt</kbd> forms on Windows and Linux, where the menus sit in a bar under the title bar; [Accessibility](/guide/accessibility#keyboard) lists them all. **File** opens, adds and clears the frames of a project, **Frame** works on the selected frames, **Stack** cancels a run or opens the variants from any step, and in the help window **Help** goes back, forward and finds. FITS and XISF images, edit projects and sessions open Siderea Stack from the file manager (double-click, or **Open With**).
- **Built-in help**: the **Help** menu (<kbd>⌘</kbd><kbd>?</kbd> / <kbd>Ctrl</kbd><kbd>?</kbd>), the info button of every step and of every module's settings, and **See All Changes** on the start page open these pages in a window of their own, without internet. Shortcuts are given for macOS and for Windows and Linux. See [Settings](/guide/settings).

## 0.9.1 — 2026-12-23

<Badge type="warning" text="Mac only" />

### Changed

- **Licenses**: Siderea now uses LibRaw, which reads camera RAW files, under the LGPL 2.1 instead of the CDDL 1.0 (LibRaw offers both); the LGPL combines with Siderea's own GPL 3.0. See [Licenses](/guide/licenses#libraw).

### Fixed

- **Mac only:** **Save Project**: a stack result that came back with the project or that you opened from the list of results stays tied to the project folder; a copied or moved project opens its own result. See [Project folders](/guide/file-formats#project-folders).
- **Mac only:** **Save Snapshot**: a result opened from the project's `results` folder, from the list of results or from a comparison no longer gets its copy written back into that folder, where it would have counted as a finished stack; the dialog asks where, and suggests the export folder. See [Snapshots](/guide/file-formats#snapshots).
- **Curves**: an edit project or pasted steps with a **Curves** step open again with the saved curves; the step used to fail with “The saved value of “Curve” does not fit this parameter.” See [Edit projects](/guide/file-formats#edit-projects).
- **Mac only:** **Paste Steps**: pasting now behaves like applying the steps by hand: a pasted **Remove Stars** opens its stars image, a pasted **Crop** resets the crop margins, and one **Undo** still takes back the whole paste after you close and reopen the project. See [Copy steps to another image](/guide/window#copy-steps-to-another-image).

## 0.9.0 — 2026-12-07

<Badge type="warning" text="Mac only" />

### New

- **Mac only:** **Red Light**: a fourth color scheme for the night at the telescope, every color of the app a red on near black; Siderea Viewer has it as the moon button above the project list. The image keeps its colors, and the built-in help turns red with the app. See [Settings](/guide/settings).

### Improved

- **Mac only:** **Larger text and controls**: the app now uses the sizes of the whole Siderea suite. Text is 13 pt instead of 11.5, nothing is smaller than 11, buttons and fields are taller, the tool panel starts wider and the status bar is lower. Section headings are no longer in capitals. **Text Size** in the [Settings](/guide/settings) scales from there.
- **Mac only:** **One look for the suite**: buttons have a semibold label and lighten under the pointer, the readouts and buttons over the image sit on one dark plate, and all icons sit on a finer grid and have a thinner line; the icons of the toolbar are smaller.

## 0.8.4 — 2026-11-27

<Badge type="warning" text="Mac only" />

### Improved

- **Mac only:** **RAW Mosaic**: the **Raw Data** tile of the **Image** section has this name now. It opens a camera RAW file as the undeveloped Bayer mosaic, unlike **Open**, which develops it.
- **Mac only:** **Larger module icons**: in the tiles of Linear, Stretch and Finish.

### Fixed

- **Mac only:** **Open in GraXpert**: it no longer ends in two error messages from macOS, GraXpert starts with the image loaded. See [Open in GraXpert](/guide/graxpert).
- **Mac only:** **Result from GraXpert**: it opens as a new image instead of a history step; the image you sent stays as it is. See [Open in GraXpert](/guide/graxpert).
- **Mac only:** **Focus ring**: the tiles of the **Image** section no longer all show it at once; only the tile that has the keyboard focus does.
- **Mac only:** **Channel Shift**: in German, the name in its tile (**Kanalverschiebung**) is hyphenated between its two words.
- **Mac only:** **New in this version**: the list on the start page gives every change its own title; it showed **Mac only:** as the title before and could repeat the first entry.

## 0.8.3 — 2026-11-27

<Badge type="warning" text="Mac only" />

### New

- **Mac only:** A [stack variant](/guide/stacking#stack-variants) can now choose which sessions' lights it stacks, next to its calibration: one run makes the combined stack of the project and a stack per night (**One Variant per Session** in the Stack Variants dialog adds one variant for every session), or any combination such as the nights 1 and 3. A session the project has left out of the stack can be chosen too. Every variant is aligned onto the project's reference frame, also when that frame lies in a session the variant leaves out, and **Use This Variant** makes the variant's sessions the project's as well.

### Improved

- **Mac only:** In Linear, Stretch and Finish the four buttons of the **Image** section (Open Image, Export, Open Raw Sensor Data, Open in GraXpert) are square icon tiles in one row with a short label under the icon; hover a tile for its full name. Export, Raw Data and GraXpert have new icons. See [The Image section](/guide/window#the-image-section).
- **Mac only:** In Linear, Stretch and Finish the modules of the tool panel are square tiles in rows of three, with the icon, the name under it and the number in the corner, instead of a list; the keyboard moves through them with the arrow keys. Histogram Stretch, Arcsinh Stretch and Curves open only their own windows now, with the **Mask** choice and the help button inside, and Arcsinh Stretch has an icon of its own. See [The window](/guide/window).
- **Mac only:** The icons of the modules are drawn in colour: the channels in red, green and blue, stars in yellow, and a colour each for geometry, brightness and stretch, and detail. They show in the module tiles, in the history strip and in the headers of the module windows (see [Module icon colors](/guide/window#module-icon-colors)), follow the light and dark appearance, and become stronger with **Increase Contrast**; toolbar and menus stay monochrome.

## 0.8.2 — 2026-11-23

<Badge type="warning" text="Mac only" />

### New

- **Mac only:** **Edit → Copy Steps…** (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd>) and **Paste Steps** (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>V</kbd>), also in the context menu of the history strip, copy steps from one image's history and apply them with the same values to other images, for example to crop the luminance and the color result the same way. One **Undo** takes back the whole paste. See [Copy steps to another image](/guide/window#copy-steps-to-another-image).
- **Mac only:** **Image → Apply Module** (<kbd>⌘</kbd><kbd>Return</kbd>) applies the module open in [Module Settings](/guide/window) from any window, also when the image window has the focus.

### Fixed

- A filter whose lights include some without a capture date or in a session you made yourself, also by merging a night into it, keeps one merged flat for all its lights instead of one flat per night; merging into a night session counts as that night. Flats that name no filter count for the filter of the lights where the lights are of one filter, so they follow the same rule, and a night without flats of its own takes the nearest night's flat that names no filter too. See [Sessions in the stack](/guide/stacking#sessions).
- **Mac only:** The kind [badges](/guide/window#master-library) of the masters (Bias, Dark, Flat) are easier to read: the kind is written in the normal text color, also on a selected row; the group color stays in the badge's fill and outline.
- A project master that a stack run builds again under the same name goes back to the standard [validity](/guide/window#validity-of-a-master) of its kind instead of keeping the period of the file it replaced.
- In [Channel Shift](/modules/channel-shift) in Automatic mode, the channel previews no longer say "Measuring the channels…" for good when the picture holds too few stars to measure; the panel says the channels cannot be shown and points to the message above it.
- The [before/after divider](/guide/window#before-and-after) is also in the window when you turn on the live preview or open a module while you are already zoomed into a corner of the picture; before, it could stay out of sight until you zoomed or scrolled.
- On a Retina screen, the sharp zoomed live preview of [Background Neutralization](/modules/background-neutralization) now appears as soon as the reduced preview would look softer than the screen, at a smaller zoom than before.
- When you change the [master library folder](/guide/settings#master-library) and move the masters, a master whose name the new folder already holds stays in the old folder instead of being deleted; a folder that holds a different library, or a library from a newer version of Siderea Stack, is refused.
- **Master Library → Delete Library…** deletes only the masters the library lists, so other FITS files in the folder stay; it also finds masters saved as `.FITS` and is not available while a stack is running.
- The summary under a **Master Name** in the Stack step also shows the exposure time of flats, and a master made from FITS and RAW frames together takes its capture date from the frame that was really taken first.
- **Save Project** also keeps the open windows after you paint on a mask, and a result whose name contains a colon opens again with the project.
- In [Channel Shift](/modules/channel-shift), a hot pixel no longer moves the cut of the star profile, and the channel distances no longer show −0.00 and follow the app's language.
- The **Save Snapshot As…** dialog can be resized. See [Snapshots](/guide/file-formats#snapshots).
- The [frame report](/guide/window#the-frame-report) names the app in its header.

## 0.8.1 — 2026-11-16

<Badge type="warning" text="Windows only" />

This version is about the Windows app only.

### Fixed

- **Windows only:** in the light appearance, the labels **Current** and **Preview** of the [before/after comparison](/guide/window#before-and-after), the zoom bar and the **Auto-Stretch** button on the image were light with light text and could not be read. They are dark again, like the picture under them.

## 0.8.0 — 2026-11-15

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### New

- A master of the **Project Masters** list can be moved into the **Master Library** with one click (the **+** button, or **Move to Master Library**): it is copied with its name and validity, then deleted from the project's masters folder, and the project uses the library's one. **Add to Master Library** only copies. See [Moving a project master into the library](/guide/window#moving-a-project-master-into-the-library).
- The **master library** folder can be set in the Settings (**Master Library → Folder**), for example on an external drive. When you change it, you choose to move the masters, copy them or start empty. See [Settings](/guide/settings#master-library).
- Each master in the Master Library and the Project Masters has a **badge** with its kind (Bias, Dark, Flat) in the color of that group in the Frames list.
- Masters have a **validity**: a period of nights, each end open (**Unlimited**), set in the Master Library and in the Project Masters (click the line under a master, or **Validity…**). Darks and bias are unlimited by default, a flat is valid from the night it was taken in. A master is only suggested for sessions whose nights lie in its period, so you can end old darks, bias and flats when you take new ones or change the optics. See [Validity of a master](/guide/window#validity-of-a-master).
- **Save Project** now also saves the images you have open, with their windows, zoom, steps, desktops and the workflow step, and opening the project puts them back exactly as you saved them. The windows are also saved by themselves a moment after you change them and when you quit, so you do not have to remember to save. See [Project folders](/guide/file-formats#project-folders).
- **File → Save Snapshot** saves the current state of an image as a copy next to its file (`<name>_v01`, `_v02`, …) in the same format and opens it as a new window, so you can keep working with it. The toolbar button and **Save Snapshot As…** ask for the name, the folder and whether to open the copy right away. See [Snapshots](/guide/file-formats#snapshots).
- The settings of a module in the Linear, Stretch and Finish steps now open in a **Module Settings** window beside the image when you click the module, with Reset, Live Preview and Apply. The window does not block the image. Stretch and Curves keep their own windows. See [The window](/guide/window).
- [Channel Shift](/modules/channel-shift) shows the red, green and blue channel of a star as separate gray pictures, as the image is now and with your settings, so you can see whether the three channels lie on top of each other. A star profile with one curve per channel and the distance of red and blue from green in pixels makes even a shift of a fraction of a pixel visible.

### Improved

- **Flats are stacked per night.** Flats of one filter that you did not assign and that were taken on several nights now give one master per night instead of one mixed master. The lights of a night take the flat of their night, else the nearest earlier night's, else the next later one. What you assign yourself still wins. See [Sessions in the stack](/guide/stacking#sessions).
- The lists **Project Masters** and **Master Library** use the whole width of the page, so the long name and detail lines are no longer cut off. In the Settings, **Master Library → Delete Library…** deletes all masters of the library and its index after a question.
- In the Stack step, each **Master Name** field now has a summary under it (number of frames, filter, exposure time of a dark or flat, night or nights) and **Show Frames** with the list of the frames that go into that master, so you can pick the name more easily.
- **Crop** no longer has an **Automatic** mode: it did not cut anything useful. Crop works by the four margins, which you can draw as a rectangle on the image. Saved steps that still carry the old mode crop by their margins.
- A running analysis in the [Analyze step](/guide/analyze) can be stopped with **Stop** in the bar on top; **Resume Analysis** measures the frames that are still missing.
- Zoomed into the live preview of [Background Neutralization](/modules/background-neutralization), the part you see is calculated at full resolution instead of enlarging the reduced preview, before and after, with the same divider. The [before/after divider](/guide/window#before-and-after) now stays in the window when you zoom in: it follows the edge of the window instead of leaving the picture.

### Fixed

- **Windows only:** the crop rectangle opens again when **Crop** is open; in 0.7.1 to 0.7.3 it did not.
- **Crop** no longer crashes the app when you zoom the crop rectangle out of view.
- The context menu of a project master in the **Project Masters** list opens from the whole row, not only from part of it.

## 0.7.3 — 2026-11-15

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### Improved

- The apps have new names: the Mac app is now **Siderea Stack** and the app for iPhone and iPad is **Siderea Viewer**, so that "Siderea" can name the whole family of apps. The apps keep their icon, and your projects and files stay readable. Because the Mac app now has an identity of its own, it starts with fresh settings and an empty list of recent projects: open each project once with **Open Project…**, and set your preferences again in **Settings**. If you installed Siderea before, delete the old **Siderea.app** from **Applications**. Siderea Viewer also gets a new identity, so the old **Siderea** app on iPhone and iPad stays installed next to it: delete it and install **Siderea Viewer**.
- The start page shows the version and the date and time of the build at the bottom.
- **Windows only:** the Windows app is called **Siderea Stack** too. Unlike the Mac app it keeps its settings and the list of recent projects, the installer replaces the old Start menu entry, and the program file stays `Siderea.exe`. See [Siderea Stack on Windows](/guide/getting-started).

### Fixed

- **Windows only:** texts of the German interface that appeared in English in 0.7.2 (**Settings**, the tooltips of the status bar, the stack queue, overlay presets) are German again.

## 0.7.2 — 2026-11-14

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### New

- **Color Calibration** can use a filter or sensor curve of your own: **Import Curve…** reads a CSV file with the wavelength in nm and the value, and the Catalog and Automatic modes multiply it into the camera and filter, see [Your own curve](/modules/color-calibration#your-own-curve).

## 0.7.1 — 2026-11-14

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### New

- **Color Calibration** can predict the star colors for your camera and filter: the new **Camera** and **Filter** choices (Catalog and Automatic modes) offer nominal curves for a one-shot color sensor, a UV/IR-cut and narrow-band filters, see [Camera and filter](/modules/color-calibration#camera-and-filter). The defaults give the same result as before.

### Improved

- The star colors that **Color Calibration** predicts are now integrated exactly over narrow passbands such as H-alpha or O III, instead of being sampled every 5 nm.

- **Deconvolution** follows trailed stars: when a tracking error or a tilted sensor stretches every star the same way, the module measures how much and in which direction and restores with a blur of that shape, so the stars come out round instead of staying stretched. **Manual PSF** gained **Ellipticity** and **Angle in degrees** for setting the shape by hand. See [Deconvolution](/modules/deconvolution).

### Fixed

- Overlay text no longer loses the parts of letters that reach beyond the left or right edge of its block, such as a *j* at the start of a line or the end of an italic *f*, and the shadow of outlined text now falls behind the outline instead of darkening it. See [The overlay](/guide/window#the-overlay).
- A logo for the overlay may have at most 16 megapixels: a bigger picture is refused with a message that names its size, and a logo that a project or preset already holds above that size is left out, so the preview stays fast. See [The overlay](/guide/window#the-overlay).
- A project that was analyzed before no longer shows the **Analyze** step as open for a moment when it opens: the check mark is there right away, while Siderea still reads the stored measurements. See [Analyze](/guide/analyze).
- In the **Progress** panel of the **Stack** step the step list can no longer be dragged so narrow that the progress bars of the steps disappear: it stays wide enough for a short name and a short bar. See [Stacking](/guide/stacking).
- The frame report no longer breaks when a table row or a paragraph is taller than a page: it is split across pages. See [The frame report](/guide/window#the-frame-report).
- An export border of any width stays within 0 to 50 % of the picture's height, so a huge value no longer crashes the export or blows up the canvas. See [The overlay](/guide/window#the-overlay).
- The **Overlay** placeholders `{Brennweite}` and `{Gesamtzeit}` stay empty when the header holds a value too large for a whole number, instead of showing nonsense. See [The overlay](/guide/window#the-overlay).

## 0.7.0 — 2026-11-13

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### New

- **Channel Shift**, a new module in the **Linear** step: it lines up the red, green and blue channels to remove the colored fringes that atmospheric dispersion leaves at stars. **Automatic** measures the shifts on your stars, **Manual** takes values you type in. See [Channel Shift](/modules/channel-shift).

### Improved

- The **Stretch** window of **Histogram Stretch** and **Arcsinh Stretch** now holds all the controls: the module's panel on the left stays empty. New **Reset** and **Apply** buttons at the bottom: **Apply** adds the stretch and sets the window back to its default values, so you can stretch the result again and again, as in PixInsight. **Curves** gets its own **Curves** window the same way. See [The Stretch window](/modules/histogram-stretch#the-settings) and [The Curves window](/modules/curves#the-settings).
- In the **Progress** panel of the **Stack** step, drag the line between the step names and their bars to make the names wider, so long names such as *Calibrate Lights · 21 Apr 2025* are no longer cut off. A double click goes back to the default width. See [Stacking](/guide/stacking).

- **Windows only:** the **Curves** window belongs to the main window like the **Stretch** window: it stays in front of it and has no taskbar button of its own. **Apply** in both windows is <kbd>Ctrl</kbd><kbd>Enter</kbd>. See [The Curves window](/modules/curves#the-settings).

### Fixed

- **New Project…** works on external drives formatted as exFAT: the dialog now asks for the folder the project goes in and its name, instead of a save dialog that the Mac refused to create the folder from (*You don't have permission to save the file “cache”*).
- **Windows only:** the **Stretch** window closes with its module instead of staying open with an empty note.

## 0.6.4 — 2026-11-12

<Badge type="warning" text="Mac only" />

### Improved

- Building the **master frames** shows its progress all the way: the integration is cut into small blocks, so the bar moves instead of jumping from 0 to done, and the check of all calibration frames before a step runs on all cores, so a step starts sooner. See [Stacking](/guide/stacking).

## 0.6.3 — 2026-11-12

<Badge type="warning" text="Mac only" />

### Improved

- **Aligning** and the other steps of a stack run use all CPU cores: the stars of all frames are searched at the same time and reused when the frames are resampled, the measurements of the Analyze step and the statistics and blocks of the integration run on every core, and each step works on as many frames at once as the Mac has cores (as far as its memory allows). A long alignment is several times faster. See [Stacking](/guide/stacking).

## 0.6.2 — 2026-11-12

<Badge type="warning" text="Mac only" />

### Improved

- A project that was analyzed before shows the **Analyze** step as done right when it opens: Siderea reads the stored measurements of all lights at once instead of one after the other, so the check mark no longer appears seconds late.

- In the **Progress** area of the Stack step, the line between the step list and the log can be dragged too, to make the list wider or narrower (at least 100 pt). See [Stacking](/guide/stacking).

## 0.6.1 — 2026-11-12

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### Improved

- The **Progress** area of the Stack step can be made higher or lower by dragging the line above it (at least 100 pt). See [Stacking](/guide/stacking).

- The **CPU** value in the status bar is the share of the whole processor (0–100 %), not of one core: six busy cores of twelve now read 50 % instead of 600 %, and the label shows the number of cores, such as **CPU (12)**. See [The status bar](/guide/window#the-status-bar).

- The start page shows the app icon and the version, the date each recent project was last opened, and, in a wide enough window, a **New in** column with the highlights of the current version and a **See All Changes** link to this page. See [The start dialog](/guide/window#the-start-dialog).

- **Windows only:** the line between the step list and the log and the line between the step names and their bars in the **Progress** area can be dragged as well already; the Mac has them from 0.6.2 and 0.7.0. With a line focused, the arrow keys change it by 20. See [Stacking](/guide/stacking).

## 0.6.0 — 2026-11-12

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### New

- **Stack variants**: stack the same lights with other flats, darks or bias in one run, compare the results side by side and keep the best. Create variants in the **Stack Variants…** dialog (the **Variants…** button of the Stack step, **Stack → Stack Variants…**, or **Try as Variant…** on a cell of Sessions and Calibration); each result opens in its own window with the variant's name, the windows of one filter are tiled and share zoom, position and stretch, **Blink** (key <kbd>B</kbd>) flips through them in one window, and **Use This Variant** makes the variant's calibration the project's. See [Stack variants](/guide/stacking#stack-variants) and [Comparing the variants of a stack](/guide/window#comparing-the-variants-of-a-stack).

- A **stack queue**: line up several projects and let them be stacked one after another, for example overnight, while you keep working. Add projects from **File → Add to Stack Queue…**, the start dialog or by dropping folders on the **Stack Queue** window, and follow each project's progress there; the status bar shows how many are in line and, once a project has been stacked, about how long they need. While the queue works, **Start Stacking** in the Stack step adds the open project to the queue, and the Mac stays awake while any stack runs. See [Stack queue](/guide/stacking#stack-queue).

- A floating **Stretch** window for **Histogram Stretch** and **Arcsinh Stretch**: the histogram of the live preview and of your image with the stretch curve over it, triangles to drag the **Shadows**, **Midtones** and **Highlights** points, zoom for the faint end of the histogram, **Autozero**, a count of the clipped values and a **Live Preview** switch for slower computers. A new **Channels** choice (**Linked** or **Separate**) gives red, green and blue their own levels; **Arcsinh Stretch** separates only the black points, so star colors stay intact. See [The Stretch window](/modules/histogram-stretch#the-settings).

- The **Catalog** mode of **Color Calibration** now works: it takes the colors of the stars in your plate-solved image from the Tycho-2 catalog that ships with the app (stars to about magnitude 11) instead of assuming that the average star is white, and needs no download. It is a simpler method than a calibration against stellar spectra, so it is less exact. See [Color Calibration](/modules/color-calibration#catalog-mode).

- **Color Calibration** starts in the new **Automatic** mode: it uses the catalog colors when your image is plate-solved and enough stars match, and measures on the stars otherwise. The step in the history says which one ran, for example **Automatic → Catalog, 42 stars**. See [Automatic mode](/modules/color-calibration#automatic-mode).

- The **Deconvolution** module in the Linear step: it restores the sharpness of the stars and fine structure of the linear image with one click, measuring the blur on the stars of your own image (no setup, no artificial intelligence). **Strength**, **Noise damping** and **Star protection** shape the result, **Manual PSF** sets the blur by hand, and the step's **Mask** limits it to the stars or to everything else. The live preview runs at full resolution on the visible part of the image, and a note appears when the image already looks stretched. See [Deconvolution](/modules/deconvolution).

- **Overlay presets** for the Export step: save an overlay as a preset, choose it in every project, update or reset it when a project's overlay changed, and share presets as files between Mac and Windows. A **Starter** preset ships with the app. See [Overlay presets](/guide/window#overlay-presets).

- **Windows only:** the **Stretch** window belongs to the main window: it stays in front of it and has no taskbar button of its own, instead of floating above all apps. **Add to Queue** in the Stack step is <kbd>Ctrl</kbd><kbd>Enter</kbd>.

### Fixed

- A new project starts in the **Frames** step instead of the step you used last.
- Undoing or redoing **Crop**, **Rotate** or **Resample** puts a painted **mask** back exactly as it was; a mask that no longer fits the image is dropped instead of being misplaced.
- Overlay text no longer cuts off parts of letters that reach above or below the line, such as accents and descenders. See [The overlay](/guide/window#the-overlay).
- A logo in the overlay is shown the right way up, also when the picture file stores its orientation separately (as camera and phone photos often do).
- With an export border, the sky coordinates written into the exported file still match the stars.
- The overlay no longer accepts a date that does not exist (such as 31 November), shows an apostrophe from a FITS header once instead of twice, and refuses an overlay from a newer version of Siderea with a message instead of loading it halfway.
- The help button of **Recombine Stars** opens its help page.
- The **GraXpert** exchange folder you chose stays usable after Siderea restarts; if macOS no longer allows it, Siderea asks you to choose it again in **Settings › Tools**. See [GraXpert](/guide/graxpert).
- **Windows only:** Siderea starts even when a virus scanner briefly holds its files on the first start after an installation.

## 0.5.3 — 2026-11-11

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### New

- An **Overlay** section in the Export step: text with placeholders such as `{Objekt}` and `{Zeitraum}` (object, nights, total exposure, camera, telescope, filters), a border and logos on JPEG, PNG and 16-bit TIFF exports, with all settings live in the preview. Drag the blocks on the picture or move them with the arrow keys; the overlay is saved with the project. See [The overlay](/guide/window#the-overlay).

- The **Recombine Stars** module in the Finish step, the way back from Remove Stars: after you edited the starless image and the stars window separately, it puts the stars into the image again. Choose the **Star image** among the open images, the **Blend mode** (**Screen** for stretched images, **Add** for the exact reverse of Remove Stars on linear ones) and the **Strength**; a single-channel star image is applied to all channels of a color image. See [Recombine Stars](/modules/star-recombine).

- The **Remove Stars** module in the Finish step: the image you work on becomes the starless image, and the stars open as a second image window named "&lt;name&gt; – Stars", so you can edit the nebula without the stars and the stars on their own. **Strength**, **Mask growth** and **Include large stars** (bright saturated stars with a halo) shape the result; it works on linear and stretched data, mono and color. See [Remove Stars](/modules/remove-stars).

- A **mask** for every step: below the parameters of a module in the Linear, Stretch and Finish steps you choose **Mask**:
  **Stars** changes only the stars, **All but stars** everything else. **Mask growth** and **Softness** shape the mask;
  the live preview, the before and after view, the history and saved edit projects all include it. **Show Mask**
  (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd>) tints what the mask protects on the image, so you can check what a step will hit.
  Crop, Rotate, Bin and Scale and Debayer take no mask. With **Painted** you paint the mask yourself on the image with a **Brush** and an
  **Eraser** (**Size**, **Softness**, **Opacity**; <kbd>⌥</kbd><kbd>⌘</kbd><kbd>B</kbd> starts painting), for example to sharpen only the
  nebula; **Clear Mask** and **Fill Mask**, Undo for strokes, and the mask is saved with the edit project and follows Crop, Rotate
  and Bin and Scale. See [Masks](/guide/masks).

- **Windows only:** **Show Mask** is <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>K</kbd>, **Paint Mask** <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>B</kbd> and **Eraser** <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>E</kbd>; hold <kbd>Space</kbd> and drag to move the image while you paint. See [Accessibility](/guide/accessibility).

- The **Curves** module in the Stretch step: a tone curve that starts as a gentle S-curve and adds contrast to the object
  without sinking the sky. It acts on the brightness (colors stay), on all channels alike or on each channel. You
  shape it by clicking and dragging points on the curve, with the histogram behind it. See
  [Curves](/modules/curves#the-curve-editor).

### Fixed

- The preview in the Analyze step is drawn again when the stretch reference of any light changes, not only of the first one, and the Settings text about the mosaic memory cache is correct.
- The header of the mosaic settings in the Stack step is translated.

## 0.5.2 — 2026-11-09

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### New

- A small **cross** marks the center of the crop rectangle, so you can place an object exactly in the middle. See
  [Crop](/modules/crop).
- A **3 × 3 grid** (rule of thirds) divides the crop rectangle into nine equal fields to help you compose the crop. See
  [Crop](/modules/crop).

### Fixed

- The divider of the before and after comparison no longer disappears at the image edge: it stops at 10 % and 90 % of
  the image width, so you can always grab it again. See [Before and after](/guide/window#before-and-after).

## 0.5.1 — 2026-11-09

<Badge type="warning" text="Mac only" />

### New

- The help has this **What's new** page.

## 0.5.0 — 2026-11-08

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### New

- **Save disk space** in the **Cache** block of the stack settings deletes the frames of a step as soon as the next step
  has made its own. A run needs about a third of the disk space, and the result is the same pixel for pixel. See
  [Disk space](/guide/stacking#disk-space).
- **Windows only:** **Image → Open in GraXpert** works on Windows now (<kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>G</kbd>).
  Siderea finds GraXpert by itself, or you choose the program under **Settings → Tools**. See
  [Open in GraXpert](/guide/graxpert).
- Mosaics may use more memory: **Largest mosaic** in the settings goes up to 32 GB, see
  [Settings → Mosaic](/guide/settings#mosaic).
- **Detect Tiles Again** in the tiles section of a mosaic cuts the tiles from the sky positions again. A tile without lights
  no longer blocks the start. See [Mosaic](/guide/stacking#mosaic).
- The frame report is written as a tagged PDF (PDF/UA) that screen readers can read in order, see
  [The frame report](/guide/window#the-frame-report).
- The preview in the Analyze step is stretched per filter and exposure time, so frames of different filters look alike.
  You can zoom it, and **Reset Zoom** shows the whole frame again. See [The preview](/guide/analyze#the-preview).

### Improved

- The settings window has a sidebar with categories, like the macOS System Settings.
- The star alignment detects up to 1500 stars and tries more stars when it finds few matches, so frames of another filter
  also align onto the reference.
- The crop rectangle stays easy to grab when it is small, and its size plate stays readable with **Reduce Transparency**.
- The Stack step uses the full window width next to its settings.
- **Manage Sessions** and **Sessions and Calibration** open at the same size, no longer jump when they open and stay
  resizable.

### Fixed

- Stacking a big mosaic tile no longer fills the memory.
- The preview of the Frames step no longer shows an old frame after you quickly pick another frame or project, and a frame
  that could not be read is tried again when you select it again.
- <kbd>Esc</kbd> closes the loupe of the Frames step in every window size.
- The limit line of the night chart moves by whole stars for **Stars** and no longer sticks in a narrow range.
- Taking an image back from GraXpert no longer fails because of an earlier error.
- Deleting a result in the viewer app updates the number of frames and the exposure of the project.
- Choosing a format for the smallest crop rectangle keeps both sides at the minimum size.

## 0.4.1 — 2026-11-07

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### Improved

- **Manage Sessions** opens wider, at almost the full screen width.

## 0.4.0 — 2026-11-07

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### New

- **Mosaic mode:** stack several fields of the sky into one image. Siderea sorts the lights into tiles by where they
  point, the Frames step gets a **Tile** column, a **Tile** submenu and a tile filter, the Stack step a tile table, and the
  result shows the outline of each tile. See [Mosaic](/guide/stacking#mosaic).
- [Crop](/modules/crop): draw the rectangle on the image and drag its edges and corners. A **Format** (1:1, 2:3, 3:4)
  keeps it in shape.
- A limit line in the night chart shades the frames beyond a minimum value, and **Exclude N Beyond Limit** leaves them out
  of the stack. See [The night chart](/guide/analyze#the-night-chart).
- **Add Folders to Project…** (and **Add Folders…** in the Frames step) adds several folders at once, see
  [Adding frames](/guide/window#adding-frames).
- The viewer app shows the solved reference frame with the objects of the sky drawn in, as the entry **Field**. See
  [iPhone and iPad](/guide/ios#what-is-mirrored).

## 0.3.1 — 2026-11-06

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

### New

- Drag a box over the night chart to select every frame inside it. Hold <kbd>⇧</kbd> or <kbd>⌘</kbd> to add them to the
  selection. See [The night chart](/guide/analyze#the-night-chart).
- **Windows only:** hold <kbd>Shift</kbd> or <kbd>Ctrl</kbd> instead of <kbd>⇧</kbd> or <kbd>⌘</kbd> to add the frames
  of a box to the selection.

### Fixed

- Frames that the table hides after you choose another session or group are no longer kept in the selection.

## 0.3.0 — 2026-11-06

<Badge type="tip" text="Mac" /> <Badge type="tip" text="Windows" />

The first version with a version number. What Siderea can do at this point:

- Open FITS, XISF, camera RAW and TIFF files and process them with [modules](/modules/) on a linear 32-bit pipeline, with
  a history you can step back through. See [Getting started](/guide/getting-started) and [The window](/guide/window).
- Stack a project in four steps, Frames, Analyze, Stack and Export: sessions, calibration with flats, darks and bias,
  masters from the project and the library, removal of satellite and aircraft trails. See [Stacking](/guide/stacking).
- Measure every frame, find bad ones in the night chart, and plate solve the reference frame to see the objects in the
  image. See [Analyze frames](/guide/analyze).
- Write a frame report of what went into a stack, and [open an image in GraXpert](/guide/graxpert).
- Look at the results on [iPhone and iPad](/guide/ios) with the viewer app.
- English and German, VoiceOver and the display settings of macOS, see [Accessibility](/guide/accessibility).

## 0.2.1 — 2026-11-05

<Badge type="warning" text="Windows only" />

### Improved

- **Windows only:** an open image takes less memory: it is held once for display instead of up to three times, and the
  pixel readout under the pointer no longer copies the image.

## 0.2.0 — 2026-11-05

<Badge type="warning" text="Windows only" />

The first version of the Windows app. The Mac app had no version number yet.

### New

- **Windows only:** **Siderea for Windows**, the first version to hand out: the same processing core as the Mac app in a
  window of the same design, with all seven workflow steps (**Frames**, **Analyze**, **Stack**, **Linear**,
  **Stretch**, **Finish**, **Export**), stacking with calibration masters and sessions, plate solving, the night chart
  and the frame report. English and German, offline help, contrast themes and screen reader support. See
  [Siderea on Windows](/guide/getting-started).
- **Windows only:** an installer and a ZIP, both without administrator rights. The installer adds **Open with Siderea**
  for sessions and edit projects to the Explorer context menu. See
  [Siderea on Windows](/guide/getting-started).
- **Windows only:** known gaps in this version: the app is not signed, so Windows SmartScreen warns on a download
  (**More info**, then **Run anyway**), and **Open in GraXpert** is missing until 0.5.0.
