import { describe, expect, it } from "vitest";
import {
  autozero, channelParameterId, clipLevels, copyingLinkedToChannels, handles, markerLevels, MARKER_GAP, movingMarker, selecting, synced,
  isStretchModule, visibleParameters, STRETCH_CHANNELS, type ChannelExtremes, type StretchChannel,
} from "./stretchControls";
import { defaultValues, type ParameterDescriptor, type ParameterValues } from "./parameters";

// Port of `StretchControlsTests` (SidereaCoreTests): the rules of the Stretch panel on descriptors shaped like the two stretch modules.

const separateCondition = { parameterId: "channels", optionId: "separate" };
const channelsChoice: ParameterDescriptor = {
  id: "channels",
  label: "Channels",
  kind: { type: "choice", options: [{ id: "linked", label: "Linked" }, { id: "separate", label: "Separate" }] },
  default: { choice: "linked" },
};
const level = (base: string, label: string, marker: ParameterDescriptor["histogramMarker"], min: number, max: number, def: number, channel: StretchChannel | null): ParameterDescriptor => ({
  id: channelParameterId(base, channel),
  label,
  kind: { type: "number", min, max, scale: "linear" },
  default: { number: def },
  histogramMarker: marker,
  ...(channel === null ? {} : { channel, shownWhen: separateCondition }),
});

/** Like Histogram Stretch: a Channels choice, then the linked set and one set per channel. */
const histogramLike: ParameterDescriptor[] = [
  channelsChoice,
  ...([null, ...STRETCH_CHANNELS] as (StretchChannel | null)[]).flatMap((channel) => [
    level("shadows", "Shadows", "shadows", 0, 1, 0, channel),
    level("midtones", "Midtones", "midtones", 0.001, 0.999, 0.5, channel),
    level("highlights", "Highlights", "highlights", 0, 1, 1, channel),
  ]),
];

/** Like Arcsinh Stretch: a black point (the shadows marker) with a per-channel copy, and a shared stretch without a marker. */
const arcsinhLike: ParameterDescriptor[] = [
  channelsChoice,
  level("blackPoint", "Black point", "shadows", 0, 1, 0, null),
  { id: "stretch", label: "Stretch", kind: { type: "number", min: 1, max: 1000, scale: "logarithmic" }, default: { number: 100 } },
  ...STRETCH_CHANNELS.map((channel) => level("blackPoint", "Black point", "shadows", 0, 1, 0, channel)),
];

function values(descriptors: ParameterDescriptor[], entries: Record<string, number> = {}, separate = false): ParameterValues {
  const result = defaultValues(descriptors);
  if (separate) result.channels = { choice: "separate" };
  for (const [id, value] of Object.entries(entries)) result[id] = { number: value };
  return result;
}
const num = (set: ParameterValues, id: string): number => {
  const value = set[id];
  return value !== undefined && "number" in value ? value.number : Number.NaN;
};
const ids = (list: ParameterDescriptor[]): string[] => list.map((descriptor) => descriptor.id);

describe("which modules the panel draws", () => {
  it("takes a module with a window of its own that names levels", () => {
    expect(isStretchModule({ hasOwnWindow: true, parameters: histogramLike })).toBe(true);
    expect(isStretchModule({ hasOwnWindow: true, parameters: arcsinhLike })).toBe(true);
  });
  it("leaves Curves (a window, no levels) and the modules without a window to the inspector", () => {
    const curves: ParameterDescriptor[] = [{ id: "curve", label: "Curve", kind: { type: "curve" }, default: {} }];
    expect(isStretchModule({ hasOwnWindow: true, parameters: curves })).toBe(false);
    expect(isStretchModule({ hasOwnWindow: false, parameters: histogramLike })).toBe(false);
    expect(isStretchModule({ parameters: histogramLike })).toBe(false);
  });
});

describe("visible parameters", () => {
  it("shows the linked set only while linked", () => {
    expect(ids(visibleParameters(histogramLike, values(histogramLike), null))).toEqual(["channels", "shadows", "midtones", "highlights"]);
  });
  it("shows a channel's set instead of the linked one", () => {
    expect(ids(visibleParameters(histogramLike, values(histogramLike, {}, true), "green"))).toEqual(["channels", "shadows.green", "midtones.green", "highlights.green"]);
  });
  it("keeps the parameters without a marker when a channel is shown", () => {
    const shown = ids(visibleParameters(arcsinhLike, values(arcsinhLike, {}, true), "blue"));
    expect(shown).toContain("stretch");
    expect(shown).not.toContain("blackPoint");
  });
  it("puts the channel's parameter where its linked twin sat", () => {
    expect(ids(visibleParameters(arcsinhLike, values(arcsinhLike, {}, true), "blue"))).toEqual(["channels", "blackPoint.blue", "stretch"]);
    expect(ids(visibleParameters(arcsinhLike, values(arcsinhLike), null))).toEqual(["channels", "blackPoint", "stretch"]);
  });
  it("hides a channel set whose condition is not met", () => {
    expect(ids(visibleParameters(histogramLike, values(histogramLike), "red"))).not.toContain("shadows.red");
  });
});

