// What the Stretch panel does with a module's parameters, without knowing which module it is: markers, channels and conditions are read from
// the `ParameterDescriptor`s (SIDEREA-272; Swift: `StretchControls` and `HistogramMarkerLevel` in SidereaCore). Value in, value out: nothing
// here touches the state or the window, so the rules are the same for every stretch module and can be tested without one.

import { isShown, numberOf, type HistogramMarker, type ModuleInfo, type ParameterDescriptor, type ParameterValues } from "./parameters";

export type StretchChannel = "red" | "green" | "blue";
/** The colour channels in the order of the planes of the image. */
export const STRETCH_CHANNELS: readonly StretchChannel[] = ["red", "green", "blue"];

/** The shared "Channels" choice of the modules that can work on red, green and blue separately (Rust: `ChannelLinking`). */
export const CHANNELS_PARAMETER = "channels";
export const LINKED = "linked";
export const SEPARATE = "separate";

/** The smallest distance the modules accept between shadows and highlights. */
export const MARKER_GAP = 0.0001;

/** One marker of the shown parameter set: its parameter, which point it is and where it stands (0...1 of the value range). */
export interface StretchHandle {
  id: string;
  marker: HistogramMarker;
  label: string;
  level: number;
}

/** A parameter's histogram marker resolved to a level in 0...1. */
export interface MarkerLevel {
  marker: HistogramMarker;
  level: number;
}

/** The clip levels of one image channel: values below `low` and above `high` (null: no highlights point) count as clipped. */
export interface ClipLevels {
  low: number;
  high: number | null;
}

/** Smallest and largest value of one channel (Rust: `ChannelExtremes`). */
export interface ChannelExtremes {
  minimum: number;
  maximum: number;
}

/** The values and the channel of the stretch controls after a change. `channel` null is RGB/K, the linked set. */
export interface ControlState {
  values: ParameterValues;
  channel: StretchChannel | null;
}

const clamp = (value: number, low: number, high: number): number => Math.min(Math.max(value, low), high);

/**
 * Whether the Stretch panel draws the module: it has a window of its own (Rust: a transfer curve or a curve parameter) and names levels
 * on the histogram. The app knows no module ids: Curves has a window too, but no levels.
 */
export const isStretchModule = (module: Pick<ModuleInfo, "hasOwnWindow" | "parameters">): boolean =>
  module.hasOwnWindow === true && module.parameters.some((descriptor) => descriptor.histogramMarker !== undefined);

/** The id of the per-channel copy of the parameter `base`: "shadows" becomes "shadows.red" (Rust: `ParameterChannel::parameter_id`). */
export const channelParameterId = (base: string, channel: StretchChannel | null): string => (channel === null ? base : `${base}.${channel}`);

/** Whether the module has parameters of its own per colour channel. */
export const hasChannelSets = (descriptors: readonly ParameterDescriptor[]): boolean => descriptors.some((descriptor) => descriptor.channel !== undefined);

/** Whether the module has a "Channels" choice at all. */
export const hasChannelsChoice = (descriptors: readonly ParameterDescriptor[]): boolean => descriptors.some((descriptor) => descriptor.id === CHANNELS_PARAMETER);

/** Whether `values` ask for separate channels that the image can have: only a three-channel image has red, green and blue to separate. */
export function usesSeparateChannels(values: ParameterValues, channelCount: number): boolean {
  const choice = values[CHANNELS_PARAMETER];
  return channelCount === 3 && choice !== undefined && "choice" in choice && choice.choice === SEPARATE;
}

/**
 * The levels of every parameter that declares a marker. Shadows and highlights sit at their value; midtones at the input level the midtones
 * transfer maps to 0.5, `shadows + m * (highlights - shadows)`. Without a shadows/highlights parameter the module works on 0...1.
 * Only the descriptors of `channel` count (null: those that belong to no channel), and one with a `shownWhen` only while it is met.
 */
export function markerLevels(descriptors: readonly ParameterDescriptor[], values: ParameterValues, channel: StretchChannel | null): MarkerLevel[] {
  const own = descriptors.filter((descriptor) => (descriptor.channel ?? null) === channel && isShown(descriptor, values));
  const valueOf = (marker: HistogramMarker): number | undefined => {
    const descriptor = own.find((candidate) => candidate.histogramMarker === marker);
    return descriptor ? numberOf(values, descriptor) : undefined;
  };
  const shadows = valueOf("shadows");
  const highlights = valueOf("highlights");
  const levels: MarkerLevel[] = [];
  for (const descriptor of own) {
    if (!descriptor.histogramMarker) continue;
    const value = numberOf(values, descriptor);
    const level = descriptor.histogramMarker === "midtones" ? (shadows ?? 0) + value * ((highlights ?? 1) - (shadows ?? 0)) : value;
    levels.push({ marker: descriptor.histogramMarker, level: clamp(level, 0, 1) });
  }
  return levels;
}

/**
 * The parameters of the module the panel shows now: those whose condition is met, and of the per-channel ones only the set of `channel`,
 * which takes the place of the linked parameter that has the same marker (so a black point stays where it was in the list).
 */
