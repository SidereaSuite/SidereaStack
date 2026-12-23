import { beforeEach, describe, expect, it, vi } from "vitest";

// The window's side of the help without a window: Rust (`api`) is replaced, so what is tested is what the window sends and what it does
// with a failure.
const api = vi.hoisted(() => ({
  errorText: (error: unknown) => String(error),
  helpOpen: vi.fn(),
}));
vi.mock("./api", () => api);

import { openHelp } from "./help";
import { moduleTopic, stepTopic } from "./logic/help";
import { state } from "./state";

beforeEach(() => {
  api.helpOpen.mockReset();
  state.error = null;
});

describe("openHelp", () => {
  it("sends the topic to Rust", async () => {
    api.helpOpen.mockResolvedValue(undefined);
    await openHelp(moduleTopic("builtin.curves"));
    await openHelp(stepTopic("stack"));
    expect(api.helpOpen.mock.calls).toEqual([[{ kind: "module", id: "builtin.curves" }], [{ kind: "step", step: "stack" }]]);
    expect(state.error).toBeNull();
  });

  it("shows a failure as the error text and does not throw", async () => {
    api.helpOpen.mockRejectedValue("The help window could not be opened.");
    await openHelp(stepTopic("frames"));
    expect(state.error).toBe("The help window could not be opened.");
  });
});
