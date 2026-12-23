# Curves

**Step:** Stretch

A free-form tone curve for the contrast of the image. It starts as a gentle S-curve: the shadows get a little
darker, the highlights a little brighter, and one point in between, the **pivot**, stays where it is. That lifts the
contrast of the object without letting the sky sink. Use it after the image has been stretched.

## Parameters

| Parameter | Choices | Default | Effect |
|-----------|---------|---------|--------|
| Effect | Brightness, RGB, Single channels | Brightness | What the curve acts on. **Brightness** bends the brightness of every pixel and keeps its color. **RGB** applies one curve to red, green and blue alike. **Single channels** gives red, green and blue a curve each. A mono image has only one curve, so the choice has no effect. |
| Curve | the curve editor | gentle S-curve | The tone curve, shaped in the curve editor below. |

A curve has 2 to 16 points, each with an input and an output between 0 and 1. The inputs rise from point to point.
The first and last point start at 0 and 1 and can be moved: moving them sets a black point and a white point.

## The Curves window

While Curves is open, a floating window called **Curves** opens beside the image and closes again with the module. It holds the
**Effect** choice, the curve editor and a **Live Preview** switch; the module's panel on the left has no controls of its own (on the Mac the **Mask** choice and the help button are in the window; on Windows the **Mask** choice stays in the panel). If you
close the window with its close button, it stays closed until you open the module again (on the Mac, click its tile twice: the first click closes the module, the second opens it with the window). On Windows, **Show Curves Window** in the module's panel brings it back. **Apply** adds the curve to the history and sets the window back to the gentle S-curve, so you can shape the result again;
**Reset** sets it back without applying anything (<kbd>⌘</kbd><kbd>Return</kbd> applies too).

**On Windows:** like the Stretch window, the Curves window belongs to the main window: it stays in front of it and goes with it when you minimize it, and it has no taskbar button. <kbd>Ctrl</kbd><kbd>Enter</kbd> applies. **Window → Curves** opens it by hand.

## The curve editor

The plot is square: the input (the value in the image) runs along the bottom, the output (the value after the module) up the side.
The dashed diagonal is the reference for "no change", and the histogram of the image lies behind the curve, so you see where the
data is. With **Single channels** a choice above the plot picks red, green or blue, and each curve has the color of its channel.

![The curve editor of the Curves module: the curve with its points, the pivot as a dashed vertical line, the Input and Output fields and the buttons Light, Medium, Strong, Find Pivot and Reset Curve](/images/curves-editor.png)

- **Add a point:** click on the curve. Up to 16 points fit.
- **Move a point:** drag it. A point cannot be dragged past its neighbour, so the curve never turns back on itself.
- **Delete a point:** double-click it, or select it with <kbd>Tab</kbd> and press <kbd>⌫</kbd>. Two points always stay.
- **Black point and white point:** drag the first or the last point to the right or left. Everything beyond it is set to its output.
- **Keyboard:** <kbd>Tab</kbd> moves from point to point, the arrow keys move the point by 1 %, with <kbd>⌥</kbd> by 0.1 %.
  VoiceOver reads each point as "Point 2 of 5, input 34 %, output 41 %".
- **Input** and **Output** show the numbers of the selected point; type a value to place it exactly.
- The **pivot** is marked by a dashed vertical line and a ring on the curve. **Find Pivot** measures it again on the image and
  rebuilds the curve as a light S-curve around it.
- **Light**, **Medium** and **Strong** replace the curve with an S-curve of that strength around the pivot. **Reset Curve** sets the
  edited curve back to the straight line.
- **Pipette:** click a pixel in the image (without dragging) and its value shows on the plot as a thin vertical line, with a dot on the
  curve for the output that value gets: the brightness for the master curve, the channel's value with single channels. Click with
  <kbd>⌥</kbd> held and the editor adds a point at that value. The line of the **pixel crosshair** (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>P</kbd>) works the same way
  when you have not clicked a pixel.

The preview follows while you drag, like the sliders of other modules.

## How it works

Between two points the curve is a smooth cubic that is chosen so that it never goes above or below the values of
those two points (monotone piecewise cubic interpolation, see Sources). So the curve adds no reversal of brightness
and no value outside 0…1, however close two points are.

**Brightness** works on the luminance of a pixel

```
L = 0.2126 R + 0.7152 G + 0.0722 B
```

The curve gives the new brightness *f*(*L*), and the three channels are multiplied by the same factor
*f*(*L*) / *L*. The ratios between the channels, and with them the color, stay. A pixel that is almost black has no
color to keep and becomes the gray *f*(*L*) instead.

The **pivot** is the input level the S-curve turns around. It belongs just above the background of the image: the
automatic pivot is the median of the brightness plus three times the robust spread (1.4826 × MAD), the same
measure as in the background modules. The presets keep the pivot and change only the strength.

Input values below 0 or above 1 are treated as 0 or 1. A pixel with no value stays without a value. A straight line
from (0, 0) to (1, 1) leaves the image exactly as it was. Like every module, the step can be limited with the mask.

## Sources

- F. N. Fritsch, R. E. Carlson, "Monotone Piecewise Cubic Interpolation", *SIAM Journal on Numerical Analysis* 17 (2),
  238–246, 1980.
- ITU-R Recommendation BT.709 (the luminance weights).
