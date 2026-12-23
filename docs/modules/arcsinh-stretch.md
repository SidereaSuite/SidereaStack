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

## The Stretch window

While Arcsinh Stretch is open, a floating window called **Stretch** opens beside the image and closes again with the module.
If you close it with its close button, it stays closed until you open the module again (on the Mac, click its tile twice: the first click closes the module, the second opens it with the window) or choose it in the **Window** menu. On Windows, **Show Stretch Window** in the module's panel brings it back. It is the same window as for
[Histogram Stretch](./histogram-stretch#the-stretch-window); see there for the details of the histograms, the triangles and
the zoom. For Arcsinh Stretch it shows:

- the **output histogram** of the live preview (it needs **Live Preview** to be on) and the **input histogram** with the
  arcsinh curve drawn over it and a marker line at the **Black point**;
- one **triangle** for the **Black point**. Drag it, or focus it and press <kbd>←</kbd> / <kbd>→</kbd> (0.0005) or
  <kbd>⇧</kbd> with an arrow key (<kbd>Shift</kbd> on Windows, 0.01); with VoiceOver it is an adjustable element (steps of 0.005);
- the **zoom** controls: scroll to zoom the x-axis from 1:1 to 128:1, <kbd>⌥</kbd> and scroll to zoom the y-axis up to
  100:1, **1:1** to reset. Zoomed in, the input histogram has 65 536 levels, so you can place the **Black point** exactly;
- the **Black point** row with **Autozero** and the clipping count;
- **Reset** and **Apply**: **Apply** adds the stretch to the history and sets the window back to its default values, so you can stretch the result again. The module's panel has no controls of its own.

**Autozero** sets the **Black point** to the smallest value of the channel, as tight as possible without clipping anything.
**Clipped n · p %** counts the values below the **Black point** on the full image and their share of the channel.

### Linked and separate channels

**Channels** is **Linked** by default. Choose **Separate** for a color image to give red, green and blue their own **Black
point**, for example when the three channels start at different levels and the background looks tinted. Only the black
points are separate. **Stretch** stays one value for all channels: the stretch works through the brightness of each pixel
and applies one factor to all three channels, which keeps the ratios between them and so the color of the stars. Separate
stretch values would change those ratios and shift the star colors.

The channel picker reads **RGB/K · R · G · B**: **RGB/K** is **Linked**, **R**, **G** and **B** are **Separate** and choose the
channel whose **Black point** you edit. The first time you switch to **Separate**, all three channels start from the linked **Black
point**; the linked value stays, so you can go back to **RGB/K**. Switching to **Separate** again keeps the black points
you set per channel. The input histogram and the curve show that channel; the
curve of **RGB/K** is the one of the brightness. A mono image has no picker. On **RGB/K** of a color image, **Autozero**
switches to **Separate** and sets all three black points; the clipping count adds up the three channels
(**Clipped (R+G+B) …**) with the percentage relative to one channel, so it can reach 300 %.

An edit project or history from before this choice existed opens as **Linked** and gives the same pixels.

**On Windows:** the Stretch window belongs to the main window: it stays in front of it and goes with it when you minimize it, and it has no taskbar button, instead of floating above other apps. Hold <kbd>Alt</kbd> instead of <kbd>⌥</kbd> to zoom in y, and <kbd>Ctrl</kbd><kbd>Enter</kbd> applies.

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
- Start with the default Stretch and set the Black point just left of where the histogram starts to rise, or let
  **Autozero** find the edge. Clipping too much destroys faint signal for good; the clipping count shows how much.
- Stretch in several small steps rather than one large one. Every step is in the history and can be undone.