export function visibleParameters(descriptors: readonly ParameterDescriptor[], values: ParameterValues, channel: StretchChannel | null): ParameterDescriptor[] {
  const hasLinkedTwin = (descriptor: ParameterDescriptor): boolean =>
    descriptor.histogramMarker !== undefined && descriptors.some((other) => other.channel === undefined && other.histogramMarker === descriptor.histogramMarker);
  const result: ParameterDescriptor[] = [];
  for (const descriptor of descriptors) {
    if (!isShown(descriptor, values)) continue;
    if (descriptor.channel !== undefined) {
      // A channel set without a linked twin keeps its own place.
      if (descriptor.channel === channel && !hasLinkedTwin(descriptor)) result.push(descriptor);
    } else if (channel !== null && descriptor.histogramMarker !== undefined) {
      const replacement = descriptors.find((other) => other.channel === channel && other.histogramMarker === descriptor.histogramMarker);
      if (replacement && isShown(replacement, values)) result.push(replacement);
    } else {
      result.push(descriptor);
    }
  }
  return result;
}

/** The marker triangles of the shown parameter set, in the order of the module's parameters. */
export function handles(descriptors: readonly ParameterDescriptor[], values: ParameterValues, channel: StretchChannel | null): StretchHandle[] {
  const levels = markerLevels(descriptors, values, channel);
  const result: StretchHandle[] = [];
  for (const descriptor of visibleParameters(descriptors, values, channel)) {
    const level = levels.find((candidate) => candidate.marker === descriptor.histogramMarker);
    if (descriptor.histogramMarker && level) result.push({ id: descriptor.id, marker: descriptor.histogramMarker, label: descriptor.label, level: level.level });
  }
  return result;
}

// MARK: Channels

/**
 * Gives every per-channel parameter the value its linked twin has (`shadows.red` takes `shadows`), but only while every channel set is still
 * at its defaults, so the first entry into Separate starts from the linked values and later ones keep what was tuned.
 */
export function copyingLinkedToChannels(descriptors: readonly ParameterDescriptor[], values: ParameterValues): ParameterValues {
  const perChannel = descriptors.filter((descriptor) => descriptor.channel !== undefined);
  const atDefault = perChannel.every((descriptor) => {
    const value = values[descriptor.id];
    return value !== undefined && JSON.stringify(value) === JSON.stringify(descriptor.default);
  });
  if (!atDefault) return values;
  const result = { ...values };
  for (const descriptor of perChannel) {
    const suffix = `.${descriptor.channel}`;
    if (!descriptor.id.endsWith(suffix)) continue;
    const linked = values[descriptor.id.slice(0, -suffix.length)];
    if (linked !== undefined) result[descriptor.id] = linked;
  }
  return result;
}

/**
 * Brings `channel` in step with `values`: null unless the values ask for separate channels of a colour image. On the way into Separate
 * (`channel` was null) the channels start from the linked values and the red set is shown.
 */
export function synced(descriptors: readonly ParameterDescriptor[], values: ParameterValues, channel: StretchChannel | null, channelCount: number): ControlState {
  if (!usesSeparateChannels(values, channelCount)) return { values, channel: null };
  return { values: channel === null ? copyingLinkedToChannels(descriptors, values) : values, channel: channel ?? "red" };
}

/**
 * The panel's RGB/K, R, G, B choice: a colour channel switches the module to separate channels, RGB/K back to the linked set (the separate
 * values stay stored). A module without a "Channels" choice is left alone.
 */
export function selecting(
  descriptors: readonly ParameterDescriptor[],
  channel: StretchChannel | null,
  values: ParameterValues,
  current: StretchChannel | null,
  channelCount: number,
): ControlState {
  if (!hasChannelsChoice(descriptors)) return { values, channel: current };
  if (channel === null) return { values: { ...values, [CHANNELS_PARAMETER]: { choice: LINKED } }, channel: null };
  // Only the first entry copies: the copy is skipped while any channel set was tuned.
  const result = copyingLinkedToChannels(descriptors, { ...values, [CHANNELS_PARAMETER]: { choice: SEPARATE } });
  return { values: result, channel: usesSeparateChannels(result, channelCount) ? channel : null };
}

// MARK: Markers

/** The marker parameters of one set: the linked one for null, the channel's own otherwise (only while their condition is met). */
const markerSet = (descriptors: readonly ParameterDescriptor[], channel: StretchChannel | null, values: ParameterValues): ParameterDescriptor[] =>
  descriptors.filter((descriptor) => descriptor.histogramMarker !== undefined && (descriptor.channel ?? null) === channel && isShown(descriptor, values));

/**
 * The value for the parameter of `marker` in `set` that puts the marker at `level`, or null if the set has no such parameter or no valid
 * place for it. Shadows and highlights keep `MARKER_GAP` between them and stay inside their parameter's range; the midtones parameter is
 * the balance between the two (`markerLevels` in reverse).
 */
