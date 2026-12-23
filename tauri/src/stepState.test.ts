import { beforeEach, describe, expect, it, vi } from "vitest";

// Opening a step and the module that is open (SIDEREA-264): without a window, Rust (`api`) is replaced, so what is tested is what the
// state decides.
const api = vi.hoisted(() => ({
  cancelPreview: vi.fn(() => Promise.resolve()),
  setShowsBefore: vi.fn(() => Promise.resolve()),
  histogram: vi.fn(),
}));
vi.mock("./api", () => api);
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
vi.mock("./theme", () => ({ showAppearance: vi.fn(), showTextSize: vi.fn(), startTheme: vi.fn(), storedTextSize: () => 100 }));

import { selectModule, showStep, state } from "./state";

beforeEach(() => {
  vi.clearAllMocks();
  state.step = "linear";
  state.selectedId = null;
  state.histogram = null;
  state.modules = [{ id: "builtin.arcsinh-stretch", parameters: [] } as never];
});

describe("showStep", () => {
  it("closes the open module when another processing step opens", () => {
    state.step = "linear";
    state.selectedId = "builtin.gradient-removal";
    showStep("stretch");
    expect(state.step).toBe("stretch");
    expect(state.selectedId).toBeNull();
    expect(api.cancelPreview).toHaveBeenCalled();
  });

  it("closes the open module when a step without modules opens", () => {
    state.selectedId = "builtin.gradient-removal";
    showStep("export");
    expect(state.selectedId).toBeNull();
  });

  it("keeps the open module when the step that is open is chosen again", () => {
    state.selectedId = "builtin.gradient-removal";
    showStep("linear");
    expect(state.selectedId).toBe("builtin.gradient-removal");
  });
});

describe("selectModule", () => {
  it("reads the histogram of the image again when a module opens", async () => {
    api.histogram.mockResolvedValue({ channels: [[1, 2, 3]] });
    selectModule("builtin.arcsinh-stretch");
    await vi.waitFor(() => expect(state.histogram).toEqual([[1, 2, 3]]));
  });
});
