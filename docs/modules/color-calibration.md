# Color Calibration

**Step:** Linear

White balance for the linear image. The module multiplies the red, green and blue channel by one factor each so
that stars come out neutral. In **Automatic** mode, the default, it takes the factors from catalog star colors when the
image is plate-solved and measures them on the stars of your image otherwise; in **Manual** mode you set them yourself. Use it when the image has an overall color cast from the optics, the filter or the
sensor that the sky background alone does not explain.

The module needs a color image. A mono image, or a Bayer mosaic that has not been debayered, is rejected.

## Parameters

| Parameter | Range | Default | Effect |
|-----------|-------|---------|--------|
| Mode | Automatic, Stars, Manual, Catalog | Automatic | **Automatic** works as **Catalog** when the image is plate-solved and at least five of its stars match catalog stars, and as **Stars** otherwise; the history shows which one ran (see [Automatic mode](#automatic-mode)). **Stars** measures the factors on the stars of the image. **Manual** uses the three factors below. **Catalog** takes them from the known colors of catalog stars; it needs a plate-solved image (see [Catalog mode](#catalog-mode)). |
| Camera (Catalog and Automatic) | Generic RGB, One-shot color sensor (nominal) | Generic RGB | The camera response the star colors are predicted for (see [Camera and filter](#camera-and-filter)). Stars and Manual ignore it. |
| Filter (Catalog and Automatic) | None, UV/IR-cut, H-alpha + O III dual-band, H-alpha + O III + S II triple-band (all nominal) | None | The filter in front of the camera that the prediction takes into account. Stars and Manual ignore it. |
| Own curve (Catalog and Automatic) | A CSV file, or none | None | A filter or sensor curve of your own that the prediction multiplies in on top of the camera and filter above (see [Your own curve](#your-own-curve)). Stars and Manual ignore it. |
| Red factor (Manual only) | 0.1…10 | 1 | Multiplier of the red channel. Used only in Manual mode. |
| Green factor (Manual only) | 0.1…10 | 1 | Multiplier of the green channel. Used only in Manual mode. |
| Blue factor (Manual only) | 0.1…10 | 1 | Multiplier of the blue channel. Used only in Manual mode. |

## When to use it

Use it on the linear image, before any stretch. Recommended order:

1. [Gradient Removal](./gradient-removal), if the sky has a gradient.
2. [Background Neutralization](./background-neutralization).
3. **Color Calibration.**
4. Background Neutralization once more, if the calibration tinted the sky.

The factors multiply the whole channel, the sky included. A sky that was neutral before can pick up a slight tint
from the new factors, so neutralizing the background again afterwards puts it right. Neutralizing first matters
as well: the star measurement subtracts the sky around each star, so it works either way, but the result is
easier to judge on a neutral background.

Stars mode needs at least five usable stars. Stars that are clipped (a pixel at or above 0.95 in any channel),
too close to the border or to pixels without data are left out. If the module reports too few stars, make sure
the image has not been stretched and has unsaturated stars, or use Manual mode.

## How it works

In **Stars** mode:

1. **Find the stars.** The module detects the stars on the mean of the three channels, as [Star
   Reduction](./star-reduction) does.
2. **Measure each star in each channel.** This is aperture photometry: the sum of all pixels within a circle of
   twice the star's FWHM around the star, minus the median of a ring just outside the circle, once for every
   pixel in the circle. The ring measures the local sky separately for each channel, so a tinted sky does not
   disturb the star color.
3. **Leave out unusable stars.** Stars with a pixel at or above 0.95 in any channel are clipped, and their
   color is wrong. A star can clip in one channel only (typically red or blue in a strong cast), so this is
   checked per channel, not on the mean. Stars with no positive flux in some channel are left out too.
4. **Combine.** For every star the module forms the ratios red ÷ green and blue ÷ green. The **median** of each
   ratio over all stars is the color of the average star; the median is not moved by a few unusually red or
   blue stars or by one badly measured star.
5. **Factors.** The factors are

   ```
   red   = 1 / median(red ÷ green)
   green = 1
   blue  = 1 / median(blue ÷ green)
   ```

   Green stays unchanged and the other two channels are brought to its level, so the average star ends up
   neutral. The overall brightness follows the factors; the module does not renormalize it.

In **Manual** mode the three factors you set are used as they are. With all three at 1 nothing changes.

Every pixel is then multiplied by the factor of its channel. Pixels without a value stay without a value. The
file information (exposure time, filter and so on) is kept.

The idea is that the light of many stars of all spectral types adds up to a spectrum without a dominant color, so
the average star is a "white reference" — the same reasoning as white balance on a gray card in photography. It
works best on star fields with many stars; a field with few stars or a large, strongly colored nebula can bias it.
Aperture photometry with a background ring is the standard method in astronomical image analysis (S. B. Howell,
*Handbook of CCD Astronomy*, 2nd edition, Cambridge University Press, 2006, chapter on photometry). A calibration against the known star
colors of a catalog is the [Catalog mode](#catalog-mode); it needs a plate solution.

## Automatic mode

**Automatic** picks the better method for each image by itself. If the image has a plate solution and at least five of its stars
match catalog stars with a known color, it gives exactly the result of **Catalog**; otherwise (no plate solution, no catalog colors
installed, too few matches) it gives exactly the result of **Stars**. The step in the history shows which one ran, for example
**Automatic → Catalog, 42 stars** or **Automatic → Stars (no plate solution)**; hover over the step to read all of it.

Only Automatic falls back. If you choose **Catalog** yourself, it still stops with a message instead of measuring on the stars.
Steps saved with an explicit mode (older edit projects use **Stars**) keep that mode.

## Catalog mode

Instead of assuming that the average star is white, the module looks up what color each star in your image really has,
and brings the image to those colors. The colors come with the app, nothing is downloaded. The image needs a plate
solution, because the module has to know which catalog star is where: a stack whose reference frame you solved in the
[Analyze step](/guide/analyze#what-is-in-the-image) has one, and so does a FITS or XISF file with
[world coordinates](/guide/file-formats#world-coordinates-wcs) in its header. If the image has none, choosing Catalog stops with a
message that says so; it never falls back to Stars mode on its own.

How it works:

1. **Catalog.** The colors are those of the [Tycho-2](https://cdsarc.cds.unistra.fr/viz-bin/cat/I/259) stars down to
   about magnitude 11: for every star the difference of its blue and visual magnitude (BT − VT). A published relation
   (Casagrande et al. 2010, A&A 512, A54) turns that color into a temperature; stars whose color lies outside the range
   of the relation (BT − VT from 0.19 to 1.49, about 7600 K to 4300 K) are not used.
2. **Match.** The module finds and measures the stars of your image as Stars mode does, and matches them to catalog stars
   within 2 pixels. A measured star with two catalog stars that close is left out, because its color belongs to neither.
3. **Predict.** From the temperature of each catalog star and the sensor and filter curves the module predicts the
   red/green and blue/green ratios the star should have.
4. **Combine.** The per-star corrections are combined by their median after clipping outliers (3 sigma), and green
   stays at 1 as in Stars mode. At least five matched stars are needed.

What to expect: this is a simpler method than a calibration against measured stellar spectra. It is a good alternative when the
field has few stars of all types or a big colored nebula that misleads Stars mode, but it is less exact than a method that
uses spectra for every star. The temperature comes from two measured magnitudes with an error of about a tenth of a
magnitude for the faint stars, and the module takes the median over many stars; it assumes solar metallicity and does not
remove the reddening by dust, so in a field behind strong dust all stars look a little cooler than they are. Without curves
of your own camera the module uses nominal bands, not manufacturer data, so the result is only as good as the camera
resembles them. If a **Catalog** run finds fewer than five matches or no catalog star in the field, it says so and changes nothing.

## Camera and filter

The Catalog mode (and Automatic, when it uses the catalog) predicts what color each star has in *your* camera, so it needs to know
how the camera and the filter in front of it see light. **Camera** and **Filter** choose that; both start on **Generic RGB** and
**None**, which is what the module used before, so existing steps give the same result.

- **Generic RGB** is three smooth bands (red around 600 nm, green around 540 nm, blue around 460 nm) without any infrared.
- **One-shot color sensor, nominal** is a color sensor with the usual dye bands and a silicon-like sensitivity that reaches into
  the near infrared. Use it together with the **UV/IR-cut** filter, as with a real camera that has no cut filter built in.
- The filters are the **UV/IR-cut** (400 to 700 nm) and two narrow-band filters with 3 nm wide passbands at H-alpha (656.3 nm),
  O III (500.7 nm) and S II (672.4 nm). Narrow passbands are integrated over their real width, so they work wherever they lie.

**All bundled curves are nominal:** they are constructed shapes, labelled as such in the list, not measured curves of any
camera or filter. They contain no manufacturer data. The result with them is only as good as your camera and filter resemble
them; a narrow-band filter in particular depends on exactly where its passbands sit. If you have the real curve of your filter or
your sensor, import it as described in [Your own curve](#your-own-curve).

### Your own curve

**Own curve** takes the transmission of a filter or the quantum efficiency of a sensor from a file of your own, for example the
curve a manufacturer publishes. It counts as one more filter in the light path: the prediction multiplies it into the camera and
filter you chose, so it works together with them. Leave **Camera** on **Generic RGB** or pick a bundled camera, and let **Own curve** add
the part that is yours.

Click **Import Curve…** and choose a `.csv` or `.txt` file. The file has two columns, the wavelength in nm and the value:

```
wavelength_nm,transmission
400,0.02
500.7,0.91
656.3,0.88
700,0.03
```

- Separate the two numbers with a comma or a semicolon. Use a decimal point, not a decimal comma. Spaces around the numbers are fine.
- One header line before the first number is fine, as are empty lines and lines that start with `#`.
- The wavelengths must increase from line to line, the values must not be negative, and the file needs at least two lines of numbers.
  The curve runs in straight lines between your points.
- **Outside the wavelengths in the file the curve counts as zero**, so it blocks all light there. Make sure the file covers the
  whole range your camera sees, or at least the range your filter lets through; a curve that is only measured over 400 to 700 nm
  acts like a filter that cuts everything else.
- Only the shape counts, not the scale: values from 0 to 1 and from 0 to 100 give the same result.

The module shows the file name below the label. **Remove Curve** takes it out again. The curve is stored with the step, so
the history, the undo and an edit project keep it and the file is not needed afterwards. A file that is not a curve is refused with a
message that names the line. If the curve and the camera have no wavelength in common, the module stops with the message *The filter does not
let light through anywhere the camera sees any*.

## Errors

- **Color calibration needs a color image.** The image has one channel. If it is a mosaic from a one-shot-color
  camera, run [Debayer](./debayer) first.
- **The filter does not let light through anywhere the camera sees any.** The chosen filter and camera have no wavelength in common. Choose another filter or camera.
- **Only N usable stars found, at least 5 are needed.** Stars mode did not find enough unsaturated stars. Use
  Manual mode, or calibrate an image with more stars.
