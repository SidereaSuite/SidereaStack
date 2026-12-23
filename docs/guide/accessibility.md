# Accessibility

Siderea Stack works with the keyboard, with VoiceOver and with the display settings of macOS. This page lists the shortcuts, what is
announced, which settings it follows and where the limits are today. The Windows prototype has the keyboard shortcuts in the column
**Windows** of the tables below and follows a Windows contrast theme, but it has none of the screen reader extras described here.

## Keyboard

On the Mac, every command in the menu bar can be reached without a pointer. The shortcuts below are the ones the menus show. To change one,
open **System Settings → Keyboard → Keyboard Shortcuts → App Shortcuts** and enter the menu item with its exact name. The single keys
under [Keys that need the focus](#keys-that-need-the-focus) belong to a control and cannot be changed.

On Windows the menus sit in a bar under the title bar: **File**, **Edit**, **View**, **Image**, **Frame**, **Stack**, **Window** and **Help**, with the commands of the
Mac menus in the same places. Every menu item shows its shortcut, and the shortcuts work wherever the keyboard focus is. They are fixed.
<kbd>Ctrl</kbd> takes the place of <kbd>⌘</kbd> and <kbd>Alt</kbd> the place of <kbd>⌥</kbd>. Where the Mac uses a third modifier key, Windows needs more:
the workflow steps are <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>1</kbd> to <kbd>7</kbd>, the desktops <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>1</kbd> to <kbd>9</kbd>, moving a frame to a group
<kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>Shift</kbd><kbd>1</kbd> to <kbd>4</kbd>, and an image window moves with <kbd>Ctrl</kbd><kbd>Shift</kbd> and an arrow key and resizes with
<kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>Shift</kbd> and an arrow key (the Windows key belongs to the system). A dash in the **Windows** column means that the command has
no shortcut there; the note says where to find it.

On the Mac, with **Keyboard navigation** (System Settings → Keyboard) or **Full Keyboard Access** (System Settings → Accessibility → Keyboard) on, <kbd>Tab</kbd> moves between the controls of a window. When you open another
workflow step, the focus moves into its content, so you do not have to tab through the toolbar again. On Windows <kbd>Tab</kbd> always moves between the controls.

### Menus

**File**

| Command | macOS | Windows |
|---------|-------|---------|
| **Open Image…** | <kbd>⌘</kbd><kbd>O</kbd> | <kbd>Ctrl</kbd><kbd>O</kbd> (also the toolbar button) |
| **New Stack…** (opens step 3) | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>N</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>N</kbd> |
| **Review Frames…** (opens step 2) | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>R</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>R</kbd> |
| **New Project…** | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>N</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>N</kbd> |
| **Open Project…** | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>O</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>O</kbd> |
| **Add Frames to Project…** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>I</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>I</kbd> (also the button in the Frames step) |
| **Add Folders to Project…** | <kbd>⌥</kbd><kbd>⇧</kbd><kbd>⌘</kbd><kbd>I</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>Shift</kbd><kbd>I</kbd> |
| **Add to Stack Queue…** (choose project folders for the [stack queue](/guide/stacking#stack-queue)) | – | – |
| **Show File Header…** (the active image's FITS or XISF file) | – | – |
| **Close Image** (closes the image in front; on the Mac the help or settings window closes itself; in Frames, Analyze and Stack, which do not show the image windows, the Mac closes the window itself, not the image behind it) | <kbd>⌘</kbd><kbd>W</kbd> | <kbd>Ctrl</kbd><kbd>W</kbd> |
| **Save Project** | <kbd>⌘</kbd><kbd>S</kbd> | <kbd>Ctrl</kbd><kbd>S</kbd> (also the disk button in the toolbar) |
| **Save Project As…** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>S</kbd> |
| **Export…** (opens step 7) | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>E</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>E</kbd> (also the toolbar button) |
| **Exit** (**Quit Siderea Stack** on the Mac; the window asks about unsaved changes first) | <kbd>⌘</kbd><kbd>Q</kbd> | <kbd>Alt</kbd><kbd>F4</kbd> |

**Edit**

| Command | macOS | Windows |
|---------|-------|---------|
| **Undo** | <kbd>⌘</kbd><kbd>Z</kbd> | <kbd>Ctrl</kbd><kbd>Z</kbd> |
| **Redo** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>Z</kbd> | <kbd>Ctrl</kbd><kbd>Y</kbd> and <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>Z</kbd> |
| **Copy Steps…** (the steps of the image's history, see [Copy steps to another image](/guide/window#copy-steps-to-another-image)) | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>C</kbd> |
| **Paste Steps** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>V</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>V</kbd> |

In a text field the keys undo the typing first. In the steps Frames, Analyze and Stack they act on the project, in the other steps on the
image, see [Undo in the project](/guide/window#undo-in-the-project). While **Paint Mask** is on, they take back and repeat the strokes of the mask instead, see [Undo while painting](/guide/masks#undo-while-painting).

**Image**

| Command | macOS | Windows |
|---------|-------|---------|
| **Apply Module** (the module open in the Module Settings window) | <kbd>⌘</kbd><kbd>Return</kbd> | <kbd>Ctrl</kbd><kbd>Enter</kbd> |
| **Open in GraXpert** | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>G</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>G</kbd> |
| **Load GraXpert Result…** | – | – |
| **Stop Waiting for GraXpert** | – | – |

**View** (the zoom keys work on the active image window)

| Command | macOS | Windows |
|---------|-------|---------|
| Workflow step 1 to 7 | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>1</kbd> to <kbd>⌥</kbd><kbd>⌘</kbd><kbd>7</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>1</kbd> to <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>7</kbd> (also the step bar) |
| **History** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>H</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>H</kbd> (also the **History** button in the toolbar) |
| **Zoom In** | <kbd>⌘</kbd><kbd>+</kbd> and <kbd>⌘</kbd><kbd>=</kbd> | <kbd>Ctrl</kbd><kbd>+</kbd> (the key that is <kbd>=</kbd> on a US keyboard; also on the number pad) |
| **Zoom Out** | <kbd>⌘</kbd><kbd>−</kbd> | <kbd>Ctrl</kbd><kbd>−</kbd> (also on the number pad) |
| **Fit in Window** | <kbd>⌘</kbd><kbd>0</kbd> | <kbd>Ctrl</kbd><kbd>0</kbd> |
| **Actual Size** | <kbd>⌘</kbd><kbd>1</kbd> | <kbd>Ctrl</kbd><kbd>1</kbd> |
| **Pixel Crosshair** | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>P</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>P</kbd> (<kbd>Alt</kbd> and an arrow key on the image shows it, too) |
| **Show Mask** (the mask of the open step as a tint on the image, see [Masks](/guide/masks#showing-the-mask)) | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>K</kbd> |
| **Paint Mask** (paint the mask on the image, see [Masks](/guide/masks#painted-mask)) | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>B</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>B</kbd> |
| **Eraser** (the brush turns into the eraser while painting the mask) | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>E</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>E</kbd> |
| **Loupe at Center** (Analyze step) | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>L</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>L</kbd> |
| **Move Loupe** (Analyze step) | <kbd>⌥</kbd> and an arrow key | <kbd>Alt</kbd> and an arrow key |
| **Auto-Stretch** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>A</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>A</kbd> (also **Auto** in the title bar of the image window) |

**Window** (the image windows are not system windows, so these commands are how you reach them)

| Command | macOS | Windows |
|---------|-------|---------|
| **Next Image Window** / **Previous Image Window** | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>→</kbd> / <kbd>⌥</kbd><kbd>⌘</kbd><kbd>←</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>→</kbd> / <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>←</kbd> |
| **Minimize Image** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>M</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>M</kbd> |
| **Move Image Window** | <kbd>⌃</kbd><kbd>⌘</kbd> and an arrow key | <kbd>Ctrl</kbd><kbd>Shift</kbd> and an arrow key |
| **Resize Image Window** | <kbd>⌃</kbd><kbd>⇧</kbd><kbd>⌘</kbd> and an arrow key | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>Shift</kbd> and an arrow key |
| **Move Image to Desktop** | the submenu lists the other desktops | – (menu **Window → Move Image to Desktop**) |
| **Blink Compared Images** / **Stop Blinking** (the images of a [stack variants](/guide/window#comparing-the-variants-of-a-stack) comparison); in the image also <kbd>B</kbd>, and <kbd>Space</kbd> pauses | – | – |
| **Unlink Compared Windows** / **Link Compared Windows** | – | – |
| **Stack Queue** (opens the window of the [stack queue](/guide/stacking#stack-queue)) | – | – (menu **Window → Stack Queue**) |
| **Start Queue** (in the Stack Queue window) | <kbd>⌘</kbd><kbd>R</kbd> | <kbd>Ctrl</kbd><kbd>R</kbd> |
| Show desktop 1 to 9 | <kbd>⌃</kbd><kbd>⌥</kbd><kbd>1</kbd> to <kbd>⌃</kbd><kbd>⌥</kbd><kbd>9</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>1</kbd> to <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>9</kbd> |

**Frame** (the menu follows the open step; the commands of the Frames step are also in the context menu of the frames)

| Command | macOS | Windows |
|---------|-------|---------|
| Frames step: **Move to** Lights, Darks, Flats, Bias | <kbd>⌃</kbd><kbd>⌘</kbd><kbd>1</kbd> to <kbd>⌃</kbd><kbd>⌘</kbd><kbd>4</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>Shift</kbd><kbd>1</kbd> to <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>Shift</kbd><kbd>4</kbd> |
| Frames step: **Exclude from Stack** / **Include in Stack** | <kbd>⌘</kbd><kbd>E</kbd> | <kbd>Ctrl</kbd><kbd>E</kbd> |
| Frames step, mosaic mode: **Tile** (a tile of the project, or **Automatic**) | – | – |
| Frames step: **Open as Image** | <kbd>⌘</kbd><kbd>↓</kbd> | <kbd>Ctrl</kbd><kbd>↓</kbd> |
| Frames step: **Show File Header…** (one FITS or XISF frame) | – | – |
| Frames step: **Show in Finder** | <kbd>⌘</kbd><kbd>R</kbd> | <kbd>Ctrl</kbd><kbd>R</kbd> (**Show in Explorer**) |
| Frames step: **Remove from Project** | <kbd>⌘</kbd><kbd>⌫</kbd> | <kbd>Ctrl</kbd><kbd>Delete</kbd> |
| Analyze step: **Previous Frame** / **Next Frame** | <kbd>⌘</kbd><kbd>[</kbd> / <kbd>⌘</kbd><kbd>]</kbd> | <kbd>Ctrl</kbd><kbd>[</kbd> / <kbd>Ctrl</kbd><kbd>]</kbd>; <kbd>←</kbd> / <kbd>→</kbd> while the table or the preview has the focus |
| Analyze step: **Play** / **Pause** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>P</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>P</kbd>; <kbd>Space</kbd> while the table or the preview has the focus |
| Analyze step: **Exclude from Stack** / **Include in Stack** | <kbd>⌘</kbd><kbd>E</kbd> | <kbd>Ctrl</kbd><kbd>E</kbd>; <kbd>X</kbd> while the table or the preview has the focus |

**File header window** (**Show File Header…**)

| Command | macOS | Windows |
|---------|-------|---------|
| Go to the search field | <kbd>⌘</kbd><kbd>F</kbd> | <kbd>Ctrl</kbd><kbd>F</kbd> |
| **Copy** the selected lines, or all shown ones (while the search field does not have the focus) | <kbd>⌘</kbd><kbd>C</kbd> | <kbd>Ctrl</kbd><kbd>C</kbd> |
| Clear the search; with the field empty, close the window | <kbd>Esc</kbd> | <kbd>Esc</kbd> |

**Stack**

| Command | macOS | Windows |
|---------|-------|---------|
| **Start Stacking** / **Build Masters** (in the Stack step) | <kbd>⌘</kbd><kbd>Return</kbd> | <kbd>Ctrl</kbd><kbd>Enter</kbd> |
| **Cancel Stack** (works from every step while a stack runs) | <kbd>⌘</kbd><kbd>.</kbd> | <kbd>Ctrl</kbd><kbd>.</kbd> |
| **Stack Variants…** (opens the dialog of the [stack variants](/guide/stacking#stack-variants)) | – | – |

**Help** (the shortcuts of the Mac work while the help window is in front)

| Command | macOS | Windows |
|---------|-------|---------|
| **Siderea Stack Help** (from every window) | <kbd>⌘</kbd><kbd>?</kbd> | <kbd>F1</kbd> (also the info button in the toolbar) |
| **About Siderea Stack** (version, the credits of the sky catalogs and the licence of LibRaw; on the Mac in the **Siderea Stack** menu) | – | – (menu **Help**) |
| **Back** | <kbd>⌘</kbd><kbd>[</kbd> | <kbd>Alt</kbd><kbd>←</kbd> (also the arrow button of the help window) |
| **Forward** | <kbd>⌘</kbd><kbd>]</kbd> | <kbd>Alt</kbd><kbd>→</kbd> (also the arrow button of the help window) |
| **Find…** | <kbd>⌘</kbd><kbd>F</kbd> | <kbd>Ctrl</kbd><kbd>F</kbd> |

On the Mac, <kbd>⌘</kbd><kbd>[</kbd> and <kbd>⌘</kbd><kbd>]</kbd> are **Previous Frame** and **Next Frame** in the main window and **Back** and
**Forward** in the help window; the window in front decides. In the help window <kbd>⌘</kbd><kbd>+</kbd> and <kbd>⌘</kbd><kbd>−</kbd> still
zoom the image of the main window, not the help text; pinch on a trackpad to enlarge the text, and swipe left or right with two fingers for
Back and Forward.

**Settings:** **Siderea Stack → Settings…** on the Mac and **File → Settings…** or the gear button in the toolbar on Windows; the shortcut is <kbd>⌘</kbd><kbd>,</kbd> on the Mac and <kbd>Ctrl</kbd><kbd>,</kbd> on Windows.

### Buttons

| Command | macOS | Windows |
|---------|-------|---------|
| **Apply** (a module's parameters) | <kbd>⌘</kbd><kbd>Return</kbd> | <kbd>Ctrl</kbd><kbd>Enter</kbd> |
| **Start Stacking** / **Build Masters** | <kbd>⌘</kbd><kbd>Return</kbd> | <kbd>Ctrl</kbd><kbd>Enter</kbd> |

<kbd>Return</kbd> alone only confirms the value in a field, so a module is never applied and a stack never started by accident.

On the Mac (<kbd>⌘</kbd><kbd>Return</kbd>) and on Windows (<kbd>Ctrl</kbd><kbd>Enter</kbd>), the key for a module opened in the [Module Settings window](/guide/window) is the shortcut of **Image → Apply Module**, so it also works while the main window has the focus, for example after you clicked the image to judge the live preview. The Apply buttons of the Stretch and Curves windows carry it themselves.

### Keys that need the focus

These keys belong to a view and work while it has the keyboard focus (click it, or press <kbd>Tab</kbd> until it has the ring). They never take
a key from a text field, the **Speed** slider or a menu.

| Where | Keys |
|-------|------|
| Table or preview of the [Analyze step](/guide/analyze#the-preview) | <kbd>←</kbd> / <kbd>→</kbd> previous or next frame, <kbd>Space</kbd> play and pause, <kbd>X</kbd> leave the shown frame out of the stack or take it back |
| Loupe in the Analyze step | <kbd>Esc</kbd> closes it |
| Picture of the [Export step](/guide/window#the-overlay) with an overlay | <kbd>←</kbd> <kbd>→</kbd> <kbd>↑</kbd> <kbd>↓</kbd> move the selected overlay block by 0.1 % of the picture's height (<kbd>⇧</kbd> by 1 %), <kbd>Tab</kbd> / <kbd>⇧</kbd><kbd>Tab</kbd> select the next or previous block and leave the picture after the last one; VoiceOver gets the same as actions |
| Image while painting the mask | Hold <kbd>Space</kbd> and drag to pan; the mouse paints otherwise (painting needs the pointer) |
| Image window of a [stack variants comparison](/guide/window#comparing-the-variants-of-a-stack) | <kbd>B</kbd> starts and stops the blink through the images of the comparison, <kbd>Space</kbd> pauses it |
| Image (zoomed in) | Arrow keys, <kbd>Page Up</kbd>, <kbd>Page Down</kbd>, <kbd>Home</kbd>, <kbd>End</kbd> scroll |
| Image with the pixel crosshair | <kbd>⌥</kbd> (Windows: <kbd>Alt</kbd>) and an arrow key move it by one pixel (<kbd>⇧</kbd><kbd>⌥</kbd> by ten), <kbd>Esc</kbd> removes it |
| A point of the curve in [Curves](/modules/curves#the-curve-editor) | <kbd>Tab</kbd> moves from point to point, arrow keys move the point by 1 % (<kbd>⌥</kbd> and an arrow key by 0.1 %; Windows: <kbd>Alt</kbd>), <kbd>⌫</kbd> deletes it (Windows: <kbd>Delete</kbd> or <kbd>Backspace</kbd>) |
| A triangle of the [Stretch window](/modules/histogram-stretch#the-stretch-window) | <kbd>Tab</kbd> moves from triangle to triangle, <kbd>←</kbd> / <kbd>→</kbd> move it by 0.0005 (<kbd>⇧</kbd> and an arrow key by 0.01; Windows: <kbd>Shift</kbd>); with VoiceOver, swiping up or down changes it by 0.005 |
| Frames table | <kbd>↑</kbd> / <kbd>↓</kbd> select the previous or next frame, <kbd>Return</kbd> opens the selected frame as an image. |
| Handle between tool panel and canvas (**Tool Panel Width**) | <kbd>←</kbd> / <kbd>→</kbd> narrower or wider |
| Dividers between the chart, the table and the preview of the Analyze step (Windows) | <kbd>←</kbd> / <kbd>→</kbd> or <kbd>↑</kbd> / <kbd>↓</kbd> move the divider |
| **Comparison Divider** of before and after | <kbd>←</kbd> / <kbd>→</kbd> move it by 1 % |
| An entry of the master library (macOS only) | <kbd>Space</kbd> selects, <kbd>Return</kbd> renames, <kbd>⌫</kbd> asks whether to delete it |
| A desktop or a master while you rename it | <kbd>Return</kbd> keeps the name, <kbd>Esc</kbd> leaves it as it was |
| The note of a session | <kbd>Tab</kbd> leaves the field (<kbd>⇧</kbd><kbd>Tab</kbd> goes back) |

### Dialogs

<kbd>Return</kbd> presses the highlighted button and <kbd>Esc</kbd> cancels. The start dialog's **Continue Last Project** is the default, and
**Done** closes **Sessions and Calibration** and **Manage Sessions**; <kbd>Esc</kbd> closes both too. A question that would throw something
away never has that choice as its default: when you remove a desktop, <kbd>Return</kbd> cancels while **Discard and Remove** is selected.

## VoiceOver

This section describes VoiceOver on the Mac. The Windows prototype gives its controls names that a screen reader can read, and says when a stack run or the analysis ends and when a field is solved, but it has no other announcements, no
audio chart, no table navigation, and it has not been tested with Narrator.

- **Step bar.** Each step is read as "Step n of 7", with its progress while it runs, *done* when it is, and *the stack finished* or *the stack
  failed* until you have seen it. The selected step is marked as selected. When you open another step, VoiceOver announces it and the focus
  moves into its content.
- **Module tiles and Module Settings window.** In Linear, Stretch and Finish each module is a button, read as its number and name (for example *3, Rotate*), with the hint *Opens the settings in a window*; VoiceOver marks the module that is open as selected. This holds for [Histogram Stretch](/modules/histogram-stretch), [Arcsinh Stretch](/modules/arcsinh-stretch) and [Curves](/modules/curves) too: they open their own windows. With the keyboard, <kbd>Tab</kbd> moves into the tiles, <kbd>←</kbd> / <kbd>→</kbd> move to the previous or next tile, <kbd>↑</kbd> / <kbd>↓</kbd> a row up or down, and <kbd>Space</kbd> or <kbd>Return</kbd> opens or closes the module; the focused tile has an accent ring. The Module Settings window is a window of its own: with more than one image open its first control is the **Image** menu, and **Apply** says in a hint why it cannot be used when it is dimmed.
- **Announcements.** Siderea Stack speaks when something finishes that you did not wait for: *Processing…* and *Ready* in the status bar, a stack that
  ended (finished, failed or cancelled), *Analysis finished*, *Cache cleared*, *Export finished*, *Frame report exported*, the result of
  **Locate Missing Frames…**, and the error line under a module's controls when the live preview fails.
- **Dock icon.** A stack that ends while Siderea Stack is in the background bounces the Dock icon once and shows a badge (a check mark or an
  exclamation mark) until you come back, see [Stacking](/guide/stacking). On Windows the taskbar button of Siderea Stack flashes instead. A mark on the number of step 3 stays until you open the Stack step.
- **Night chart.** The chart is read as a whole (the number of lights and how many are marked); each point is read with the frame's name, its
  value and *Marked* or *Excluded*. VoiceOver's **audio graph** and chart rotor play the frames in the order they were taken, one series per
  group. The [Analyze step](/guide/analyze#the-night-chart) shows the same frames in its table.
- **Histogram.** It is read with the values of each channel, and its scale (linear or logarithmic).
- **Curves.** Every point of the curve is read as "Point 2 of 5, input 34%, output 41%"; the adjust gesture of VoiceOver (up and down) moves its output by 1 %.
- **Image.** The **Show Mask** switch and menu item announce *Mask shown* and *Mask hidden*; the tint itself is a picture and is not read. The pixel crosshair reads the position and the values of the pixel. Sliders such as the comparison divider and the width of the
  tool panel are adjustable with VoiceOver's adjust gesture.
- **Lists and grids.** The cells of the session overview and the calibration matrix, and the entries of **Manage Sessions**, are read with
  their session, column and contents, with *Warning* in front where a warning mark is shown. The entries of the master library and the
  desktops offer VoiceOver actions (**Rename**, **Show in Finder**, **Delete…**, **Remove Desktop…**). In the mosaic mode each row of the tile table is one sentence (tile, frames, exposure, how far it is behind the best tile, solve state) and can be chosen with the arrow keys; the map beside it is decoration and left out. The **Tiles** switch of a mosaic's image window announces its state, and its legend names every tile.
- **Buttons that cannot be used** say why where it matters: **Start Stacking**, **Apply** and **Continue Last Project** give the reason in their tooltip and as a VoiceOver hint.

## The frame report

The **PDF** of the frame report is a tagged PDF (PDF/UA, ISO 14289-1): it has a language and a title, a structure with one heading 1 and the headings below it
in order, one real table for each table of the report with column headers and row headers, a reading order that follows the page, and embedded fonts, so a
screen reader reads it as a document and not as loose text. A table that goes over a page break repeats its header on the next page for the eye; a screen
reader reads the header once. The round warning mark in the calibration table reads as the word "Warning". Decoration (rules, the boxes behind the numbers,
the page footer) is marked as decoration. The report has no pictures, so there is no alternative text to write. The report is white paper in every color
scheme, with text colors that reach at least 4.5:1. Next to the PDF, **Export Report** writes the same report as an **HTML** page, laid out for the screen
(a main landmark, headings, tables, text from 16 px up, reflow down to 320 px) and a **CSV** with every file of the stack, for those who prefer them. See
[The frame report](/guide/window#the-frame-report).

## Display settings

On the Mac, Siderea Stack follows **Increase Contrast**, **Reduce Transparency** and **Differentiate Without Color** from System Settings → Accessibility → Display.
On Windows it follows a contrast theme (the colors of the window come from the theme); the other two have no counterpart there yet.
What each one changes is described in [Display and accessibility](/guide/window#display-and-accessibility). Secondary text reaches a
contrast of 4.5:1 and the outlines of controls 3:1 on the surfaces they sit on, in the Light and in the Dark color scheme. A state is never told by color or dimming alone: the groups of
the night chart differ by shape too, and marked frames are diamonds.

Under **Siderea Stack → Settings…** (Windows: the gear button in the toolbar) you choose the look yourself, see [Settings](/guide/settings#appearance):

- **Color Scheme:** System, Light or Dark. It applies at once.
- **Text Size:** 100, 115, 130 or 150 %. Text, rows, bars, buttons and columns grow together; it takes effect after a restart.
- **Sheets can be resized.** **Sessions and Calibration**, **Manage Sessions** and the dialog that removes a desktop can be dragged larger or smaller;
  in a small sheet the content scrolls instead of being cut off.
- **Scroll bars** (macOS) follow **Show scroll bars** in System Settings → Appearance (Automatically based on mouse or trackpad, When scrolling, Always).

## What does not work yet

- **Grids are labelled cells, not tables.** On the Mac, the tables of the **Frames** and **Analyze** steps are macOS tables, with sorting and selection. The session
  overview, the calibration matrix and the lists of **Manage Sessions** and the Progress panel are read cell by cell and row by row with a label that
  holds the column; VoiceOver does not offer its table navigation there.
- **The text size does not follow macOS.** macOS has no system-wide text size for Mac apps; Siderea Stack has its own **Text Size** setting (100 to 150 %), which
  needs a restart. It scales the main window; the title bar of the image windows, the help pages and the settings window keep their size. The images
  zoom, and so do the help pages (pinch). Windows has its own text size setting too, and Siderea Stack does not follow it.
- **The help pages are dark on the Mac.** The color scheme applies to the app; the bundled help window and the website keep their dark look. On Windows the help window follows the color scheme.
- **The area behind the image is dark in every color scheme,** on purpose, so faint nebulosity is judged against black. The frame report is always white paper.
- **The pointer shows more than the keyboard in a few places.** The values under the pointer are the pixel readout; the keyboard has the
  [pixel crosshair](/guide/window#zoom-and-pan). A few shortcuts are shown only in tooltips, which need the pointer; all of them are in the tables above. A point of the night chart is selected by a
  click; with the keyboard use the table or the frame keys of the Analyze step.
- **Dragging has a menu twin.** Image windows are moved and resized with the menu **Window**, frames are moved to a group or session with the
  menu **Frame**, and files are opened and added with the menu **File**, so no drag is needed.
- **Image windows are not system windows.** The system's window commands do not reach them. Use the menu **Window** of Siderea Stack, see [Image windows](/guide/window#image-windows).
- **Single keys cannot be changed.** <kbd>Space</kbd>, <kbd>X</kbd> and the arrow keys of the Analyze step work only with the focus in the table
  or the preview; the menu **Frame** has the same commands with modifier keys, which you can remap on the Mac.
- **The PDF of the frame report draws some characters as a question mark.** The font in the PDF has no glyph for every character, for example Chinese
  characters in a file name; they are drawn as a question mark. A screen reader still reads the real characters, because the PDF carries them for those words
  as replacement text; copying the text out of the PDF may give the question marks. The **HTML** and the **CSV** of the report show every character.
- **The PDF of the frame report has no bookmarks.** The reader's sidebar has no outline to jump from; with a screen reader, move through the headings of the document instead.
- **Windows has fewer keyboard paths.** The shortcuts marked with a dash in the tables above are not there yet. The pointer or the buttons are needed for them.

If you find something that does not work with your setup, please tell us which step and which assistive technology you use.
