# Accessibility

Siderea Stack works with the keyboard, with screen readers and with its own display settings. This page lists the shortcuts, what a
screen reader is told, which settings change the look and where the limits are today. It is the same app on macOS, Windows and Linux;
the shortcut tables have a column for the Mac and a column for Windows and Linux.

## Keyboard

Every command in the menus can be reached without a pointer. On the Mac the menus are the menu bar of the system. On Windows and Linux the
same menus sit in a bar under the title bar: **File**, **Edit**, **View**, **Image**, **Window** and **Help**. <kbd>Tab</kbd> reaches the menu titles like any other
control; then <kbd>←</kbd> / <kbd>→</kbd> change the menu, <kbd>↑</kbd> / <kbd>↓</kbd> choose an item, <kbd>Enter</kbd> runs it and <kbd>Esc</kbd> closes the menu.
Every menu item shows its shortcut, and the shortcuts work wherever the keyboard focus is. They are fixed.

<kbd>Ctrl</kbd> takes the place of <kbd>⌘</kbd> and <kbd>Alt</kbd> the place of <kbd>⌥</kbd>. Where the Mac uses <kbd>⌃</kbd> as a third modifier key,
Windows and Linux need another combination: the desktops are <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>1</kbd> to <kbd>9</kbd>, and an image window moves with <kbd>Alt</kbd><kbd>Shift</kbd>
and an arrow key and resizes with <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>Shift</kbd> and an arrow key. A dash in a table means that the command has no shortcut; use its menu item.

While you type in a text field, <kbd>⌘</kbd><kbd>Z</kbd> / <kbd>Ctrl</kbd><kbd>Z</kbd> and the redo key belong to the field. On Windows and Linux the shortcuts with <kbd>Ctrl</kbd><kbd>Alt</kbd>
are not run while you type either, because a keyboard layout such as the German one types characters with that combination (<kbd>AltGr</kbd>).
The keys of the web browser (reload, find, print, zooming the page) do nothing: <kbd>⌘</kbd><kbd>+</kbd> / <kbd>Ctrl</kbd><kbd>+</kbd> and <kbd>⌘</kbd><kbd>−</kbd> / <kbd>Ctrl</kbd><kbd>−</kbd> zoom the image, never the page.

<kbd>Tab</kbd> moves from control to control and <kbd>Shift</kbd><kbd>Tab</kbd> back. On the Mac, switch on **Keyboard navigation** (System Settings → Keyboard) or
**Full Keyboard Access** (System Settings → Accessibility → Keyboard) so that <kbd>Tab</kbd> reaches buttons and pop-up menus, too.

### Menus

**Siderea Stack** menu (Mac only; on Windows and Linux **Settings…** is in **Edit** and **Quit** in **File**)

| Command | macOS | Windows and Linux |
|---------|-------|-------------------|
| **Settings…** (opens the settings window, see [Settings](/guide/settings)) | <kbd>⌘</kbd><kbd>,</kbd> | <kbd>Ctrl</kbd><kbd>,</kbd> (menu **Edit**) |
| **Quit** (**Quit Siderea Stack** on the Mac; the window asks about unsaved changes first) | <kbd>⌘</kbd><kbd>Q</kbd> | <kbd>Ctrl</kbd><kbd>Q</kbd> (menu **File**) |

**File**

