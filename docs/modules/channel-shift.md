# Channel Shift

**Step:** Linear

Lines up the red, green and blue channels. Atmospheric dispersion and the lenses of a refractor or camera lens bend the
colors by slightly different amounts, so the three channels of a star do not lie exactly on top of each other: the star gets a
red fringe on one side and a blue one on the other. The module moves whole channels by fractions of a pixel until the
stars match again.

It shifts channels only (left, right, up, down). It does not scale or rotate a channel, so it cures dispersion and a
constant offset, not every kind of chromatic aberration.

The module needs a color image. A mono image, or a Bayer mosaic that has not been debayered, is rejected.

## Parameters

| Parameter | Range | Default | Effect |
|-----------|-------|---------|--------|
| Mode | Automatic, Manual | Automatic | **Automatic** measures the shifts on the stars of your image. **Manual** takes the shifts you type in. |
| Reference channel | Red, Green, Blue | Green | Only in Automatic mode. This channel stays where it is; the other two are moved onto it. Green is the usual choice: a color camera has twice as many green pixels, so it is the sharpest channel. |
| Red X shift, Red Y shift, Green …, Blue … | −10 … 10 px | 0 | Only in Manual mode. How far the channel moves to the right (X) and down (Y), in pixels. Negative values move it left and up. |

## Channel previews

Below the parameters the panel shows the three channels apart: a small crop around the brightest star of the part of the image you see,
as one gray picture per channel (**Red**, **Green**, **Blue**). The row **Current** shows the image as it is now, the row **Preview**
with your settings. All six pictures use the same display curve, one pixel of the image is one block, so you can see whether the three
channels of the star lie on top of each other. The crops follow the image when you scroll or zoom, and they need the live preview to be on.
When you change a setting, the old pictures stay, dimmed, until the new ones are ready. A mono image, or a Bayer mosaic that has not been debayered, has no
channels to show; the panel says so instead of waiting. The same happens when the module cannot run, for instance in **Automatic** mode
with too few stars to measure: the panel then says the channels cannot be shown and points to the message above it, which names the reason.

Under the pictures, **Star profile** cuts through the same star along the horizontal and along the vertical, as one curve per channel
(red, green, blue), again as **Current** and **Preview**. Every curve is divided by its own peak, because the blue channel is much
fainter than the green one, so only the positions of the peaks compare. A shift between the channels shows as peaks that lie beside
each other; when the channels match, the three peaks stand on top of each other. Under each pair, **Distance from green** gives how far
the red and the blue star lie from the green one, horizontally and vertically, in pixels. A shift of a fraction of a pixel, which the
gray pictures barely show, is easy to see here.

## When to use it

Use it on the linear image, early: after [Debayer](./debayer) and before
[Gradient Removal](./gradient-removal), [Background Neutralization](./background-neutralization) and
[Color Calibration](./color-calibration), because those work on every channel separately. Zoom into a bright star: a red and a
blue edge on opposite sides of it is what this module removes.

Leave the mode on **Automatic** first. After you apply it, the history shows what was measured, for example
`Automatic: R +0.42 / −0.10 px, B −0.31 / +0.05 px`: the red channel moved 0.42 px to the right and 0.10 px up. If the
automatic measurement fails (see below), switch to **Manual** and move the values until the fringes are gone.

## How it works

In **Automatic** mode the module finds the stars in each channel and pairs every star with the nearest star of the reference
channel, at most 10 px away. The distances of the pairs are almost the same everywhere in the picture; the module takes their
median, throws away the pairs that disagree by more than 1.5 px (wrong partners) and averages the rest. At least 8 pairs must
agree for each channel.

Each channel is then moved by that distance with Lanczos resampling (6 × 6 pixels), which is sharp and keeps the star profile.
A channel that does not move is copied bit for bit, so the reference channel is never touched. At the edge, the border pixel
is repeated, so no black or empty border appears.

The result of a part of the picture shown in the live preview uses the measurement of the whole image, so what you see is what
Apply gives. A step mask works as for every module.

## Errors

- **Channel Shift needs a color image.** The image has one channel. If it is a mosaic from a one-shot-color camera, debayer it first.
- **Too few stars found in all three channels to measure the shift.** The picture holds too few stars, they are too faint, or the
  channels are more than 10 px apart. Use **Manual** and type the shifts in.
