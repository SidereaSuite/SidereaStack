import { describe, expect, it } from "vitest";
import {
  defaultValues,
  formatNumber,
  isShown,
  histogramLines,
  curvePerChannel,
  needsOtherImage,
  sliderPosition,
  valueAtPosition,
  type ModuleInfo,
  type ParameterDescriptor,
} from "./parameters";

const channels: ParameterDescriptor = {
  id: "channels",
  label: "Channels",
  kind: { type: "choice", options: [{ id: "linked", label: "Linked" }, { id: "separate", label: "Separate" }] },
  default: { choice: "linked" },
};
const red: ParameterDescriptor = {
  id: "shadows.red",
  label: "Shadows",
  kind: { type: "number", min: 0, max: 1, scale: "linear" },
  default: { number: 0 },
  shownWhen: { parameterId: "channels", optionId: "separate" },
};
const module = (parameters: ParameterDescriptor[]): ModuleInfo => ({
  id: "builtin.x",
  name: "X",
  category: "intensity",
  workflowStep: "stretch",
  icon: "x",
  parameters,
});

describe("defaultValues", () => {
  it("takes the default of every descriptor", () => {
    expect(defaultValues([channels, red])).toEqual({ channels: { choice: "linked" }, "shadows.red": { number: 0 } });
  });
  it("leaves out a default the inspector cannot hold", () => {
    expect(defaultValues([{ ...red, default: { vector: [] } }])).toEqual({});
  });
});

describe("isShown", () => {
  it("shows a parameter without a condition", () => {
    expect(isShown(channels, {})).toBe(true);
  });
  it("shows a conditional parameter only while its choice has the option", () => {
    expect(isShown(red, { channels: { choice: "linked" } })).toBe(false);
    expect(isShown(red, { channels: { choice: "separate" } })).toBe(true);
    expect(isShown(red, {})).toBe(false);
  });
});

describe("needsOtherImage", () => {
  it("is true for a module with an image parameter only", () => {
    expect(needsOtherImage(module([channels, red]))).toBe(false);
    expect(needsOtherImage(module([{ ...red, kind: { type: "image" } }]))).toBe(true);
  });
});

describe("values of the other kinds", () => {
  it("takes the defaults of an image, a curve and a spectral curve parameter", () => {
    const curve = { master: { points: [] }, red: { points: [] }, green: { points: [] }, blue: { points: [] }, pivot: 0.25 };
    const descriptors: ParameterDescriptor[] = [
      { id: "second", label: "Second", kind: { type: "image" }, default: { image: null } },
      { id: "curves", label: "Curves", kind: { type: "curve" }, default: { curve } },
      { id: "own", label: "Own", kind: { type: "spectralCurve" }, default: { spectralCurve: null } },
    ];
    expect(defaultValues(descriptors)).toEqual({ second: { image: null }, curves: { curve }, own: { spectralCurve: null } });
  });
});

describe("histogramLines", () => {
  const level = (id: string, marker: "shadows" | "midtones", extra: Partial<ParameterDescriptor> = {}): ParameterDescriptor => ({
    id,
    label: id,
    kind: { type: "number", min: 0, max: 1, scale: "linear" },
    default: { number: 0 },
    histogramMarker: marker,
    ...extra,
  });
  it("lists a line per level at its value, and none for a parameter that is not a level", () => {
    const lines = histogramLines([level("shadows", "shadows"), level("midtones", "midtones"), red], { shadows: { number: 0.1 }, midtones: { number: 0.4 } });
    expect(lines).toEqual([
      { marker: "shadows", value: 0.1, channel: null },
      { marker: "midtones", value: 0.4, channel: null },
    ]);
  });
  it("leaves out the levels that are not shown", () => {
    const separate = level("shadows.red", "shadows", { channel: "red", shownWhen: { parameterId: "channels", optionId: "separate" } });
    expect(histogramLines([separate], { channels: { choice: "linked" } })).toEqual([]);
    expect(histogramLines([separate], { channels: { choice: "separate" }, "shadows.red": { number: 0.2 } })).toEqual([{ marker: "shadows", value: 0.2, channel: "red" }]);
  });
});

describe("curvePerChannel", () => {
  const curves: ParameterDescriptor = {
    id: "curves",
    label: "Curves",
    kind: { type: "curve", perChannel: { parameterId: "channels", optionId: "separate" } },
    default: {},
  };
  it("follows the choice its kind names", () => {
    expect(curvePerChannel(curves, { channels: { choice: "separate" } })).toBe(true);
    expect(curvePerChannel(curves, { channels: { choice: "linked" } })).toBe(false);
    expect(curvePerChannel({ ...curves, kind: { type: "curve" } }, { channels: { choice: "separate" } })).toBe(false);
  });
});

describe("slider mapping", () => {
  it("is linear and clamps", () => {
    expect(sliderPosition(0.25, 0, 1, "linear")).toBe(0.25);
    expect(sliderPosition(5, 0, 1, "linear")).toBe(1);
    expect(valueAtPosition(0.5, 0, 10, "linear")).toBe(5);
  });
  it("puts the geometric middle of a logarithmic range at the middle", () => {
    expect(sliderPosition(1, 0.01, 100, "logarithmic")).toBeCloseTo(0.5, 12);
    expect(valueAtPosition(0.5, 0.01, 100, "logarithmic")).toBeCloseTo(1, 12);
  });
  it("maps the ends exactly to the bounds", () => {
    expect(valueAtPosition(0, 0.001, 0.999, "logarithmic")).toBe(0.001);
    expect(valueAtPosition(1, 0.001, 0.999, "logarithmic")).toBe(0.999);
  });
});

describe("formatNumber", () => {
  it("uses more decimals for a smaller range", () => {
    expect(formatNumber(0.5, 0.001, 0.999)).toBe("0.500");
    expect(formatNumber(0.5, 0, 1)).toBe("0.50");
    expect(formatNumber(2.5, 0, 20)).toBe("2.5");
    expect(formatNumber(120.4, 0, 500)).toBe("120");
  });
});