describe("marker levels and handles", () => {
  it("puts the midtones at shadows + m * (highlights - shadows)", () => {
    const set = values(histogramLike, { "shadows.green": 0.1, "midtones.green": 0.2, "highlights.green": 0.7 }, true);
    const shown = handles(histogramLike, set, "green");
    expect(shown.map((handle) => handle.id)).toEqual(["shadows.green", "midtones.green", "highlights.green"]);
    expect(shown.map((handle) => handle.marker)).toEqual(["shadows", "midtones", "highlights"]);
    // 0.1 + 0.2 * (0.7 - 0.1)
    expect(shown[1]?.level).toBeCloseTo(0.22, 12);
    expect(shown[0]?.label).toBe("Shadows");
  });
  it("takes the descriptors of the asked channel only, and a condition only while it is met", () => {
    const linked = values(histogramLike, { shadows: 0.1, "shadows.red": 0.4 });
    expect(markerLevels(histogramLike, linked, null).find((entry) => entry.marker === "shadows")?.level).toBe(0.1);
    expect(markerLevels(histogramLike, linked, "red")).toEqual([]);
  });
  it("keeps a level inside 0...1", () => {
    expect(markerLevels(arcsinhLike, values(arcsinhLike, { blackPoint: 1.4 }), null)[0]?.level).toBe(1);
  });
});

describe("channel sets", () => {
  it("copies the linked values to every channel on the first entry", () => {
    const set = values(histogramLike, { shadows: 0.1, midtones: 0.3, highlights: 0.8 }, true);
    const copied = copyingLinkedToChannels(histogramLike, set);
    for (const channel of STRETCH_CHANNELS) {
      expect(num(copied, `shadows.${channel}`)).toBe(0.1);
      expect(num(copied, `midtones.${channel}`)).toBe(0.3);
      expect(num(copied, `highlights.${channel}`)).toBe(0.8);
    }
  });
  it("keeps tuned channel values", () => {
    const set = values(histogramLike, { shadows: 0.1, "shadows.green": 0.05 }, true);
    expect(copyingLinkedToChannels(histogramLike, set)).toEqual(set);
    expect(num(set, "shadows.red")).toBe(0);
  });
  it("leaves linked and mono images without a channel", () => {
    expect(synced(histogramLike, values(histogramLike), "green", 3).channel).toBeNull();
    const separate = values(histogramLike, {}, true);
    const mono = synced(histogramLike, separate, "green", 1);
    expect(mono.channel).toBeNull();
    expect(mono.values).toEqual(separate);
  });
  it("shows red and copies the linked values once when entering Separate", () => {
    const entered = synced(histogramLike, values(histogramLike, { shadows: 0.1 }, true), null, 3);
    expect(entered.channel).toBe("red");
    expect(num(entered.values, "shadows.blue")).toBe(0.1);
    const tuned = { ...entered.values, "shadows.blue": { number: 0.3 } };
    const again = synced(histogramLike, tuned, "blue", 3);
    expect(again.channel).toBe("blue");
    expect(again.values).toEqual(tuned);
    const reentered = synced(histogramLike, tuned, null, 3);
    expect(reentered.channel).toBe("red");
    expect(num(reentered.values, "shadows.blue")).toBe(0.3);
  });
  it("switches to Separate when a colour channel is chosen", () => {
    const state = selecting(histogramLike, "green", values(histogramLike, { midtones: 0.3 }), null, 3);
    expect(state.channel).toBe("green");
    expect(state.values.channels).toEqual({ choice: "separate" });
    expect(num(state.values, "midtones.red")).toBe(0.3);
  });
  it("goes back to Linked for RGB/K and keeps the channel values", () => {
    const state = selecting(histogramLike, null, values(histogramLike, { "shadows.red": 0.2 }, true), "red", 3);
    expect(state.channel).toBeNull();
    expect(state.values.channels).toEqual({ choice: "linked" });
    expect(num(state.values, "shadows.red")).toBe(0.2);
  });
  it("changes nothing for a module without a Channels choice", () => {
    const plain: ParameterDescriptor[] = [level("x", "X", undefined, 0, 1, 0, null)];
    const set = defaultValues(plain);
    expect(selecting(plain, "red", set, null, 3)).toEqual({ values: set, channel: null });
  });
});

