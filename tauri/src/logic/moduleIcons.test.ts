import { describe, expect, it } from "vitest";
import { iconNames, iconPartNames, iconUrl } from "../assets/iconFiles";
import { COLOR_TOKENS, colorVariable, GRADIENTS, gradientStops, layersOf, MODULE_ICONS } from "./moduleIcons";

describe("the module icon table", () => {
  it("names only known colours and gradients (a misspelled token would draw in the neutral colour)", () => {
    for (const [name, layers] of Object.entries(MODULE_ICONS)) {
      for (const layer of layers) {
        if (layer.paint === "color") expect(COLOR_TOKENS.has(layer.token), `${name}.${layer.part}`).toBe(true);
        if (layer.paint === "gradient") expect(GRADIENTS[layer.token], `${name}.${layer.part}`).toBeDefined();
        if (layer.paint === "neutral") expect(layer.token).toBe("");
      }
    }
    for (const gradient of Object.values(GRADIENTS)) for (const token of gradient.tokens) expect(COLOR_TOKENS.has(token)).toBe(true);
  });
  it("has an SVG file for every layer", () => {
    const parts = new Set(iconPartNames());
    for (const [name, layers] of Object.entries(MODULE_ICONS)) for (const layer of layers) expect(parts.has(`${name}.${layer.part}`), `${name}.${layer.part}`).toBe(true);
  });
  it("leaves no part file unused", () => {
    const used = new Set(Object.entries(MODULE_ICONS).flatMap(([name, layers]) => layers.map((layer) => `${name}.${layer.part}`)));
    expect(iconPartNames().filter((part) => !used.has(part))).toEqual([]);
  });
  it("draws an icon that is not in the table as a single-colour one", () => {
    expect(layersOf("invert")).toBeUndefined();
    expect(iconUrl("invert")).toBeDefined();
    expect(iconNames()).toEqual(expect.arrayContaining(["open", "export", "raw", "graxpert", "undo", "redo", "info", "mask", "check"]));
  });
});

describe("colours", () => {
  it("name the CSS variable of a token", () => {
    expect(colorVariable("iconRed")).toBe("--icon-red");
    expect(colorVariable("iconGeometry")).toBe("--icon-geometry");
  });
  it("spread the stops of a gradient evenly", () => {
    expect(gradientStops(GRADIENTS.skyToGlow!)).toEqual([
      { offset: 0, variable: "--icon-blue" },
      { offset: 1, variable: "--icon-orange" },
    ]);
    expect(gradientStops(GRADIENTS.rgbDrop!).map((stop) => stop.offset)).toEqual([0, 0.5, 1]);
  });
});
