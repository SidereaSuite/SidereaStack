import { describe, expect, it } from "vitest";
import { chosenWindow, isOffered, openChoices, otherImages, referenceTo, withDefaultImages, type ImageWindow } from "./imageParameters";
import type { ModuleInfo } from "./parameters";

const window = (id: string, title: string, path = ""): ImageWindow => ({ id, title, path });
const base = window("A", "m45.fits", "/sky/m45.fits");
const stars = window("B", "m45 – Stars");
const other = window("C", "m31.fits", "/sky/m31.fits");

const recombine: ModuleInfo = {
  id: "builtin.star-recombine",
  name: "Recombine Stars",
  category: "color",
  workflowStep: "finish",
  icon: "stars",
  parameters: [
    { id: "image", label: "Star image", kind: { type: "image" }, default: { image: null } },
    { id: "strength", label: "Strength", kind: { type: "number", min: 0, max: 1, scale: "linear" }, default: { number: 1 } },
  ],
};
const invert: ModuleInfo = { ...recombine, id: "builtin.invert", parameters: [] };

describe("isOffered", () => {
  it("offers a module with an image parameter only while a second image is open", () => {
    expect(isOffered(recombine, 1)).toBe(false);
    expect(isOffered(recombine, 2)).toBe(true);
  });
  it("offers every other module with one image", () => {
    expect(isOffered(invert, 1)).toBe(true);
  });
});

describe("otherImages", () => {
  it("lists every window but the active one in the order they were opened", () => {
    expect(otherImages([base, stars, other], "B").map((w) => w.id)).toEqual(["A", "C"]);
  });
  it("lists all of them when no window is active", () => {
    expect(otherImages([base, stars], null)).toHaveLength(2);
  });
});

describe("referenceTo", () => {
  it("stores the name and the file of a window", () => {
    expect(referenceTo(base)).toEqual({ title: "m45.fits", path: "/sky/m45.fits" });
  });
  it("stores only the name of an image without a file", () => {
    expect(referenceTo(stars)).toEqual({ title: "m45 – Stars" });
  });
});

describe("withDefaultImages", () => {
  it("starts every image parameter on the first other image", () => {
    const result = withDefaultImages(recombine, { strength: { number: 1 } }, [stars, other]);
    expect(result.values).toEqual({ strength: { number: 1 }, image: { image: { title: "m45 – Stars" } } });
    expect(result.choices).toEqual({ image: "B" });
  });
  it("keeps the default (no image) without another image", () => {
    const values = { image: { image: null } };
    expect(withDefaultImages(recombine, values, [])).toEqual({ values, choices: {} });
  });
  it("leaves a module without an image parameter alone", () => {
    const values = { strength: { number: 1 } };
    expect(withDefaultImages(invert, values, [stars])).toEqual({ values, choices: {} });
  });
});

describe("chosenWindow", () => {
  it("shows the window that was chosen while it is open", () => {
    expect(chosenWindow({ image: "B" }, "image", [stars, other])).toBe("B");
  });
  it("shows no image once its window is closed or is the active one", () => {
    expect(chosenWindow({ image: "B" }, "image", [other])).toBe("");
  });
  it("shows no image for a parameter nothing was chosen for", () => {
    expect(chosenWindow({}, "image", [stars])).toBe("");
  });
});

describe("openChoices", () => {
  it("passes on only the windows that are still open", () => {
    expect(openChoices({ image: "B", second: "Z" }, [stars, other])).toEqual({ image: "B" });
  });
});
