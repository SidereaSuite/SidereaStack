# Remove Stars

**Step:** Finish

Separates the stars from the rest of the picture. The image you work on becomes the **starless** image, and the stars open
as a new image window named **"&lt;name&gt; – Stars"**. That way you can process the nebula or galaxy without the stars in the way,
and the stars on their own, for example with a gentler stretch or a smaller size.

The module finds the stars, covers each one with a soft mask and fills the covered places from their surroundings (this is
called *inpainting*). Everything outside the masks stays exactly as it was. The stars window holds what was taken away:
`stars = original − starless`, never below 0, with the same size and file information as the original.

## Parameters

| Parameter | Range | Default | Effect |
|-----------|-------|---------|--------|
| Strength | 0…1 | 1 | How much of each star is removed. 1 removes it completely, 0.5 leaves half of its light, 0 changes nothing (and opens no stars window). |
| Mask growth | 0…20 pixels | 3 | Extra pixels added to the radius of every star's mask. Raise it if a faint ring or halo is left around the removed stars, lower it to protect the surroundings. |
| Include large stars | on / off | off | Also removes bright, **saturated** stars with a large halo, which the star detection skips otherwise. See below. |

## When to use it

Use it on a finished or nearly finished image, at the start of the **Finish** step, or on the stretched image: it works on
linear and on stretched data, mono and color, and pixels without data stay without data.

- After **Apply** the active image is the starless one. The stars window opens next to it; it is a separate image with its
  own history. **Undo** takes the step back in the image you worked on only; the stars window stays as it is, close it
  yourself if you do not want it.
- The stars window of a **linear** image looks dark at first, because most of it is black: stretch it like any other image.
  Adding the stars back later is a separate step.
- With a [mask](../guide/masks) the step only works where the mask lets it, and the stars window holds exactly what the
  step took away. With the mask **All but stars** the stars themselves stay in place; only the faint outer rim of each star,
  which that mask does not reach, is taken away, so the stars window is nearly black (noise level).
- The live preview shows the starless result on a reduced copy of the image. Judge small remnants of stars at 100 % on the
  full-size result.

### Large stars

The star detection looks for round, unsaturated stars. A **bright star with a flat, saturated top and a large halo** is not
among them. Switch on **Include large stars** to find those too: each is covered by a disc that has the area of the
region the star lifts above the sky, plus **Mask growth**. Large stars are the most demanding case: the filled place is
large and smooth, and diffraction spikes, which are thin and reach far, stay partly behind. Use this option only if such
stars disturb the image, and check the result at 100 %.

## Limits

Remove Stars is a classical method without training data. It does well on the many small and medium stars of a sky, and
it is honest about its limits:

- **Bright stars with wide wings or halos** leave a faint ring or a smooth, grainless patch. A bright star's mask grows
  with its brightness, but not endlessly; raise **Mask growth** if a ring remains.
- **Dense star fields** are weaker than methods trained on thousands of images: where stars touch each other the fill has
  little known sky to learn from, so you see smooth patches. The fill never invents structure that was hidden behind a star.
- **Stars at the border of the image**, next to a pixel without data, and stars **too faint** for the detection (about
  4 times the noise) stay in the image. Close pairs are removed together; stars that sit on top of each other can be
  taken for a nebula knot and stay.
- **Nebula knots and filaments** are told from stars by their size and shape (a star is about as wide as the typical star
  of the image). A small, round, bright knot can still be taken for a star; check the result at 100 % and lower **Strength**
  or use a painted mask that protects the object.
- **Diffraction spikes** and **trails** are not stars to the detection and stay.
- A star that is only found in one channel is removed in all channels with the same mask.

## How it works

1. **Find the stars.** The same detection as for the alignment of stacking frames, a little more sensitive (4 times the
   noise above the local background instead of 5) and tolerant of close pairs. A color image is searched in the mean of its
   channels, so all channels share one mask. Then the detections that do not look like stars are dropped: much wider than
   the typical star of the image, or elongated and faint. A bright, elongated group is a pair of stars the detection saw as
   one, and is kept.
2. **Mask.** Every star becomes a disc with the radius `1.5 · FWHM + Mask growth`, feathered with a Gaussian (the mask of
   the Mask choice). A Gaussian star has fallen to about 0.2 % of its peak at 1.5 times its FWHM, but the wings of a bright
   star stay above the noise much farther out. For a bright star (signal-to-noise ratio of 50 or more) the radius therefore
   grows until the median of the pixels in each ring around the star has fallen to a quarter of the sky noise above the sky.
3. **Fill.** Overlapping masks form a group that is filled together. A pixel inside the mask gets the average of the known
   pixels around it, weighted so that unknown pixels do not count: the *normalized convolution* of the data and of a
   certainty (1 where the pixel is known, 0 where the mask or a missing value is), as H. Knutsson and C.-F. Westin describe
   it ("Normalized and differential convolution", CVPR 1993). The smoothing is the one of the starlet transform, the
   "à trous" B3-spline step (J.-L. Starck and F. Murtagh, *Astronomical Image and Data Analysis*, Springer, 2nd ed. 2006),
   applied again and again with the taps twice as far apart each time. Where the neighbourhood is known the finest level
   decides, in the middle of a hole the coarsest does, and the levels in between mix: the same pull-and-push structure as the
   interpolation of scattered data of S. J. Gortler and others ("The Lumigraph", SIGGRAPH 1996), built here from the
   starlet's levels.
4. **Grain.** A smooth fill in a noisy sky shows as a blotch, and the noise of a stack is not white. The fill therefore gets
   back the grain of its surroundings: the difference between a known pixel and its local average is copied to a hole pixel
   a fixed distance away (the same shift for all channels, so the color of the noise is kept). Where no known sky is in reach to copy from, the fill gets noise of the same
   strength as the surrounding noise instead. The result is always the same for the same image (the noise is not random, it
   depends only on the position of the pixel).
5. **Blend.** `result = pixel + Strength · mask · (fill − pixel)`. Where the mask is 0, nothing is computed and the pixel
   stays exactly as it was. The **stars** are `max(original − starless, 0)`.

**Pixels without data** (for example the borders left by stacking) stay without a value in both images and are left out of
the average.

The file information (exposure time, filter and so on) is kept in both images.

## Errors

- **The image is an undebayered mosaic; removing stars would mix its colors.** The pixels of the raw sensor mosaic
  differ in brightness from their neighbours because of the color filter, and the fill would mix these colors. Run
  Debayer first.