describe("moving a marker", () => {
  it("moves shadows and highlights to the level", () => {
    const set = values(histogramLike, { shadows: 0.1, highlights: 0.8 });
    expect(num(movingMarker(histogramLike, "shadows", 0.3, set, null), "shadows")).toBe(0.3);
    expect(num(movingMarker(histogramLike, "highlights", 0.6, set, null), "highlights")).toBe(0.6);
  });
  it("keeps the gap between shadows and highlights", () => {
    const set = values(histogramLike, { shadows: 0.1, highlights: 0.8 });
    expect(num(movingMarker(histogramLike, "shadows", 0.95, set, null), "shadows")).toBeCloseTo(0.8 - MARKER_GAP, 12);
    expect(num(movingMarker(histogramLike, "highlights", 0, set, null), "highlights")).toBeCloseTo(0.1 + MARKER_GAP, 12);
  });
  it("turns the midtones level into the balance between the two points", () => {
    const set = values(histogramLike, { shadows: 0.1, highlights: 0.7 });
    const moved = movingMarker(histogramLike, "midtones", 0.22, set, null);
    expect(num(moved, "midtones")).toBeCloseTo(0.2, 12);
    // The inverse of the level the markers show.
    expect(markerLevels(histogramLike, moved, null).find((entry) => entry.marker === "midtones")?.level).toBeCloseTo(0.22, 12);
    expect(num(movingMarker(histogramLike, "midtones", 0.9, set, null), "midtones")).toBe(0.999);
    expect(num(movingMarker(histogramLike, "midtones", 0, set, null), "midtones")).toBe(0.001);
  });
  it("writes the shown channel's set", () => {
    const moved = movingMarker(histogramLike, "shadows", 0.2, values(histogramLike, {}, true), "blue");
    expect(num(moved, "shadows.blue")).toBe(0.2);
    expect(num(moved, "shadows")).toBe(0);
    expect(num(moved, "shadows.red")).toBe(0);
  });
  it("leaves the values alone where there is no valid place", () => {
    const squeezed = values(histogramLike, { shadows: 0, highlights: 0.00005 });
    expect(movingMarker(histogramLike, "shadows", 0.5, squeezed, null)).toEqual(squeezed);
    const plain = values(arcsinhLike);
    expect(movingMarker(arcsinhLike, "highlights", 0.5, plain, null)).toEqual(plain);
    const inverted = values(histogramLike, { shadows: 0.6, highlights: 0.4 });
    expect(movingMarker(histogramLike, "midtones", 0.5, inverted, null)).toEqual(inverted);
    expect(movingMarker(histogramLike, "shadows", Number.NaN, squeezed, null)).toEqual(squeezed);
  });
  it("keeps a black point below one", () => {
    expect(num(movingMarker(arcsinhLike, "shadows", 1, values(arcsinhLike), null), "blackPoint")).toBeLessThan(1);
  });
});

