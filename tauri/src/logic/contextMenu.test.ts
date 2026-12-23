import { describe, expect, it } from "vitest";
import { suppressesContextMenu } from "./contextMenu";

describe("suppressesContextMenu", () => {
  it("keeps the page menu (Back, Reload, Inspect) out of the release build", () => {
    expect(suppressesContextMenu(false, true)).toBe(true);
  });
  it("leaves the system's own menu (Cut, Copy, Paste, spelling) to a text field in the release build", () => {
    expect(suppressesContextMenu(true, true)).toBe(false);
  });
  it("leaves every menu alone in a development run", () => {
    expect(suppressesContextMenu(false, false)).toBe(false);
    expect(suppressesContextMenu(true, false)).toBe(false);
  });
});
