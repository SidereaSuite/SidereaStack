# Crop

**Step:** Linear

Cuts margins off the image. You give a number of pixels for each side, and everything outside is removed. Use
it to trim stacking edges, to frame a target or to drop a corner with a defect.

## Parameters

| Parameter | Range | Default | Effect |
|-----------|-------|---------|--------|
| Format | Free, 1:1, 2:3, 3:4 | Free | The shape of a rectangle drawn on the image. This window does not draw a rectangle, so the choice changes nothing: **Apply** always cuts the four margins. |
| Top | 0…10000 px | 0 | Rows removed from the top. |
| Bottom | 0…10000 px | 0 | Rows removed from the bottom. |
| Left | 0…10000 px | 0 | Columns removed from the left. |
| Right | 0…10000 px | 0 | Columns removed from the right. |

With all margins at 0 the image stays as it is. If the margins leave nothing of the image,
the module shows an error instead of a result.

## Setting the margins

Set the four margins in the settings. The live preview shows the image with the margins cut off, so you see what **Apply** will give. After **Apply** the margins return to 0.

## How it works

The result keeps the pixels inside the rectangle the margins leave. Mono and color images are cropped alike;
the file information (exposure time, filter and so on) is kept.

If the top-left corner moves by an odd number of pixels, the Bayer pattern of an undebayered image moves with
it. Siderea Stack updates the pattern, so Debayer still gets the colors right after cropping.

## Tips

- Crop after stacking: stacked images are often left with ragged, darker or empty borders.
- To remove ragged borders, set the margins just inside the data.
- The live preview works on a reduced copy of the image; the margins are scaled to match, so the preview
  shows the same section that **Apply** will cut.
