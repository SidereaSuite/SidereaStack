# Deconvolution

**Step:** Linear

Gives the stars and fine structure back some of the sharpness that the atmosphere, the optics and the tracking took away.
Every star in your image is a small blur: a point of light spread over several pixels. Deconvolution measures that
blur on the stars of your own image and then undoes it, so stars become tighter and detail in galaxies and nebulae gets
crisper. You do not have to know the blur: one click on **Apply** is enough. The module is classical mathematics,
no artificial intelligence, and it works on the **linear** image, before the stretch.

## Parameters

| Parameter | Range | Default | Effect |
|-----------|-------|---------|--------|
| Strength | 0…1 | 0.5 | How far the image is restored. It sets the number of iterations (up to 30 at 1), a fraction blends the last step in. 0 leaves the image exactly as it is. |
| Noise damping | 0…1 | 0.5 | How strongly the module holds back where it would only amplify noise. 0 is the plain method, which makes the sky grainier with every iteration; 1 sharpens only where the image clearly differs from its blur. |
| Star protection | 0…1 | 0.85 | How much of the correction is withheld around very bright and saturated stars, where sharpening would draw dark rings. 0 sharpens them too, 1 leaves them untouched. |
| Manual PSF | On, Off | Off | Off: the blur is measured on the stars, including how much it is stretched and in which direction. On: you set it with **FWHM**, **Ellipticity** and **Angle in degrees**. |
| FWHM (Manual PSF only) | 1…20 pixels | 3 | Width of the blur as the full width at half maximum of a star, in pixels (the mean of its long and short axis). Used only when **Manual PSF** is on. The slider is logarithmic. |
| Ellipticity (Manual PSF only) | 1…2 | 1 | How much longer the blur is along its long axis than across it. 1 is round. Used only when **Manual PSF** is on. |
| Angle in degrees (Manual PSF only) | 0…180 | 0 | Direction of the long axis, measured from the horizontal axis clockwise on screen. Used only when **Manual PSF** is on and **Ellipticity** is above 1. |
| Effect | Brightness, RGB | Brightness | **Brightness** restores the luminance of a color image and keeps its color. **RGB** restores every channel for itself. A mono image is the same either way. |

Below the parameters sits the step's **Mask**. To sharpen only the stars choose **Stars**, to sharpen everything but the
stars choose **All but stars**; the mask works like on every other module.

## When to use it

Use it on the **linear** image, right after [Color Calibration](./color-calibration) and before the stretch. On a
stretched image the stars are no longer a faithful picture of the blur, and the module would sharpen the wrong
brightness curve. If the open image already looks stretched (its sky is bright), a note below the parameters says so.

- Start with the defaults and look at the preview at 100 %. Raise **Strength** while the stars get tighter and the sky
  stays smooth; stop when small dark rings or a grainy sky appear.
- If the sky gets grainy, raise **Noise damping**. If you want it crisper, lower it. Run [Noise Reduction](./noise-reduction)
  afterwards if you want a smoother background.
- If dark rings appear around the brightest stars, raise **Star protection**.
- If the module says it cannot measure the blur (too few usable stars), turn on **Manual PSF** and set **FWHM** to the
  width of a typical star. The star measurements in [Analyze](/guide/analyze) show it for your frames.
- If your stars are trailed (a tracking error or a tilted sensor stretches them all the same way), the module measures that
  and restores with a blur of the same shape, so the stars come out round instead of staying stretched. With **Manual PSF**
  you set the stretch yourself with **Ellipticity** and **Angle in degrees**.
- One blur for the whole image is assumed. Stars in the corners that are visibly worse than in the middle
  (coma, tilt) are sharpened a bit too little or too much there.

**The live preview** is calculated at full resolution on the part of the image that is visible, not on a reduced copy:
the blur is measured in pixels, so a reduced copy would show something else than **Apply**. The processed part is
drawn over the same part of the image; the rest of the image stays as it is until you apply. Pan or zoom and the
preview follows. Zoomed far out, only the middle of the view is calculated. The blur itself is always measured on all
stars of the image. The before/after divider is not shown for this module; switch **Live Preview** off to see the
image as it is.

## How it works

1. **Measure the blur.** The module finds the stars and keeps those that say something about the blur: bright enough
   (a faint star is mostly noise), not saturated, not touching the border, isolated (no neighbor within four star
   widths) and typical in shape. The widths and elongations of these stars are combined with a median after sigma clipping, so a few
   out-of-focus or merged stars do not matter, and the directions of their long axes are averaged as axes (an axis at 1° and one at
   179° point almost the same way). The blur is taken as a Gaussian of that width, stretched and turned like the stars,
   the same for the whole image. If the stars are round to within 5 %, the blur is a round Gaussian.
2. **Restore.** The module runs the Richardson-Lucy iteration (Richardson 1972, Lucy 1974). It looks for the image that,
   blurred with the measured blur, gives the one you have. In every step the current estimate is blurred, compared
   with your image, and corrected by the ratio of the two; the total light stays the same and no value turns negative.
3. **Damp the noise.** The plain method fits the noise too. Following Lucy (1994) and White (1994) the correction is
   weakened where the image agrees with the estimate within the noise: with *Δ* the difference and *σ* the noise
   level of the image (measured on the image itself), the correction is multiplied by *Δ² / (Δ² + (T·σ)²)*, with
   *T = 3 · Noise damping*. Large differences pass, differences of the size of the noise are held back.
4. **Protect bright stars.** Bright and saturated stars have no Gaussian profile, and their sharpening rings. Around them
   (the star mask, grown by two star widths) the correction is multiplied by *1 − Star protection · mask*.

A color image is restored on its luminance (Rec. 709) and every channel is scaled by the same factor, so the color
ratios stay; in the dark, where a ratio means nothing, the same difference is added to every channel.

Pixels without data (for example the borders left by stacking) stay without data. The result is not clamped: values may
fall below 0 or rise above 1 until display and export cut them off. The file information (exposure time, filter and so
on) is kept.

## Errors

- **No usable star found, at least 5 are needed to measure the blur.** (or **Only N usable stars found …**) The stretch
  has already been applied, the stars are saturated, or there are very few. Turn on **Manual PSF**.
- **The stars are already as sharp as the pixels allow.** The stars are narrower than 1.5 pixels; sampling, not blur,
  decides their width, and there is nothing to undo. Turn on **Manual PSF** to restore anyway.
- **The image is an undebayered mosaic.** Run [Debayer](./debayer) first.
