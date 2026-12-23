# Histogram Stretch

**Step:** Stretch

Brightens a linear astro image so that faint nebulosity becomes visible, while keeping bright stars from
burning out.

## Parameters

| Parameter | Range | Default | Effect |
|-----------|-------|---------|--------|
| Channels | Linked, Separate | Linked | **Linked** uses one set of values for all channels. **Separate** gives red, green and blue their own **Shadows**, **Midtones** and **Highlights**. Only color images have it; a mono image always uses the linked set. See [Linked and separate channels](#linked-and-separate-channels). |
| Shadows | `0 … 1` | `0` | Everything at or below this value becomes black. Raise it to darken the sky background. |
| Midtones | `0.001 … 0.999` | `0.5` | Bends the curve. Below 0.5 brightens, above 0.5 darkens. Astro images typically need very small values. |
| Highlights | `0 … 1` | `1` | Everything at or above this value becomes white. Must be greater than Shadows. |

## The Stretch window

While Histogram Stretch is open, a floating window called **Stretch** opens beside the image and closes again with the
module. Drag it where you want it and resize it; Siderea Stack remembers its place. If you close it with its close button, it
stays closed until you open the module again (on the Mac, click its tile twice: the first click closes the module, the second opens it with the window). You can also open it from the **Window** menu. On Windows, **Show Stretch Window** in the module's panel brings it back. It hides while Siderea Stack is in the background, so it never stays above other apps, and it closes with the main window. From top to bottom the window shows:

- **Output histogram:** the histogram of the live preview, so you see the result before you apply it. It needs
  **Live Preview** to be on; otherwise it asks you to turn it on. The **Live Preview** switch in the header of the window turns
  it on and off (the same setting as the eye button in the panel): on a slow computer, turn it off and the triangles and the
  curve still follow the mouse, only the image and this histogram wait until you apply.
- **Input histogram:** the histogram of the image you are stretching, with the transfer curve drawn over it (the output
  level for every input level) and a marker line for each parameter. **LOG** / **LIN** switches the y-axis, as in the panel.
- **Triangles** under the histogram, one for **Shadows**, **Midtones** and **Highlights**, with the value axis below them.
- A **channel picker** and the **zoom** controls.
- The **parameters** with the same controls as the panel, plus **Autozero** and the clipping count.
- **Reset** and **Apply** at the bottom. **Apply** adds the stretch to the history and sets the window back to its default values, so you can stretch the result again and again, in small steps. **Reset** sets the values back without applying anything (<kbd>⌘</kbd><kbd>Return</kbd> applies too).

The module's panel on the left has no controls of its own: everything is in this window.

### Triangles

Drag a triangle to move its marker; the image and the parameter field follow at once. **Shadows** and **Highlights** always
keep a small gap, **Midtones** moves between them. Click a triangle to focus it, then use <kbd>←</kbd> and <kbd>→</kbd>
to move it by 0.0005, or <kbd>⇧</kbd> with an arrow key (<kbd>Shift</kbd> on Windows) to move it by 0.01. With VoiceOver every
triangle is an adjustable element: swipe up or down to change its value in steps of 0.005.

### Zoom

Faint signal sits very close to black, so the plots can zoom in:

- Scroll with the wheel to zoom the x-axis around the pointer, from 1:1 up to 128:1. Hold <kbd>⌥</kbd> while you scroll to zoom
  the y-axis, from 1:1 up to 100:1 (taller columns, cut off at the top). Scroll sideways to move a zoomed plot.
- **−** and **+** halve and double the x zoom. The readout shows the current zoom, for example **x 4:1  y 2:1**, and **1:1**
  resets both.
- The input plot, the strip and the value axis zoom together; the output plot has a view of its own (scroll over it to zoom it, it starts at 1:1). Once you zoom in, the input histogram switches to 65 536 levels,
  so you can place a **Shadows** point exactly.

### Linked and separate channels

**Channels** is **Linked** by default: one **Shadows**, **Midtones** and **Highlights** for all channels, so the color balance
stays as it is. Choose **Separate** for a color image, for example to pull three channels that start at different levels
to the same black.

The channel picker of the window reads **RGB/K · R · G · B**. **RGB/K** is **Linked**; **R**, **G** and **B** are **Separate**
and choose which channel you edit. The plots, the curve, the markers, the triangles and the parameters show that channel
only. The first time you switch to **Separate**, all three channels start from the current linked values; the linked values stay
as they are, so you can go back to **RGB/K**. When you switch to **Separate** again later, the values you set per channel are
kept (they are only copied from the linked ones while all three channels are still at their defaults). A mono image has no picker; it ignores **Separate**. In the panel, a
segmented **R · G · B** control sits above the parameters while the channels are separate.

An edit project or history from before this choice existed opens as **Linked** and gives the same pixels.

### Autozero and clipping

Under **Shadows** and **Highlights** the window has an **Autozero** button and a count such as **Clipped 1,204 · 0.03 %**.

- **Autozero** sets **Shadows** to the smallest value of the channel and **Highlights** to the largest, as tight as
  possible without clipping any value (NaN areas of aligned frames are ignored). On **RGB/K** of a color image it switches to
  **Separate** and sets all three channels; on **R**, **G** or **B** only that channel; on a mono image the one set.
- The count says how many values the current **Shadows** (values below it) or **Highlights** (values above it) clip, and
  their share of the channel. It counts on the full image, not on the preview, and updates a moment after you stop
  dragging. On **RGB/K** of a color image it adds up the three channels (**Clipped (R+G+B) …**), while the percentage stays
  relative to one channel, so it can reach 300 %.

**On Windows:** the Stretch window belongs to the main window: it stays in front of it and goes with it when you minimize it, and it has no taskbar button, instead of floating above other apps. Hold <kbd>Alt</kbd> instead of <kbd>⌥</kbd> to zoom in y, and <kbd>Ctrl</kbd><kbd>Enter</kbd> applies.

## Histogram

The panel has its own histogram above the parameters too. It shows one curve per
channel (a single orange curve for mono images, red, green and blue for color images). Vertical lines mark
the parameters: **Shadows** and **Highlights** as solid lines, **Midtones** as a dashed line at the input
level that the curve maps to 50 % brightness. The lines move while you drag the sliders.

Below the curves, **Med** and **MAD** give the median and the median absolute deviation of each channel.
The **LOG** / **LIN** button in the corner switches between a logarithmic and a linear y-axis. It changes the
**Logarithmic scale** setting, see [Settings](../guide/settings#histogram).

## How it works

1. Values are clipped to the range from Shadows to Highlights and rescaled to 0…1. With separate channels, each channel
   uses its own three values.
2. The result is bent with the midtones curve, a rational function also known as Schlick's bias
   function (Graphics Gems IV, 1994). It maps 0 to 0, the midtones value to 0.5, and 1 to 1:

```
f(m, x) = (m − 1) · x / ((2m − 1) · x − m)
```

## Tips

- Stretch in several small steps rather than one large one. Every step is in the history and can be undone.
- Keep Shadows just left of where the histogram starts to rise, or let **Autozero** find the edge and then back off a little.
  Clipping too much destroys faint signal for good; the clipping count shows how much.
- If the three channels start at different levels, so the background looks tinted, use **Separate** and set the same black
  in all three.
