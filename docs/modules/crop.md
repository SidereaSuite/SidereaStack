# Crop

**Step:** Linear

Cuts margins off the image. You give a number of pixels for each side, and everything outside is removed. Use
it to trim stacking edges, to frame a target or to drop a corner with a defect.

## Parameters

| Parameter | Range | Default | Effect |
|-----------|-------|---------|--------|
| Format | Free, 1:1, 2:3, 3:4 | Free | The shape of the rectangle you draw on the image. **Free** has no fixed shape. It does not change what **Apply** cuts: that is always the four margins. |
| Top | 0…10000 px | 0 | Rows removed from the top. |
| Bottom | 0…10000 px | 0 | Rows removed from the bottom. |
| Left | 0…10000 px | 0 | Columns removed from the left. |
| Right | 0…10000 px | 0 | Columns removed from the right. |

With all margins at 0 the image stays as it is. If the margins leave nothing of the image,
the module shows an error instead of a result.

## Drawing the rectangle on the image

You do not have to type the margins: drag over the image to draw the area you want to keep. The rest is dimmed, and a plate shows the size of the rectangle in pixels. Then change it the way you resize a window:

- Drag any **edge** to move just that side, a **corner** to move two sides at once.
- Drag **inside** the rectangle to move it as a whole.
- Drag **outside** it to draw a new one.

A small **cross** marks the center of the rectangle, so you can place an object exactly in the middle; it follows the rectangle while you draw, resize and change the format, and is only a guide: **Apply** still cuts by the four edges.

Two vertical and two horizontal lines divide the rectangle into 3 × 3 equal fields, the rule of thirds, to help you compose the crop; they follow the rectangle like the cross and are also only a guide.

Choose a **Format** (1:1, 2:3 or 3:4) to keep the rectangle in that shape while you draw and resize it. The format only applies to what you draw: choosing one does not draw a rectangle, you still drag it out. If a rectangle is already there, switching the format reshapes it around its centre to about the same area, so you can try 1:1, 2:3 and 3:4 one after the other. The rectangle lies or stands as you draw it: drag taller than wide and 2:3 stands up. Dragging an edge grows the other side evenly around its middle, dragging a corner keeps the opposite corner. With **Free** selected, nothing is fixed. Typing a margin does not follow the format.

The four fields follow the rectangle, and typing a margin moves the rectangle. **Apply** cuts it out. While the rectangle is open the window shows the whole image under it, not the live preview of the cut. Scrolling and pinching still move and zoom the image; the mouse draws instead of panning. The rectangle stays inside the image and keeps a side of at least 8 pixels. After **Apply** the margins return to 0.

## How it works

The result keeps the pixels inside the rectangle the margins leave. Mono and color images are cropped alike;
the file information (exposure time, filter and so on) is kept.

If the top-left corner moves by an odd number of pixels, the Bayer pattern of an undebayered image moves with
it. Siderea Stack updates the pattern, so Debayer still gets the colors right after cropping.

## Tips

- Crop after stacking: stacked images are often left with ragged, darker or empty borders.
- To remove ragged borders, draw the rectangle just inside the data.
- The live preview works on a reduced copy of the image; the margins are scaled to match, so the preview
  shows the same section that **Apply** will cut.
