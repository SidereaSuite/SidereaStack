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

## The settings

When you click **Histogram Stretch** in the tool panel, its settings open below the panel, in the left column. From top to bottom they show:

- the **histogram** of the image you are stretching, one curve per channel (a single curve for a mono image, red, green and blue for a color image), with a marker line for each parameter: **Shadows** and **Highlights** as solid lines, **Midtones** as a dashed line. The lines move while you drag the sliders. The y-axis is logarithmic by default, see [Settings](../guide/settings#histogram);
- the **Channels** choice and the three parameters, each with a slider and a number field;
- the **Mask** choice (see [Masks](../guide/masks));
- **Reset** and **Apply** at the bottom. **Apply** adds the stretch to the history (<kbd>⌘</kbd><kbd>↩</kbd> / <kbd>Ctrl</kbd><kbd>Enter</kbd> applies too) and **Reset** sets the values back without applying anything. **Apply** also sets the values back to their defaults, so you can stretch the result again and again, in small steps.

While you move a slider, the image shows the result as a live preview; **Before** and **After** in the header of the settings switch between the image as it is and the preview. The info button opens this page.

### Linked and separate channels

**Channels** is **Linked** by default: one **Shadows**, **Midtones** and **Highlights** for all channels, so the color balance
stays as it is. Choose **Separate** for a color image, for example to pull three channels that start at different levels
to the same black. Red, green and blue then each get their own **Shadows**, **Midtones** and **Highlights**; the marker lines in the histogram have the color of their channel. A mono image has no separate channels; it ignores **Separate**.

An edit project or history from before this choice existed opens as **Linked** and gives the same pixels.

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
- Keep Shadows just left of where the histogram starts to rise. Clipping too much destroys faint signal for good.
- If the three channels start at different levels, so the background looks tinted, use **Separate** and set the same black
  in all three.