| Command | macOS | Windows and Linux |
|---------|-------|-------------------|
| **Open Image…** | <kbd>⌘</kbd><kbd>O</kbd> | <kbd>Ctrl</kbd><kbd>O</kbd> |
| **Open Edit Project…** | – | – |
| **Open Session…** (the saved window layout) | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>O</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>O</kbd> |
| **New Stack…** (opens the [Stack step](/guide/stacking) of the open project) | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>N</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>N</kbd> |
| **Review Frames…** (opens the [Analyze step](/guide/analyze) with all lights) | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>R</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>R</kbd> |
| **New Project…** | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>N</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>N</kbd> |
| **Open Project…** | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>O</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>O</kbd> |
| **Open Recent Project**, **Switch Project…** | – | – |
| **Add to Stack Queue…** (choose project folders for the [stack queue](/guide/stacking#stack-queue)) | – | – |
| **Add Frames to Project…** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>I</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>I</kbd> |
| **Add Folders to Project…** | <kbd>⌥</kbd><kbd>⇧</kbd><kbd>⌘</kbd><kbd>I</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>Shift</kbd><kbd>I</kbd> |
| **Sessions and Calibration…**, **Manage Sessions…**, **Clear Project…**, **Import Master Frames…** | – | – |
| **Show Logs in Finder** (**Show Logs in Explorer** on Windows, **Show Logs in Files** on Linux: the project's `logs` folder) | – | – |
| **Close Image** (closes the image in front) | <kbd>⌘</kbd><kbd>W</kbd> | <kbd>Ctrl</kbd><kbd>W</kbd> |
| **Save Project** | <kbd>⌘</kbd><kbd>S</kbd> | <kbd>Ctrl</kbd><kbd>S</kbd> |
| **Save Snapshot** | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>S</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>S</kbd> |
| **Save Snapshot As…** | <kbd>⌥</kbd><kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>Shift</kbd><kbd>S</kbd> |
| **Save Edit Project…**, **Save Session…** | – | – |
| **Export TIFF (16 bit)…** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>E</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>E</kbd> |
| **Export PNG (16 bit)…** | – | – |
| **Show File Header…** (the FITS or XISF file of the active image) | <kbd>⌘</kbd><kbd>I</kbd> | <kbd>Ctrl</kbd><kbd>I</kbd> |
| **Send to Siderea Viewer** (Mac only) | – | – |

**Edit**

| Command | macOS | Windows and Linux |
|---------|-------|-------------------|
| **Undo** | <kbd>⌘</kbd><kbd>Z</kbd> | <kbd>Ctrl</kbd><kbd>Z</kbd> |
| **Redo** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>Z</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>Z</kbd> |
| **Copy Steps…** (the steps of the image's history, see [Copy steps to another image](/guide/window#copy-steps-to-another-image)) | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>C</kbd> |
| **Paste Steps** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>V</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>V</kbd> |

In a text field the keys undo the typing first. In the Frames step they act on the project, in the other steps on the image, see
[Undo in the project](/guide/window#undo-in-the-project). The strokes of the mask are taken back with **Undo stroke** in the mask section of the module, not with these keys, see [Undo while painting](/guide/masks#undo-while-painting).

**View** (the zoom keys work on the active image window)

| Command | macOS | Windows and Linux |
|---------|-------|-------------------|
| Workflow step 1 to 7 (**Frames**, **Analyze**, **Stack**, **Linear**, **Stretch**, **Finish**, **Export**) | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>1</kbd> to <kbd>⌥</kbd><kbd>⌘</kbd><kbd>7</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>1</kbd> to <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>7</kbd> |
| **History** (shows or hides the history strip below the image) | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>H</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>H</kbd> |
| **Zoom In** | <kbd>⌘</kbd><kbd>+</kbd> and <kbd>⌘</kbd><kbd>=</kbd> | <kbd>Ctrl</kbd><kbd>+</kbd> and <kbd>Ctrl</kbd><kbd>=</kbd> |
| **Zoom Out** | <kbd>⌘</kbd><kbd>−</kbd> | <kbd>Ctrl</kbd><kbd>−</kbd> |
| **Fit in Window** | <kbd>⌘</kbd><kbd>0</kbd> | <kbd>Ctrl</kbd><kbd>0</kbd> |
| **Actual Size** | <kbd>⌘</kbd><kbd>1</kbd> | <kbd>Ctrl</kbd><kbd>1</kbd> |
| **Show Mask** (the mask of the open step as a tint on the image, see [Masks](/guide/masks#showing-the-mask)) | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>K</kbd> |
| **Paint Mask** (paint the mask on the image, see [Masks](/guide/masks#painted-mask)) | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>B</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>B</kbd> |
| **Eraser** (the brush turns into the eraser while painting the mask) | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>E</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>E</kbd> |
| **Loupe at Center** (Analyze step: opens the [loupe](/guide/analyze#the-preview) in the middle of the frame) | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>L</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>L</kbd> |
| **Move Loupe** ▸ **Left**, **Right**, **Up**, **Down** (only while a loupe is open) | <kbd>⌥</kbd> and an arrow key | <kbd>Alt</kbd> and an arrow key |

On the Mac the menu also has the full screen command of the system.

**Image**

| Command | macOS | Windows and Linux |
|---------|-------|-------------------|
| **Apply Module** (the module open in the inspector) | <kbd>⌘</kbd><kbd>Return</kbd> | <kbd>Ctrl</kbd><kbd>Enter</kbd> |
| **Open in GraXpert** | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>G</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>G</kbd> |
| **Stop Waiting for GraXpert** | – | – |

**Frame** (in the Analyze step the transport of the preview, in the Frames step the commands for the selected frames; the same commands as the context menu of the table, see [The Frames step](/guide/window#the-frames-step); without a selection the menu says **No Frames Selected**)

| Command | macOS | Windows and Linux |
|---------|-------|-------------------|
| **Previous Frame**, **Next Frame** (Analyze) | <kbd>⌘</kbd><kbd>[</kbd> / <kbd>⌘</kbd><kbd>]</kbd> | <kbd>Ctrl</kbd><kbd>[</kbd> / <kbd>Ctrl</kbd><kbd>]</kbd> |
| **Play** / **Pause** (Analyze) | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>P</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>P</kbd> |
| **Move to** ▸ **Lights**, **Darks**, **Flats**, **Bias** (Frames) | <kbd>⌃</kbd><kbd>⌘</kbd><kbd>1</kbd> to <kbd>⌃</kbd><kbd>⌘</kbd><kbd>4</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>Shift</kbd><kbd>1</kbd> to <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>Shift</kbd><kbd>4</kbd> |
| **Exclude from Stack** / **Include in Stack** (Analyze: the shown frame; Frames: the selected frames) | <kbd>⌘</kbd><kbd>E</kbd> | <kbd>Ctrl</kbd><kbd>E</kbd> |
| **Open as Image** (Frames, one frame) | <kbd>⌘</kbd><kbd>↓</kbd> | <kbd>Ctrl</kbd><kbd>↓</kbd> |
| **Show in Finder** (Explorer, Files; Frames) | <kbd>⌘</kbd><kbd>R</kbd> | <kbd>Ctrl</kbd><kbd>R</kbd> |
| **Remove from Project** (Frames) | <kbd>⌘</kbd><kbd>⌫</kbd> | <kbd>Ctrl</kbd><kbd>Delete</kbd> |

In a text field <kbd>⌘</kbd><kbd>⌫</kbd> and <kbd>⌘</kbd><kbd>↓</kbd> (<kbd>Ctrl</kbd><kbd>Delete</kbd> and <kbd>Ctrl</kbd><kbd>↓</kbd>) belong to the text, so **Remove from Project** and **Open as Image** do nothing there.

**Stack**

| Command | macOS | Windows and Linux |
|---------|-------|-------------------|
| **Stack Variants…** (the dialog of the [stack variants](/guide/stacking#stack-variants), from any step) | – | – |
| **Cancel Stack** (while a stack runs, from any step) | <kbd>⌘</kbd><kbd>.</kbd> | <kbd>Ctrl</kbd><kbd>.</kbd> |

**Window** (the image windows are not system windows, so these commands are how you reach them; the open image windows are listed in the menu, the one in front is checked)

| Command | macOS | Windows and Linux |
|---------|-------|-------------------|
| **Stack Queue** (opens the dialog of the [stack queue](/guide/stacking#stack-queue)) | – | – |
| **Tile Windows**, **Cascade Windows** | – | – |
| **Sync Views** (every window of the desktop follows the zoom and position of the active one; needs two windows) | – | – |
| **Compare Windows**, **Link Compared Windows**, **Blink Compared Images** (see [Comparing the variants of a stack](/guide/window#comparing-the-variants-of-a-stack)) | – | – |
| **Next Image Window** / **Previous Image Window** | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>→</kbd> / <kbd>⌥</kbd><kbd>⌘</kbd><kbd>←</kbd>, also <kbd>⌘</kbd><kbd>`</kbd> / <kbd>⇧</kbd><kbd>⌘</kbd><kbd>`</kbd> | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>→</kbd> / <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>←</kbd>, also <kbd>Ctrl</kbd><kbd>`</kbd> / <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>`</kbd> |
| **Minimize Image** | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>M</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>M</kbd> |
| **Move Image Window** ▸ **Left**, **Right**, **Up**, **Down** | <kbd>⌃</kbd><kbd>⌘</kbd> and an arrow key | <kbd>Alt</kbd><kbd>Shift</kbd> and an arrow key |
| **Resize Image Window** ▸ **Wider**, **Narrower**, **Taller**, **Shorter** | <kbd>⌃</kbd><kbd>⇧</kbd><kbd>⌘</kbd> and an arrow key | <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>Shift</kbd> and an arrow key |
| **Move Image to Desktop** (the submenu lists the other desktops and **New Desktop**) | – | – |
| **New Desktop** | – | – |
| Show desktop 1 to 9 (the desktops are listed by their names at the end of the menu) | <kbd>⌃</kbd><kbd>⌥</kbd><kbd>1</kbd> to <kbd>⌃</kbd><kbd>⌥</kbd><kbd>9</kbd> | <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>1</kbd> to <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>9</kbd> |

On the Mac the menu also has **Minimize**, **Zoom** and **Bring All to Front** of the system for the main window.

**Help**

| Command | macOS | Windows and Linux |
|---------|-------|-------------------|
| **Siderea Stack Help** (opens the help window) | <kbd>⌘</kbd><kbd>?</kbd> | <kbd>Ctrl</kbd><kbd>?</kbd> |
| **Back**, **Forward** (the pages you opened in the help window; greyed out when there is none to go to) | <kbd>⌘</kbd><kbd>[</kbd> / <kbd>⌘</kbd><kbd>]</kbd> while the help window has the keys | <kbd>Alt</kbd><kbd>←</kbd> / <kbd>Alt</kbd><kbd>→</kbd> in the help window |
| **Find…** (opens the search of the help) | <kbd>⌘</kbd><kbd>F</kbd> while the help window has the keys | <kbd>Ctrl</kbd><kbd>F</kbd> in the help window |
| **About Siderea Stack** (shows the version in the status bar; on the Mac in the **Siderea Stack** menu) | – | – (menu **Help**) |

Each step and each module also has a help button (the info symbol) that opens the page for it.

**File header window** (**Show File Header…**)

| Command | macOS | Windows and Linux |
|---------|-------|-------------------|
| Go to the search field | <kbd>⌘</kbd><kbd>F</kbd> | <kbd>Ctrl</kbd><kbd>F</kbd> |
| Clear the search; with the field empty, close the window | <kbd>Esc</kbd> | <kbd>Esc</kbd> |

### Buttons

| Command | macOS | Windows and Linux |
|---------|-------|-------------------|
| **Apply** (a module's parameters) | <kbd>⌘</kbd><kbd>Return</kbd> | <kbd>Ctrl</kbd><kbd>Enter</kbd> |
| **Start Stacking** / **Build Masters** (in the Stack step, while no stack runs) | <kbd>⌘</kbd><kbd>Return</kbd> | <kbd>Ctrl</kbd><kbd>Enter</kbd> |
| **Cancel Stack** (while a stack runs, in the Stack step) | <kbd>⌘</kbd><kbd>.</kbd> | <kbd>Ctrl</kbd><kbd>.</kbd> |

<kbd>Return</kbd> alone only confirms the value in a field, so a module is never applied and a stack never started by accident. The key for **Apply** is the shortcut of **Image → Apply Module**, so it also works while the focus is on the image.

### Keys that need the focus

These keys belong to a view and work while it has the keyboard focus (click it, or press <kbd>Tab</kbd> until it has the ring). They never take
a key from a text field or a menu.

| Where | Keys |
|-------|------|
| Frames table of the [Frames step](/guide/window#the-frames-step) and table of the [Analyze step](/guide/analyze#the-table) | <kbd>↑</kbd> / <kbd>↓</kbd> select the previous or next frame (<kbd>Shift</kbd> extends the selection), <kbd>Page Up</kbd> / <kbd>Page Down</kbd> a page, <kbd>Home</kbd> / <kbd>End</kbd> the first or last frame, <kbd>⌘</kbd><kbd>A</kbd> / <kbd>Ctrl</kbd><kbd>A</kbd> all frames, <kbd>Return</kbd> / <kbd>Enter</kbd> opens the frame as an image, the menu key or <kbd>Shift</kbd><kbd>F10</kbd> opens the menu of the selected frames |
| A menu of the Frames and Analyze steps (the menu of the frames, of a session, of a preset) | <kbd>↑</kbd> / <kbd>↓</kbd> move, <kbd>Return</kbd> / <kbd>Enter</kbd> or <kbd>Space</kbd> choose, <kbd>Esc</kbd> closes |
| [Night chart](/guide/analyze#the-night-chart) of the Analyze step | <kbd>←</kbd> / <kbd>→</kbd> move to the previous or next frame in the order they were taken, <kbd>Return</kbd> / <kbd>Enter</kbd> or <kbd>Space</kbd> select it (<kbd>Shift</kbd> adds it to the selection or takes it out), <kbd>Esc</kbd> leaves the chart's cursor |
| Limit line of the night chart (the handle at its left edge) | <kbd>↑</kbd> / <kbd>↓</kbd> move the line, <kbd>Delete</kbd>, <kbd>Backspace</kbd> or <kbd>Esc</kbd> remove it |
| Preview of the Frames and Analyze steps with the loupe open | Arrow keys move the loupe in the Frames step (by a quarter of the area it shows); in the Analyze step <kbd>⌥</kbd> / <kbd>Alt</kbd> and an arrow key do (the **Move Loupe** commands). <kbd>Esc</kbd> closes it |
| Picture of the [Export step](/guide/window#the-overlay) with an overlay | <kbd>←</kbd> <kbd>→</kbd> <kbd>↑</kbd> <kbd>↓</kbd> move the selected overlay block by 0.1 % of the picture's height (<kbd>Shift</kbd> by 1 %), <kbd>Tab</kbd> / <kbd>Shift</kbd><kbd>Tab</kbd> select the next or previous block |
| Title bar of an image window | Arrow keys move the window by 10 points (<kbd>⌥</kbd> / <kbd>Alt</kbd> by 1 point), <kbd>Shift</kbd> with an arrow key resizes it |
| Image while painting the mask | Hold <kbd>Space</kbd> and drag to pan; the mouse paints otherwise (painting needs the pointer) |
| Image windows while a blink of a [stack variants comparison](/guide/window#comparing-the-variants-of-a-stack) runs | <kbd>Space</kbd> pauses and resumes it, <kbd>←</kbd> / <kbd>→</kbd> step to the previous or next image |
| Module tiles in the tool panel | <kbd>Tab</kbd> moves into the tiles, <kbd>←</kbd> / <kbd>→</kbd> move to the previous or next tile, <kbd>↑</kbd> / <kbd>↓</kbd> a row up or down, <kbd>Space</kbd> or <kbd>Return</kbd> / <kbd>Enter</kbd> opens the module |
| A point of the curve in [Curves](/modules/curves#the-curve-editor) | <kbd>Tab</kbd> moves from point to point, arrow keys move the point by 1 % (<kbd>Shift</kbd> and an arrow key by 10 %), <kbd>Delete</kbd> or <kbd>Backspace</kbd> deletes it |
| An entry of the master library | <kbd>Space</kbd> selects, <kbd>Return</kbd> / <kbd>Enter</kbd> renames, <kbd>Delete</kbd> or <kbd>Backspace</kbd> asks whether to delete it |
| A desktop, a master or a tile while you rename it | <kbd>Return</kbd> / <kbd>Enter</kbd> keeps the name, <kbd>Esc</kbd> leaves it as it was |
| Settings window | <kbd>Esc</kbd> closes it |

### Dialogs

<kbd>Esc</kbd> closes a dialog, and <kbd>Tab</kbd> stays inside it while it is open. A dialog that asks a question starts on its cancel button and
<kbd>Return</kbd> / <kbd>Enter</kbd> alone chooses nothing there. The question about unsaved edits has no default: <kbd>Esc</kbd> and <kbd>Return</kbd> / <kbd>Enter</kbd> both cancel,
so a key never throws edits away. When you remove a desktop, <kbd>Return</kbd> / <kbd>Enter</kbd> moves its images to the chosen desktop, but cancels while **Discard and Remove** is selected.

## Screen readers

Siderea Stack draws its window as a web page, so the screen reader of your system reads what the app tells it with roles, names and live
regions: VoiceOver on the Mac, Narrator or NVDA on Windows, Orca on Linux. What follows is what the app provides; how it is spoken depends on the screen reader.

- **Step bar.** The bar is a navigation named **Workflow**. Each step is a button read as its name and number ("Frames, step 1 of 7"), with *done* added when it is, and the open step is marked as the current step.
- **Menus.** On the Mac the menus are those of the system. On Windows and Linux the menu bar is a menu bar with menus, submenus and checkable items (the active image window and the shown desktop are checked); an item that cannot be used is marked as unavailable.
- **Tool panel and inspector.** The tool panel is a navigation named after the step, the tiles are a group named **Modules** and each tile is a button named after its module. The open module's inspector is a region named “*module* settings”; every number field is read with its label and value, and a **Previewing…** line or the error of the live preview is spoken as it changes. The **History** is a list in which the open step is marked as the current step.
- **Announcements.** Siderea Stack speaks when something finishes that you did not wait for: **Working…** and the messages in the status bar, *Analysis finished.*, a stack that started, finished, failed or was cancelled (*Started with 24 frames*, *Done in …*, *Failed: …*, *Cancelled*), *This image has been exported.*, *Left out of the stack: 3* after you left frames out in the Analyze step, and the progress of adding frames and of the analysis. An error that stops what you did is spoken as an alert, at once.
- **Tables.** The frames table of the Frames step and the table of the Analyze step are grids: the screen reader hears the number of rows and columns, the sort order of a column and which rows are selected. Each row is read as one sentence (file name, status, session, group, and *Excluded* or *Reference* where it applies), and the row you move to with the arrow keys is the one that is read. The calibration matrix of **Sessions and Calibration** is a table with column and row headers, and each cell has a label with its session and column.
- **Night chart.** The chart is a group with a text summary; <kbd>Tab</kbd> focuses it, and <kbd>←</kbd> / <kbd>→</kbd> read the frames one by one in the order they were taken, each with its name and value. The limit line is a slider with a value that is read (*Not set* until you set it). The [Analyze step](/guide/analyze#the-night-chart) shows the same frames in its table.
- **Stack run.** The progress of a run and of each of its steps is a progress bar with a value; the log is a focusable log region that you can read line by line.
- **Image.** An image window is a region named after the file, and its picture is read as the file's name and size in pixels; the image itself is not described. The histogram is a graphic named **Histogram of the image**. A point of the curve in Curves is a button read as “Point 2: input 0.340, output 0.410”.
- **Export preview.** The overlay on the preview is one focusable area that tells you how to move a block. What is selected is spoken as it changes (the block and its margins); the arrow keys and <kbd>Tab</kbd> work as in the table above.
- **Desktops.** The desktops are a group of buttons; each says its name and *shown* for the one you see, and a line says how many windows the desktop holds.
- **Dialogs and questions** are modal dialogs or alert dialogs with a name; the focus moves into them and stays there until they close.
- **Background.** A stack that ends while Siderea Stack is in the background shows a badge (a check mark or an exclamation mark) on the Dock icon and bounces it once on the Mac; on Windows and Linux the taskbar button flashes instead. A cancelled stack says nothing, see [Stacking](/guide/stacking).

## The frame report

The **PDF** of the frame report is a tagged PDF (PDF/UA-1): it has a language and a title, a structure with one heading 1 and the headings below it
in order, one real table for each table of the report with column headers and row headers, a reading order that follows the page, bookmarks for the headings, and embedded fonts, so a
screen reader reads it as a document and not as loose text. A table that goes over a page break repeats its header on the next page for the eye; a screen
reader reads the header once. The round warning mark in the calibration table reads as the word “Warning”. Decoration (rules, the boxes behind the numbers,
the page footer) is marked as decoration. The report has no pictures, so there is no alternative text to write. Next to the PDF, **Export Report** writes a **CSV** with every file of the stack, for those who
prefer a list. See [The frame report](/guide/window#the-frame-report).

## Display settings

Siderea Stack has its own display settings; they are in the toolbar and in the settings window, see [Settings](/guide/settings#appearance):

- **Appearance:** **System**, **Light**, **Dark** or **Red Light**. **System** follows the light or dark look of macOS, Windows or your Linux desktop while the app runs, and the others fix it. **Red Light** is for the night at the telescope: every color of the window becomes a red on near black, so no blue or green light disturbs your dark adaptation. It applies at once; the help window follows **Red Light** too.
- **Text Size:** 100, 115, 130 or 150 %. Text, rows, bars, buttons and the width of the tool panel grow together; lines and spaces do not. It applies at once.

The area behind the image is dark in the **Light** and **Dark** looks, on purpose, so faint nebulosity is judged against black; in **Red Light** it is red like the rest.
A state is never told by color or dimming alone: the groups of the night chart differ by shape too, marked frames are diamonds and excluded frames are open circles, and the step bar marks a finished step with a check mark.
What each setting does is also described in [Display and accessibility](/guide/window#display-and-accessibility).

## What does not work yet

- **The window does not follow the accessibility settings of the system.** **Increase Contrast**, **Reduce Transparency**, **Reduce Motion**, **Differentiate Without Color** and the contrast themes of Windows change nothing in Siderea Stack, and neither does the system's text size. The window follows only the light or dark look of the system; use **Appearance** and **Text Size** instead.
- **Screen readers read less of the image than of the rest.** The histogram is only named, not read value by value, and a mask tint and the loupe are pictures. The pixel values under the pointer appear in the status bar and are not read; the keyboard has no way to ask for them.
- **The overlay on the Export preview has no actions.** A screen reader gets the selection and the key help, but not extra actions such as “move left”; use the arrow keys.
- **The pointer shows more than the keyboard in a few places.** The loupe opens by a click or a drag in the preview, painting the mask and selecting a group of frames in the night chart with a rectangle need the pointer, and a few shortcuts are shown only in tooltips, which need the pointer; all of them are in the tables above.
- **Dragging has a menu twin.** Image windows are moved and resized with the menu **Window**, frames are moved to a group or session with the menu of the frames, and files are opened with the menu **File** and the buttons of the Frames step, so no drag is needed.
- **Image windows are not system windows.** The system's window commands do not reach them. Use the menu **Window** of Siderea Stack, see [Image windows](/guide/window#image-windows).
- **Single keys cannot be changed.** The arrow keys, <kbd>Space</kbd> and <kbd>Return</kbd> of a table or a chart work only with the focus in it. The shortcuts of the menus are fixed too.
- **The help window keeps the look of the docs.** The help pages are dark; only **Red Light** changes them.
- **The frame report is written in English,** whatever language the app uses. **Export Report** writes the PDF and the CSV, no web page.
- **The PDF of the frame report draws some characters as a question mark.** The font in the PDF has no glyph for every character, for example Chinese
  characters in a file name; they are drawn as a question mark. A screen reader still reads the real characters, because the PDF carries them for those words
  as replacement text; copying the text out of the PDF may give the question marks. The **CSV** of the report shows every character.

If you find something that does not work with your setup, please tell us which step, which system and which screen reader you use.
