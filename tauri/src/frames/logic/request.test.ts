import { describe, expect, it } from "vitest";
import { ALL_SESSIONS, ariaSort, emptyFilter, groupChosen, isFiltered, pickGroup, pickSession, pruneFilter, sessionChosen, showAll, toggleSort } from "./request";

describe("pickSession", () => {
  it("chooses one session", () => {
    expect(pickSession(emptyFilter(), "n1", false).scopes).toEqual(["n1"]);
  });

  it("replaces the choice with another one", () => {
    expect(pickSession({ ...emptyFilter(), scopes: ["n1"] }, "n2", false).scopes).toEqual(["n2"]);
  });

  it("adds and takes away with Command", () => {
    const two = pickSession({ ...emptyFilter(), scopes: ["n1"] }, "n2", true);
    expect(two.scopes).toEqual(["n1", "n2"]);
    expect(pickSession(two, "n1", true).scopes).toEqual(["n2"]);
  });

  it("a second click on the only chosen session clears it", () => {
    expect(pickSession({ ...emptyFilter(), scopes: ["n1"] }, "n1", false).scopes).toEqual([]);
  });

  it("All Sessions clears the choice", () => {
    expect(pickSession({ ...emptyFilter(), scopes: ["n1", "n2"] }, ALL_SESSIONS, false).scopes).toEqual([]);
  });

  it("drops the review of selected frames", () => {
    expect(pickSession({ ...emptyFilter(), only: ["a"] }, "n1", false).only).toBeNull();
  });
});

describe("pickGroup", () => {
  it("chooses, adds and clears groups like sessions", () => {
    const lights = pickGroup(emptyFilter(), "lights", false);
    expect(lights.groups).toEqual(["lights"]);
    expect(pickGroup(lights, "darks", true).groups).toEqual(["lights", "darks"]);
    expect(pickGroup(lights, "lights", false).groups).toEqual([]);
  });
});

describe("what is chosen", () => {
  it("All Sessions is chosen while no session is", () => {
    expect(sessionChosen(emptyFilter(), ALL_SESSIONS)).toBe(true);
    expect(sessionChosen({ ...emptyFilter(), scopes: ["n1"] }, ALL_SESSIONS)).toBe(false);
    expect(sessionChosen({ ...emptyFilter(), scopes: ["n1"] }, "n1")).toBe(true);
  });

  it("knows a chosen group and a filtered table", () => {
    const filter = pickGroup(emptyFilter(), "flats", false);
    expect(groupChosen(filter, "flats")).toBe(true);
    expect(isFiltered(filter)).toBe(true);
    expect(isFiltered(showAll())).toBe(false);
    expect(isFiltered({ ...emptyFilter(), only: [] })).toBe(true);
  });

  it("drops sessions that are gone", () => {
    expect(pruneFilter({ ...emptyFilter(), scopes: ["n1", "n2"] }, ["n2", "n3"]).scopes).toEqual(["n2"]);
  });
});

describe("toggleSort", () => {
  it("sorts a new column ascending", () => {
    expect(toggleSort(null, "name")).toEqual({ key: "name", ascending: true });
    expect(toggleSort({ key: "name", ascending: false }, "gain")).toEqual({ key: "gain", ascending: true });
  });

  it("turns the sorted column around", () => {
    expect(toggleSort({ key: "name", ascending: true }, "name")).toEqual({ key: "name", ascending: false });
    expect(toggleSort({ key: "name", ascending: false }, "name")).toEqual({ key: "name", ascending: true });
  });

  it("tells a screen reader which way a heading is sorted", () => {
    expect(ariaSort({ key: "name", ascending: true }, "name")).toBe("ascending");
    expect(ariaSort({ key: "name", ascending: false }, "name")).toBe("descending");
    expect(ariaSort({ key: "name", ascending: false }, "gain")).toBe("none");
    expect(ariaSort(null, "gain")).toBe("none");
  });
});
