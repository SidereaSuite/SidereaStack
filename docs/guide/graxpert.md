# Open in GraXpert

[GraXpert](https://graxpert.com) removes gradients and noise and is a common step after stacking. **Open in GraXpert**
hands the image in front to GraXpert and takes the result back as a new image: one
click there, one click back.
You operate GraXpert yourself; Siderea Stack only passes the image and picks up what GraXpert saves.

GraXpert is a separate program with its own license. Siderea Stack does not include it; install it from its own website.

## How it works

1. Open the image and choose **Image → Open in GraXpert** (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>G</kbd> / <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>G</kbd>), or the **GraXpert**
   tile under **Image** (its tooltip says **Open in GraXpert**) in the tool panel of the Linear, Stretch and Finish steps. Siderea Stack writes the image as a
   linear 32-bit float FITS file, as it is at this point of the history and without the display stretch, into the
   exchange folder and starts GraXpert with that file. The status bar says **Opened in GraXpert, waiting for the result…**.
2. In GraXpert, do your work and save the result **into the same folder**, as a FITS or XISF file. GraXpert usually names it like the file it
   was given with `_GraXpert` added; any newer image file in the folder counts, those named like that come first.
3. When the file is complete, Siderea Stack opens it as a new image in a window of its own, without asking; the image you sent keeps its history as it is.
4. If Siderea Stack refuses the result (another size or number of channels, or a file it cannot read), it says why in the status bar and stops waiting:
   save a corrected result and send the image again. A TIFF file in the exchange folder is noticed but cannot be read: save FITS or XISF.

To stop waiting, for example because you closed GraXpert without saving, choose **Image → Stop Waiting for GraXpert**. While an image is waiting, the tile's tooltip says so, and sending the same image again replaces the first wait.

## What is kept

- The result must have **the same size and number of color channels** as the image sent. Otherwise Siderea Stack does not open it
  and says why.
- The header and the world coordinates (WCS) of the image sent are kept; only the pixels come from the result. The
  geometry does not change, so the coordinates stay valid.
- The result is a new image with no history of its own, and it is not tied to the result file in the exchange folder.
- An edit project that holds a **GraXpert** step from an older version is not a module with values: opening such a project stops at
  that step with a message, because GraXpert cannot be run again from Siderea Stack.

## Settings

In the settings, the group **GraXpert** has the **GraXpert program** (**Automatic** looks in the usual places of your system, see below) and the **Exchange folder** (**Automatic** is `cache/graxpert` in the project, without a project a temporary
folder). **Choose…** picks another program or folder, **Use automatic** goes back. See [Settings](/guide/settings#tools).

Where Siderea Stack looks for GraXpert:

| System | Places |
|--------|--------|
| macOS | an app whose name starts with `GraXpert`, in `/Applications`, then in `~/Applications` |
| Windows | `GraXpert.exe`, in a folder `GraXpert` or directly in `%LOCALAPPDATA%\Programs` and `%ProgramFiles%` |
| Linux | `graxpert` in the folders of `PATH`, then `~/.local/bin/graxpert`, `/opt/GraXpert/GraXpert`, `/usr/local/bin/graxpert`, then an AppImage whose name starts with `GraXpert` in `~/Applications` or `~/Downloads` |

If GraXpert is not found, Siderea Stack says **GraXpert was not found.** and shows the address of the download page, which you can copy with **Copy link**; the app opens no web pages itself.
