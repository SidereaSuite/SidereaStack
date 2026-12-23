import { describe, expect, it } from "vitest";
import { clearQuestion } from "./clear";

describe("the question before Clear Project", () => {
  const summary = { frames: [{ name: "Lights", count: 12 }, { name: "Darks", count: 3 }], masters: 2, cacheBytes: 1_500_000 };

  it("names the project in the title and Clear Project on the button", () => {
    const question = clearQuestion("M31", summary);
    expect(question.title).toBe("Clear “M31”?");
    expect(question.button).toBe("Clear Project");
  });

  it("lists the frames per group, the masters of the project and the cache, then what stays", () => {
    expect(clearQuestion("M31", summary).message.split("\n")).toEqual([
      "This removes from the project:",
      "• Lights: 12",
      "• Darks: 3",
      "• Master frames of the project (deleted from its folder): 2",
      "• Cache (deleted): 1.5 MB",
      "",
      "Sessions, chosen masters and the reference frame go with the frames. The frame files themselves, the results, the exports and the project's name and settings stay. This cannot be undone.",
    ]);
  });

  it("says so when the project holds no frames", () => {
    const lines = clearQuestion("M31", { frames: [], masters: 0, cacheBytes: 0 }).message.split("\n");
    expect(lines[1]).toBe("• No frames");
    expect(lines[3]).toBe("• Cache (deleted): 0 B");
  });
});
