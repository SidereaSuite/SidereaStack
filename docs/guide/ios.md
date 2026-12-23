# Siderea Viewer on iPhone and iPad {#siderea-on-iphone-and-ipad}

The Siderea Viewer for iPhone and iPad **shows** your finished results, for example at the telescope or on the
couch. It does no stacking and no editing; the projects stay on your Mac.

::: warning Mac only
Siderea Viewer gets its projects from your Mac through iCloud Drive. Siderea Stack on Windows and Linux has no hand-over to the viewer: there is no **Send to Siderea Viewer** command and no **Mirror results to iCloud Drive** setting on those systems.
:::

## Set up

1. Sign in to the same Apple Account on the Mac and on the iPhone or iPad, with **iCloud Drive** switched on.
2. On the Mac, open **Siderea Stack → Settings…** and check that **Mirror results to iCloud Drive** is on (it is by
   default). The switch appears only while iCloud Drive is set up on the Mac.
3. Stack a project. When the stack is done, Siderea Stack copies it to **iCloud Drive → Siderea** on the Mac.
4. Open the app on the iPhone or iPad. The project appears in the list as soon as iCloud has synced it.

## What is mirrored

For every finished stack of a project, in the folder **iCloud Drive/Siderea/\<project\>/** (a project name with characters a folder name cannot hold, such as `/`, gets a short code behind it so that two projects never share a folder):

| File | Content |
|------|---------|
| `<name>.fits` | The result itself, 32-bit float. The app downloads it only when you open the image. |
| `<name>.jpg` | A preview with the long edge at 2048 pixels, stretched like the Mac shows it (the **Share** export preset). The result list and, in the wide layout, the strip above the image use it. |
| `project.json` | Name, object, date, total exposure and the list of results, each with its frames, exposure and sessions. |

Images you export from Siderea Stack into the project's `export` folder are mirrored too, but only as a JPEG preview named
`export-<name>.jpg` (a JPEG export is copied as it is): so an edited image reaches the iPhone after you export it and the next
stack run has finished. The viewer shows them in the project like a stack, without **Load Full Resolution**. Other files in the
export folder, such as frame report PDFs, are not copied.

Frames, calibration masters and the cache are **not** copied. Deleting a result in Siderea Stack removes its files
from the folder at the next sync. Files you put into the folder yourself are left alone.

Mirroring happens when a stack run ends, also a run from the stack queue. You can switch it off for all projects in
**Siderea Stack → Settings… → Stacking**, or for one project with **Mirror results to iCloud Drive** in the
Stack step. A project that has never been mirrored does not appear in the app.

## Sending the open image

To look at an image you are editing, choose **File → Send to Siderea Viewer** (it is dimmed while no image is open or iCloud Drive is not set up). Siderea Stack sends the image of the active image window as it looks on the screen, as a JPEG with the long edge at 2048 pixels, into the project you have open (without a project, into a project called **Siderea**). It shows up in the project's list as an entry named after the image, and sending again replaces it. Only what you send is copied: the viewer does not follow your editing steps by itself.

## Looking at an image

- **Projects:** every mirrored project with a preview, object name, date and total exposure.
- **Red Light:** the moon button above the project list shows the app in red on near black for the night at the telescope; tap it again for the dark look. The image keeps its colors.
- **Project:** the results as a list (in the wide layout as a strip above the image), each with its date, frames, exposure and number of sessions. Tap one to open it.
- **Delete a result:** swipe a result in the list to the left and tap **Delete** (on an iPad, press and hold its preview). The result leaves the iCloud folder on all your devices; the Mac keeps it in the project and does not copy it again. Delete it in Siderea Stack as well to get rid of it there.
- **Image:** pinch to zoom, drag to move, double-tap for 1:1. The preview shows right away; the full FITS
  file loads in the background, with progress while iCloud downloads it.
- **Auto-Stretch:** switches between the auto-stretch (like the Mac) and the linear data.
- **Histogram:** shows or hides the histogram.
- **Image summary:** a line at the top of the picture with the date, frames, exposure time and number of sessions of the stack.
- **Info:** the date, frames, total exposure, the sessions with their frames and hours, filter, gain, temperature and, if the image was plate solved, the field of view and
  pixel scale.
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
