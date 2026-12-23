# Modules

A module is one processing function. Every module takes the current image, applies its parameters and
returns a new image that becomes the next step in the history.

| Step | Module | What it does |
|------|--------|--------------|
| Linear | [Debayer](./debayer) | Turns the raw mosaic of a one-shot-color camera into a color image. |
| Linear | [Crop](./crop) | Cuts margins off the image or removes borders without data. |
| Linear | [Rotate and Flip](./rotate) | Turns the image by 90° or 180° or mirrors it, without losing quality. |
| Linear | [Bin and Scale](./resample) | Shrinks the image by averaging pixel blocks or scales it by a factor. |
| Linear | [Channel Shift](./channel-shift) | Lines up the red, green and blue channels to remove color fringes at stars. |
| Linear | [Gradient Removal](./gradient-removal) | Removes a smooth background gradient such as light pollution or vignetting. |
| Linear | [Background Neutralization](./background-neutralization) | Turns a tinted sky background neutral gray by equalizing the background level of the color channels. |
| Linear | [Color Calibration](./color-calibration) | White balance on stars: scales the color channels so that the average star becomes neutral. |
| Linear | [Deconvolution](./deconvolution) | Restores the sharpness the atmosphere and optics took from the stars, with a blur measured on your own image. |
| Stretch | [Histogram Stretch](./histogram-stretch) | Brightens the faint parts of a linear image. |
| Stretch | [Arcsinh Stretch](./arcsinh-stretch) | Brightens faint parts while keeping star colors. |
| Stretch | [Curves](./curves) | A free-form tone curve that starts as a gentle S-curve and adds contrast to the object without sinking the sky. |
| Stretch | [Invert](./invert) | Turns light into dark and dark into light. |
| Finish | [Luminance Combine](./luminance-combine) | Merges two open images of the same size: the brightness of one with the color of the other, or a plain blend. |
| Finish | [Saturation](./saturation) | Makes the colors stronger or weaker while keeping the brightness, optionally sparing the dark background. |
| Finish | [Green Removal](./green-removal) | Removes a green cast by limiting green to a neutral reference built from red and blue. |
| Finish | [Noise Reduction](./noise-reduction) | Smooths away noise while keeping stars and edges sharp. |
| Finish | [Unsharp Mask](./unsharp-mask) | Sharpens fine detail by adding back the difference to a blurred copy. |
| Finish | [Star Reduction](./star-reduction) | Makes stars smaller by shrinking them inside a soft star mask. |
| Finish | [Remove Stars](./remove-stars) | Separates the stars from the rest: the image becomes starless, the stars open as a second image. |
| Finish | [Recombine Stars](./star-recombine) | Puts the stars back into the starless image, after both were edited. |
