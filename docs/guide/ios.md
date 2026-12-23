# Siderea Viewer on iPhone and iPad {#siderea-on-iphone-and-ipad}

The Siderea Viewer for iPhone and iPad **shows** your finished results, for example at the telescope or on the
couch. It does no stacking and no editing; the projects stay on your Mac.

## Set up

1. Sign in to the same Apple Account on the Mac and on the iPhone or iPad, with **iCloud Drive** switched on.
2. On the Mac, open **Siderea Stack → Settings…** and check that **Mirror results to iCloud Drive** is on (it is by
   default).
3. Stack a project. When the stack is done, Siderea Stack copies it to **iCloud Drive → Siderea** on the Mac.
4. Open the app on the iPhone or iPad. The project appears in the list as soon as iCloud has synced it.

## What is mirrored

For every finished stack of a project, in the folder **iCloud Drive/Siderea/\<project\>/** (a project name with characters a folder name cannot hold, such as `/`, gets a short code behind it so that two projects never share a folder):

| File | Content |
|------|---------|
| `<name>.fits` | The result itself, 32-bit float. The app downloads it only when you open the image. |
| `<name>.jpg` | A preview with the long edge at 2048 pixels, stretched like the Mac shows it (the **Share** export preset). The result list and, in the wide layout, the strip above the image use it. |
| `<name>.report.html` | The frame report of the stack. |
| `project.json` | Name, object, date, total exposure and the list of results, each with its frames, exposure and sessions. |
| `field.jpg` | The reference frame with the objects of the sky drawn in, see below. |

The image you have open and active in Siderea Stack is mirrored as well, as the entry **Current image** (or the image's name): a
few seconds after every editing step, undo or redo, and when you make another image active, it is replaced by a JPEG of the
image as the window shows it. The app checks for changes every few seconds while it is open, so you see the current state on the
iPhone or iPad without doing anything; iCloud itself needs a moment to deliver the file, from a few seconds up to a minute.
Only the committed steps count, not the live preview while you drag a slider. It is one file per project, `current.jpg`,
and it stays after you close the image, as the last state. A project that is not open as a folder (an image opened on its
own) is not mirrored.

**Field.** When the stack's reference frame has been [solved in the Analyze step](./analyze#what-is-in-the-image), the project also gets the entry **Field** at the top of its results: the reference frame, stretched like the other previews, with the objects of the sky drawn into it as in Analyze (deep-sky objects as outlines or crosses, named stars as rings, each with its label, in the app's language). The picture is made on the Mac, so the iPhone or iPad needs no catalogs; it opens in the viewer like any other image, with zoom, but without a full-resolution file. Mirroring never solves anything: only a stored, still valid solution of the reference frame counts. If the reference frame has none (not solved, not found, or the file or the Bayer pattern changed since), there is no **Field**, and one mirrored earlier is removed, so the app never shows the field of a frame that is no longer the reference. The Mac draws it again after every stack, after another reference frame is chosen and after a solve in Analyze finishes, and not at all when nothing about the frame or its solution changed. You cannot delete the **Field** on the iPhone; it comes and goes with the reference frame.

Images you export from Siderea Stack into the project's `export` folder are mirrored too, but only as a JPEG preview named
`export-<name>.jpg` (a JPEG export is copied as it is): so an edited image reaches the iPhone after you export it, not
while you edit it. The viewer shows them in the project like a stack, without **Load Full Resolution**. Other files in the
export folder, such as frame report PDFs, are not copied.

Frames, calibration masters and the cache are **not** copied. Deleting a result in Siderea Stack removes its files
from the folder at the next sync. Files you put into the folder yourself are left alone.

Mirroring happens after every stack, after every export, after deleting a result and when the reference frame or its solution changes. You can switch it off for all projects in
**Siderea Stack → Settings… → iPhone and iPad**, or for one project with **Mirror results to iCloud Drive** in the
Stack step. A project that has never been mirrored does not appear in the app.

## Looking at an image

- **Projects:** every mirrored project with a preview, object name, date and total exposure.
- **Red Light:** the moon button above the project list shows the app in red on near black for the night at the telescope; tap it again for the dark look. The image keeps its colors.
- **Project:** the results as a list (in the wide layout as a strip above the image), the **Field** first if there is one, each with its date, frames, exposure and number of sessions. Tap one to open it.
- **Delete a result:** swipe a result in the list to the left and tap **Delete** (on an iPad, press and hold its preview). The result leaves the iCloud folder on all your devices; the Mac keeps it in the project and does not copy it again. Delete it in Siderea Stack as well to get rid of it there.
- **Image:** pinch to zoom, drag to move, double-tap for 1:1. The preview shows right away; the full FITS
  file loads in the background, with progress while iCloud downloads it.
- **Auto-Stretch:** switches between the auto-stretch (like the Mac) and the linear data.
- **Histogram:** shows or hides the histogram.
- **Image summary:** a line at the top of the picture with the date, frames, exposure time and number of sessions of the stack.
- **Info:** the date, frames, total exposure, the sessions with their frames and hours, filter, gain, temperature and, if the image was plate solved, the field of view and
  pixel scale.
- **Frame Report:** opens the frame report of the stack.
- **Share:** sends the preview JPEG.
- **Load Full Resolution:** downloads the full FITS file and shows it in place of the preview. While you zoom in, the app shows the part you look at in full resolution.

## Layouts

The app follows the window width that iOS reports. In a narrow window it goes from the list to the project to the
image. In a wide window it shows the projects next to the content. Usually that means iPhone narrow, iPad wide, but a
large iPhone (Plus, Pro Max) in landscape shows the wide layout, and an iPad in Split View or Slide Over the narrow one.
The **iPhone Duo** folded behaves like an iPhone; unfolded it behaves like an iPad, with the info beside the image.
Folding or unfolding keeps the same image, the zoom and the visible detail.

::: warning Known limit
The app chooses its layout from the window width that iOS reports and does not detect the hinge of a foldable. Nothing is moved away from the fold, so a part of the image or of a control can sit on the hinge. The wide layout on the unfolded Duo relies on iOS reporting the regular width class there; this has not been checked on the device yet.
:::
