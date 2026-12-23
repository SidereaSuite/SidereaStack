# Arcsinh Stretch

**Step:** Stretch

Brightens a linear astro image with the inverse hyperbolic sine. Faint structures are lifted strongly,
bright stars burn out less than with a plain gain, and on color images the stars keep their hue.

## Parameters

| Parameter | Range | Default | Effect |
|-----------|-------|---------|--------|
| Channels | Linked, Separate | Linked | **Linked** uses one **Black point** for all channels. **Separate** gives red, green and blue their own **Black point**; **Stretch** stays shared. Only color images have it; a mono image always uses the linked **Black point**. |
| Black point | `0 … 1` | `0` | Everything at or below this value becomes black. Raise it to darken the sky background. Must be below 1. The histogram shows it as a marker. With **Separate**, each channel has one. |
| Stretch | `1 … 1000` | `100` | How strongly the image is brightened. Higher values lift fainter signal and compress the bright end more. The slider is logarithmic (middle ≈ 32); the number field takes the exact value. |

## The settings

When you click **Arcsinh Stretch** in the tool panel, its settings open below the panel, in the left column. They look and work like those of [Histogram Stretch](./histogram-stretch#the-settings): the **histogram** of your image with a marker line at the **Black point**, the **Channels** choice, the **Black point** and **Stretch** with a slider and a number field each, the **Mask** choice, and **Reset** and **Apply** at the bottom. The image shows a live preview while you move a slider; **Before** and **After** switch between the image as it is and the preview. **Apply** adds the stretch to the history (<kbd>⌘</kbd><kbd>↩</kbd> / <kbd>Ctrl</kbd><kbd>Enter</kbd>) and sets the values back to their defaults, so you can stretch the result again.

### Linked and separate channels

**Channels** is **Linked** by default. Choose **Separate** for a color image to give red, green and blue their own **Black
point**, for example when the three channels start at different levels and the background looks tinted. Only the black
points are separate. **Stretch** stays one value for all channels: the stretch works through the brightness of each pixel
and applies one factor to all three channels, which keeps the ratios between them and so the color of the stars. Separate
stretch values would change those ratios and shift the star colors. A mono image has no separate channels; it ignores **Separate**.

An edit project or history from before this choice existed opens as **Linked** and gives the same pixels.

## How it works

1. The black point is subtracted and the rest is rescaled to 0…1: `x = max(v − black point, 0) / (1 − black point)`.
   With separate channels, each channel subtracts its own black point first, and one scale `1 / (1 − largest black point)`
   serves all three, so the channels keep the ratios of their background-subtracted values.
2. **Mono images** are mapped with the arcsinh curve, which is almost linear near black and
   logarithmic towards white. It maps 0 to 0 and 1 to 1 (β is the Stretch value):

```
y = asinh(β · x) / asinh(β)
```

3. **Color images** are stretched through their brightness `I`, the mean of the three channels. All three
   channels are multiplied by the same factor, so their ratios, and with them the hue, stay intact:

```
k = asinh(β · I) / (asinh(β) · I)
R' = k · R    G' = k · G    B' = k · B
```

   If a channel would end up above 1, all three channels are divided by the largest one instead of being
   clipped separately. Clipping each channel on its own would turn bright stars white-ish and shift
   their color.

The method follows R. Lupton et al., "Preparing Red-Green-Blue Images from CCD Data", PASP 116, 133 (2004),
which builds on R. Lupton, J. E. Gunn and A. S. Szalay, AJ 118, 1406 (1999).

## When to use it

- Use it instead of [Histogram Stretch](./histogram-stretch) when bright stars burn out or lose their color.
- Start with the default Stretch and set the Black point just left of where the histogram starts to rise. Clipping too much
  destroys faint signal for good.
- Stretch in several small steps rather than one large one. Every step is in the history and can be undone.