function valueFor(marker: HistogramMarker, level: number, set: readonly ParameterDescriptor[], values: ParameterValues): { id: string; value: number } | null {
  const descriptorOf = (wanted: HistogramMarker): ParameterDescriptor | undefined => set.find((descriptor) => descriptor.histogramMarker === wanted);
  const numberOfMarker = (wanted: HistogramMarker): number | undefined => {
    const descriptor = descriptorOf(wanted);
    const value = descriptor ? values[descriptor.id] : undefined;
    return value !== undefined && "number" in value ? value.number : undefined;
  };
  const target = descriptorOf(marker);
  if (!target || target.kind.type !== "number" || !Number.isFinite(level)) return null;
  const { min, max } = target.kind;
  const shadows = numberOfMarker("shadows");
  const highlights = numberOfMarker("highlights");
  switch (marker) {
    case "shadows": {
      const upper = Math.min(max, (highlights ?? max) - MARKER_GAP);
      return upper >= min ? { id: target.id, value: Math.min(Math.max(level, min), upper) } : null;
    }
    case "highlights": {
      const lower = Math.max(min, (shadows ?? min) + MARKER_GAP);
      return lower <= max ? { id: target.id, value: Math.min(Math.max(level, lower), max) } : null;
    }
    case "midtones": {
      const low = shadows ?? 0;
      const high = highlights ?? 1;
      return high > low ? { id: target.id, value: Math.min(Math.max((level - low) / (high - low), min), max) } : null;
    }
  }
}

/** Moves a marker of the shown set to `level` (0...1 of the value range) and returns the new values; unchanged if there is no valid place. */
export function movingMarker(
  descriptors: readonly ParameterDescriptor[],
  marker: HistogramMarker,
  level: number,
  values: ParameterValues,
  channel: StretchChannel | null,
): ParameterValues {
  const place = valueFor(marker, level, markerSet(descriptors, channel, values), values);
  return place ? { ...values, [place.id]: { number: place.value } } : values;
}

/** Whether the channel has more than one value: an all-NaN channel (reported as 0 / 0) and a constant one have nothing to set Autozero to. */
export const hasExtent = (extremes: ChannelExtremes): boolean => extremes.minimum < extremes.maximum;

/**
 * Autozero for the shadows or the highlights point (the black point for a module whose only marker is shadows): sets it as tight as
 * possible without clipping a value, from the channel's minimum or maximum, never closer to the other point than `MARKER_GAP`. On RGB/K of
 * a colour image with channel sets it switches to separate channels and sets each; with `channel` only that channel's set; otherwise the
 * one set (from the extremes of all channels). A channel without an extent is skipped.
 */
export function autozero(
  descriptors: readonly ParameterDescriptor[],
  marker: HistogramMarker,
  extremes: readonly ChannelExtremes[],
  values: ParameterValues,
  channel: StretchChannel | null,
  channelCount: number,
): ParameterValues {
  if (marker === "midtones" || extremes.length !== channelCount || extremes.length === 0) return values;
  const setsAll = channelCount === 3 && channel === null && hasChannelSets(descriptors);
  let result = values;
  if (setsAll) {
    // The copy comes first, so the channels autozero leaves alone start from the linked values.
    result = copyingLinkedToChannels(descriptors, { ...result, [CHANNELS_PARAMETER]: { choice: SEPARATE } });
  }

  let targets: { channel: StretchChannel | null; extremes: ChannelExtremes }[];
  const channelIndex = channel === null ? -1 : STRETCH_CHANNELS.indexOf(channel);
  if (setsAll) {
    targets = STRETCH_CHANNELS.map((name, index) => ({ channel: name, extremes: extremes[index] as ChannelExtremes }));
  } else if (channel !== null && extremes[channelIndex] !== undefined) {
    targets = [{ channel, extremes: extremes[channelIndex] as ChannelExtremes }];
  } else {
    const usable = extremes.filter(hasExtent);
    targets = usable.length === 0 ? [] : [{ channel: null, extremes: { minimum: Math.min(...usable.map((e) => e.minimum)), maximum: Math.max(...usable.map((e) => e.maximum)) } }];
  }
  for (const target of targets) {
    if (!hasExtent(target.extremes)) continue;
    const level = marker === "shadows" ? target.extremes.minimum : target.extremes.maximum;
    const place = valueFor(marker, level, markerSet(descriptors, target.channel, result), result);
    if (place) result = { ...result, [place.id]: { number: place.value } };
  }
  return result;
}

/** The clip levels of every image channel for `values`: the shadows and highlights of the set that applies to the channel. */
export function clipLevels(descriptors: readonly ParameterDescriptor[], values: ParameterValues, channelCount: number): ClipLevels[] {
  const separate = usesSeparateChannels(values, channelCount);
  return Array.from({ length: channelCount }, (_, index) => {
    const levels = markerLevels(descriptors, values, separate ? (STRETCH_CHANNELS[index] ?? null) : null);
    const low = levels.find((level) => level.marker === "shadows")?.level;
    const high = levels.find((level) => level.marker === "highlights")?.level;
    return { low: low ?? Number.NEGATIVE_INFINITY, high: high ?? null };
  });
}