describe("autozero", () => {
  const extremes: ChannelExtremes[] = [
    { minimum: 0.05, maximum: 0.9 },
    { minimum: 0.02, maximum: 0.7 },
    { minimum: 0.01, maximum: 0.95 },
  ];
  it("switches RGB/K of a colour image to Separate and sets every channel", () => {
    const set = values(histogramLike, { shadows: 0.1, highlights: 0.8 });
    const zeroed = autozero(histogramLike, "shadows", extremes, set, null, 3);
    expect(zeroed.channels).toEqual({ choice: "separate" });
    expect(num(zeroed, "shadows.red")).toBe(0.05);
    expect(num(zeroed, "shadows.green")).toBe(0.02);
    expect(num(zeroed, "shadows.blue")).toBe(0.01);
    // The channels that autozero did not touch start from the linked values.
    expect(num(zeroed, "highlights.red")).toBe(0.8);
    const highlights = autozero(histogramLike, "highlights", extremes, zeroed, "green", 3);
    expect(num(highlights, "highlights.green")).toBe(0.7);
    expect(num(highlights, "highlights.red")).toBe(0.8);
  });
  it("sets only the shown channel", () => {
    const zeroed = autozero(histogramLike, "shadows", extremes, values(histogramLike, {}, true), "blue", 3);
    expect(num(zeroed, "shadows.blue")).toBe(0.01);
    expect(num(zeroed, "shadows.red")).toBe(0);
  });
  it("sets the linked set of a mono image", () => {
    const zeroed = autozero(histogramLike, "highlights", [{ minimum: 0.1, maximum: 0.6 }], values(histogramLike), null, 1);
    expect(num(zeroed, "highlights")).toBe(0.6);
    expect(zeroed.channels).toEqual({ choice: "linked" });
  });
  it("uses the extremes of all channels for a module without channel sets", () => {
    const plain: ParameterDescriptor[] = [level("low", "Low", "shadows", 0, 1, 0, null)];
    expect(num(autozero(plain, "shadows", extremes, defaultValues(plain), null, 3), "low")).toBe(0.01);
  });
  it("skips channels without an extent", () => {
    const degenerate: ChannelExtremes[] = [{ minimum: 0, maximum: 0 }, { minimum: 0.4, maximum: 0.4 }, { minimum: 0.01, maximum: 0.95 }];
    const set = values(histogramLike, { shadows: 0.1 });
    const zeroed = autozero(histogramLike, "shadows", degenerate, set, null, 3);
    expect(num(zeroed, "shadows.red")).toBe(0.1);
    expect(num(zeroed, "shadows.green")).toBe(0.1);
    expect(num(zeroed, "shadows.blue")).toBe(0.01);
    const flat = Array.from({ length: 3 }, () => ({ minimum: 0.3, maximum: 0.3 }));
    expect(autozero(histogramLike, "shadows", flat, set, "red", 3)).toEqual(set);
    expect(autozero(histogramLike, "shadows", [{ minimum: 0, maximum: 0 }], set, null, 1)).toEqual(set);
  });
  it("never leaves shadows at or above highlights", () => {
    const zeroed = autozero(histogramLike, "shadows", [{ minimum: 0.5, maximum: 0.9 }], values(histogramLike, { highlights: 0.3 }), null, 1);
    expect(num(zeroed, "shadows")).toBeCloseTo(0.3 - MARKER_GAP, 12);
    const lifted = autozero(histogramLike, "highlights", [{ minimum: 0.1, maximum: 0.2 }], values(histogramLike, { shadows: 0.5 }), null, 1);
    expect(num(lifted, "highlights")).toBeCloseTo(0.5 + MARKER_GAP, 12);
  });
  it("keeps a black point below one", () => {
    const zeroed = autozero(arcsinhLike, "shadows", [{ minimum: 1, maximum: 1.5 }], values(arcsinhLike), null, 1);
    expect(num(zeroed, "blackPoint")).toBeLessThan(1);
  });
  it("ignores the midtones marker and a wrong number of extremes", () => {
    const set = values(histogramLike);
    expect(autozero(histogramLike, "midtones", extremes, set, null, 3)).toEqual(set);
    expect(autozero(histogramLike, "shadows", extremes.slice(0, 2), set, null, 3)).toEqual(set);
  });
});

describe("clip levels", () => {
  it("follows the set of each channel", () => {
    const linked = clipLevels(histogramLike, values(histogramLike, { shadows: 0.1, highlights: 0.8 }), 3);
    expect(linked).toEqual(Array.from({ length: 3 }, () => ({ low: 0.1, high: 0.8 })));
    const separate = clipLevels(histogramLike, values(histogramLike, { "shadows.green": 0.2, "highlights.green": 0.6 }, true), 3);
    expect(separate[1]).toEqual({ low: 0.2, high: 0.6 });
    expect(separate[0]).toEqual({ low: 0, high: 1 });
  });
  it("uses the linked set for a mono image even when Separate is chosen", () => {
    const set = values(histogramLike, { shadows: 0.1, "highlights.red": 0.5 }, true);
    expect(clipLevels(histogramLike, set, 1)).toEqual([{ low: 0.1, high: 1 }]);
  });
  it("has no high level without a highlights point, and no low one without shadows", () => {
    expect(clipLevels(arcsinhLike, values(arcsinhLike, { blackPoint: 0.05 }), 1)).toEqual([{ low: 0.05, high: null }]);
    const none: ParameterDescriptor[] = [level("x", "X", undefined, 0, 1, 0, null)];
    expect(clipLevels(none, defaultValues(none), 1)).toEqual([{ low: Number.NEGATIVE_INFINITY, high: null }]);
  });
});
