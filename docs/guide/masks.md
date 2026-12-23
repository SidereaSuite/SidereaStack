# Masks

A **mask** limits a step to part of the image. With the mask **Stars** a step changes only the stars; with **All but stars**
it changes everything except the stars; with **Painted** only what you painted by hand. Typical uses: boost the saturation of the
nebula without turning the stars into colored dots, sharpen the stars without lifting the noise of the sky, or sharpen only the
nebula by painting over it.

## Using a mask

Open a module in the Linear, Stretch or Finish step. In the inspector, below its parameters, is the choice **Mask**:

| Mask | What the step changes |
|------|-----------------------|
| **None** | The whole image. This is the default. |
| **Stars** | Only the stars. |
| **All but stars** | Everything except the stars. |
| **Painted** | Only where you painted the mask by hand, see [Painted mask](#painted-mask). |
| **Painted inverted** | Everything except what you painted. |

With **Stars** or **All but stars** two sliders appear:

| Setting | Range | Default | Effect |
|---------|-------|---------|--------|
| **Mask growth (pixels)** | 0…20 pixels | 2 | Extra pixels around every star. Raise it if halos or the faint rim of the stars are left out of the mask. |
| **Softness** | 0…1 | 0.5 | How softly the edge of the mask fades. 0 is a hard edge, 1 a wide, gentle transition. |

The live preview and the before and after view show the masked result. **Apply** adds the step with its mask to the
history; **Undo** and **Redo** treat it like any other step. **Reset** switches the mask off again. To check what a painted mask hits before you apply, see [Showing the mask](#showing-the-mask).

The mask belongs to the step: another module starts without a mask, and a step you applied keeps the mask it was applied
with. A saved edit project stores the mask with the step and restores it when you open the project.

## Painted mask

With **Painted** or **Painted inverted** you draw the mask yourself on the image, for example over the nebula to sharpen only that.
Below the choice, switch **Paint on Image** on (or **View → Paint Mask**, <kbd>⌥</kbd><kbd>⌘</kbd><kbd>B</kbd> / <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>B</kbd>). While it is on, the
left mouse button paints on the image instead of panning it, and the mask is shown as the red tint of [Show Mask](#showing-the-mask): the step works
where you have painted (no tint) and leaves the tinted parts alone. With **Painted inverted** it is the other way round.

| Tool | What it does |
|------|--------------|
| **Brush** | Paints the mask towards 1. |
| **Eraser** | Lowers the mask towards 0. <kbd>⌥</kbd><kbd>⌘</kbd><kbd>E</kbd> / <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>E</kbd> (**View → Eraser**, while painting) switches between brush and eraser. |

| Setting | Range | Default | Effect |
|---------|-------|---------|--------|
| **Size (pixels)** | 1…1000 pixels | 80 | The diameter of the brush in pixels of the image. A circle of that size follows the pointer, at every zoom. |
| **Hardness** | 0…1 | 0.5 | How hard the edge of the brush is. 1 is a hard edge, 0 fades from the centre to the rim. |
| **Opacity** | 0.01…1 | 1 | How far one stroke takes a pixel towards painted (or erased). 0.3 gets a pixel 30 % of the way, however often the brush passes over it in the same stroke; start a new stroke to build it up. |

**Clear Mask** removes all paint, **Fill Mask** paints the whole image, which is useful with **Eraser** to cut parts out of it.

**Zooming and panning** stay possible while you paint: scroll, pinch or use <kbd>⌘</kbd><kbd>+</kbd> / <kbd>Ctrl</kbd><kbd>+</kbd> and <kbd>⌘</kbd><kbd>−</kbd> / <kbd>Ctrl</kbd><kbd>−</kbd> as
usual, and hold <kbd>Space</kbd> while you drag (or drag with the right mouse button) to pan the image. The live preview shows the step through the mask after every stroke.

### Undo while painting

A stroke, **Clear Mask** and **Fill Mask** are each one undo step of the mask, separate from the steps in the history of the image. **Undo stroke** and **Redo stroke**, under the brush settings, take them back and repeat them; their tooltip names the edit. **Undo** and **Redo** in the Edit menu and the history strip keep acting on the steps of the image. Siderea Stack keeps up to
512 MB of changes for this and forgets the oldest first.

### The mask belongs to the image

The painted mask is part of the image, not of one step: you can leave a module, open another one and choose **Painted** there, and the
same mask is used. A step you applied keeps the mask as it was when you applied it, so painting on afterwards does not change it, and
a saved edit project repeats it exactly.

- **Saved with the image.** A saved [edit project](/guide/window) holds the mask as a file of its own, `masks/mask-1.sdmask` and so on
  inside the project package, next to `project.json`, which names it. It is stored with 256 levels, plenty for a mask drawn by hand.
  Closing an image with a painted mask asks about unsaved changes like for any other edit.
- **Geometry steps carry it along.** [Crop](/modules/crop), [Rotate and Flip](/modules/rotate) and [Bin and Scale](/modules/resample)
  cut, turn or scale the mask with the image, so it keeps covering the same part of the picture (the automatic crop cuts it by the same
  rectangle). The undo of strokes ends there, because the mask changed size. **Undo** of such a step brings the mask back as it was before
  that step (no mask if there was none); strokes painted after the step are gone with it. After you reopen a saved edit project,
  Siderea Stack no longer knows how the mask looked before a crop, rotate or scale step, so **Undo** of that step removes the painted mask:
  paint it again.
- **A mask of another size** than the image (an old project, a step that changes the size) is scaled to the image when a step uses it:
  averaged when shrinking, interpolated when enlarging. It never stops a step.

## Showing the mask

For a painted mask, the switch **Show Mask** under the choice (or **View → Show Mask**, <kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd> / <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>K</kbd>) lays a
red tint over the image on the parts the mask **protects**: the parts the step leaves as they are. Where the mask is 1 the step works in
full and the image shows untouched; where it is 0 the pixel stays as it was and carries the full tint; the soft edge of the mask appears as
a gradation in between. With **Painted** the unpainted part is tinted, with **Painted inverted** the painted part. The
image stays visible beneath the tint. The switch is on by default, and the tint appears as soon as there is something painted.

The tint follows every stroke. It goes away when you switch it off, choose a mask that is not painted, press **Reset**, or open another module. It is only a display aid: it changes neither the result nor an export, and the
history does not record it. The star masks have no tint: the live preview shows what they change.

## Which modules take a mask

Every module in the Linear, Stretch and Finish steps does, except the ones that change the size of the image or its
channels: [Crop](/modules/crop), [Rotate and Flip](/modules/rotate), [Bin and Scale](/modules/resample) and
[Debayer](/modules/debayer) have no **Mask** choice.

[Star Reduction](/modules/star-reduction) has a star mask of its own, built in. Its **Mask growth** works on the stars it
shrinks; you do not need to add a mask for it.

## How it works

Siderea Stack finds the stars in the image **as it is before the step** and covers each one with a disc, as wide as the star
plus **Mask growth**. The edge of the discs is feathered by **Softness**; the result is the mask, a value between 0 and 1 for
every pixel: 1 on a star, 0 away from it, a ramp in between. **All but stars** is 1 minus that.

The step then runs as usual, and the result is mixed into the original by the mask:

```
result = original + mask × (processed − original)
```

Where the mask is 0, the pixel stays exactly as it was; where it is 1, you get the step's result in full. Pixels without
data stay without data.

## Tips

- Only stars that Siderea Stack finds are in the mask. **Saturated stars** with a flat top, stars **merged** with a neighbour and
  stars at the **border** of the image are not found, so a step through **Stars** leaves them as they are and a step
  through **All but stars** treats them like background.
- In the linear data the stars are small; a larger **Mask growth** helps there. On the stretched image the default is
  usually right.
- A **Softness** of 0 can show a thin edge around the stars. If you see one, raise it a little.
