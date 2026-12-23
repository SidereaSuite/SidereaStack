# Recombine Stars

**Step:** Finish

Puts a star image back into the image you work on. It is the second half of the round trip that starts with
[Remove Stars](./remove-stars): that module leaves the starless image in your image and opens the stars as a second image
window. Edit the nebula in one window and the stars in the other, then use Recombine Stars on the starless image to add the
stars again.

## Parameters

| Parameter | Range | Default | Effect |
|-----------|-------|---------|--------|
| Star image | the other open images | none | The image that holds the stars, usually the stars window of Remove Stars (named "&lt;name&gt; – Stars"), edited or not. |
| Blend mode | Screen / Add | Screen | How the stars are laid over the image. See below. |
| Strength | 0…1 | 1 | How much of the effect goes into the result. 1 is the full effect, 0.5 puts half of the stars' light back, 0 changes nothing. |

### Blend modes

With `a` the value of the image and `b` the value of the star image at the same pixel:

- **Screen** (also called *lighten*): `1 − (1 − a)(1 − b)`. The stars lift a dark background fully and a bright one less, and
  for values in 0…1 the result stays in 0…1. Use it on **stretched** images: a star image that was stretched on its own does not burn out
  the nebula behind it.
- **Add**: `a + b`. The light of the stars is added as it is. This is the exact reverse of Remove Stars, whose star image is
  `original − starless`: on the linear pair, starless plus stars gives back the original. Values above 1 are not clipped
  here; only the display and the export clamp them.

With a strength below 1 the result is `a + Strength · (blend − a)`.

## When to use it

1. Run [Remove Stars](./remove-stars). The image you work on is now starless, and the stars window is open next to it.
2. Process each as you like, for example stretch the nebula harder and the stars gently.
3. Select the starless image, open **Recombine Stars**, choose the stars window under **Star image** and press **Apply**.

Like every step it has a history, can be undone, shows before and after, and works through a [mask](../guide/masks). The star
image stays open and unchanged.

- Both images must have **the same size**. Edits that keep the size (stretch, color, saturation, noise reduction) are fine;
  a crop or resize of only one of them is not.
- A **single-channel** star image is applied to all channels of a color image, so a gray star image gives white stars. A
  color star image fits a color image only.
- A pixel without data in the image stays without data. Where the star image has no data, the image keeps its value.
- The result keeps the file information (exposure time, filter and so on) of the image you worked on, not of the star image.

## Errors

- **Choose the open image that holds the stars.** No star image is chosen, or the chosen one has been closed.
- **The star image differs in size.** The two images must have the same width and height; the module does not resize.
- **The star image is a color image, but this image is not.** A color star image cannot go onto a single-channel image.
