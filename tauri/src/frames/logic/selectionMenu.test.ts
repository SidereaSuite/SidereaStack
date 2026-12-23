import { describe, expect, it } from "vitest";
import type { FrameMenu } from "../types";
import { selectionFacts } from "./selectionMenu";

const menu = (over: Partial<FrameMenu> = {}): FrameMenu => ({
  count: 1,
  groups: [
    { group: "lights", name: "Lights", disabled: true },
    { group: "darks", name: "Darks", disabled: false },
    { group: "flats", name: "Flats", disabled: false },
    { group: "bias", name: "Bias", disabled: false },
    { group: "unsorted", name: "Unsorted", disabled: false },
  ],
  mode: "single", sessions: [], offersAllSessions: false, allSessionsIsCurrent: false, canReturnToNight: false, excludesAll: false,
  keepAnyway: [], removeKeep: [], lights: 1, hasMissingFrames: false, existing: ["/sky/a.fits"], canShowHeader: true,
  offersTiles: false, tiles: [], automaticTileIsCurrent: false,
  ...over,
});

describe("selectionFacts", () => {
  it("is nothing without a selection", () => {
    expect(selectionFacts(null)).toBeNull();
    expect(selectionFacts(menu({ count: 0 }))).toBeNull();
  });
  it("takes the groups the frames are in already as ones that moving does nothing for", () => {
    expect(selectionFacts(menu())?.moveDisabled).toEqual({ lights: true, darks: false, flats: false, bias: false });
  });
  it("carries whether every selected frame is left out of the stack, and which files exist", () => {
    const facts = selectionFacts(menu({ count: 2, excludesAll: true, existing: ["/a", "/b"] }));
    expect(facts).toMatchObject({ count: 2, excludesAll: true, existing: ["/a", "/b"] });
  });
  it("opens as an image one frame whose file exists, not several and not a missing one", () => {
    expect(selectionFacts(menu())?.canOpenAsImage).toBe(true);
    expect(selectionFacts(menu({ count: 2, existing: ["/a", "/b"] }))?.canOpenAsImage).toBe(false);
    expect(selectionFacts(menu({ existing: [] }))?.canOpenAsImage).toBe(false);
  });
});
