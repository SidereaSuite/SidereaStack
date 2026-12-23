# Open in GraXpert

[GraXpert](https://graxpert.com) removes gradients and noise and is a common step after stacking. **Open in GraXpert**
hands the image in front to GraXpert and takes the result back as a new image (on Windows as a step of the history): one
click there, one click back.
You operate GraXpert yourself; Siderea Stack only passes the image and picks up what GraXpert saves.

GraXpert is a separate program with its own license. Siderea Stack does not include it; install it from its own website.

## How it works

1. Open the image and choose **Image → Open in GraXpert** (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>G</kbd>, on Windows <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>G</kbd>), or the **GraXpert**
   tile under **Image** (its tooltip says **Open in GraXpert**) in the panel of the Linear, Stretch and Finish steps. Siderea Stack writes the image as a
   linear 32-bit float FITS file, as it is at this point of the history and without the display stretch, into the
   exchange folder and starts GraXpert with that file.
2. The status bar shows **Opened in GraXpert, waiting for the result…** with **Load Result…** and **Cancel**.
3. In GraXpert, do your work and save the result **into the same folder**. GraXpert usually names it like the file it
   was given with `_GraXpert` added. Any new image file in the folder counts.
4. When the file is complete, Siderea Stack asks **Open the result from GraXpert?**. **Open Result** opens it as a new image in a
   window of its own; the image you sent keeps its history as it is. On Windows the question is **Use the result from
   GraXpert?**, and **Use Result** adds a new history step named **GraXpert**. **Not Now** stops the waiting; **Load
   Result…** still works. If Siderea Stack refuses the result (another size or number of channels), it stops waiting as well:
   save a corrected result and fetch it with **Load Result…**.

If GraXpert saves somewhere else or in another name, use **Image → Load GraXpert Result…** (or **Load Result…** in the
status bar): the file dialog opens in the exchange folder and reads FITS, XISF and TIFF (on Windows FITS and XISF).

## What is kept

- The result must have **the same size and number of color channels** as the image sent. Otherwise Siderea Stack does not open it
  and says why.
- The header and the world coordinates (WCS) of the image sent are kept; only the pixels come from the result. The
  geometry does not change, so the coordinates stay valid.
- The new image has the result file in the exchange folder behind it: a snapshot goes next to it.
- The **GraXpert** step (Windows and older edit projects) is not a module with values. An edit project can store it, but opening such a project stops at
  that step with a message: GraXpert cannot be run again from Siderea Stack.

## Settings

Under **Settings → Tools** you can choose the GraXpert app (by default Siderea Stack looks in `/Applications` and
`~/Applications`, on Windows for `GraXpert*.exe` in `Program Files` and `%LOCALAPPDATA%\Programs`) and the exchange folder (by default `cache/graxpert` in the project, without a project a temporary
folder). See [Settings](/guide/settings#tools).

If GraXpert is not found, Siderea Stack says so and offers **Choose GraXpert…** and a link to the download page.
