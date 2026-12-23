import { beforeEach, describe, expect, it, vi } from "vitest";

// The Stack step's window state (SIDEREA-264) without a window: Rust (`api`) and the window's own state are replaced, so what is tested
// is the order of the calls and what ends up in `stack`.
const api = vi.hoisted(() => ({
  snapshot: vi.fn(),
  runState: vi.fn(),
  runDetails: vi.fn(),
  queueState: vi.fn(),
  onRunEvent: vi.fn(() => Promise.resolve(() => undefined)),
  onQueueEvent: vi.fn(() => Promise.resolve(() => undefined)),
  attentionClear: vi.fn(() => Promise.resolve()),
  variantTag: vi.fn(() => Promise.resolve(null)),
}));
const app = vi.hoisted(() => ({
  state: { windows: {} as Record<string, unknown>, doc: null as unknown, project: { path: "/sky/m31" } },
  showStep: vi.fn(),
  adoptOpened: vi.fn(() => Promise.resolve()),
  closeWindow: vi.fn(),
  compareWindows: vi.fn(),
}));
const outer = vi.hoisted(() => ({ openPath: vi.fn() }));
vi.mock("./api", () => api);
vi.mock("../api", () => ({ errorText: (error: unknown) => String(error), openPath: outer.openPath }));
vi.mock("../state", () => app);
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));

const snapshot = { overview: { folder: "/sky/m31" }, mosaic: null, results: [{ path: "/sky/m31/results/new.fits" }, { path: "/sky/m31/results/old.fits" }] };
const idle = { runId: 0, phase: "idle", logCount: 0, alignmentCount: 0 };

type StackModule = typeof import("./state");
let module: StackModule;

beforeEach(async () => {
  vi.clearAllMocks();
  vi.resetModules();
  app.state.doc = null;
  app.state.windows = {};
  api.snapshot.mockResolvedValue(snapshot);
  api.runState.mockResolvedValue(idle);
  api.runDetails.mockResolvedValue({ state: idle, log: [], alignments: [], skipped: [], reference: null, opened: [] });
  api.queueState.mockResolvedValue({ openCount: 0 });
  module = await import("./state");
  // The listeners of the window are set after Vue is loaded, which needs the real `document`.
  vi.stubGlobal("window", { addEventListener: vi.fn() });
  vi.stubGlobal("document", { addEventListener: vi.fn(), visibilityState: "visible" });
});

describe("enterStack", () => {
  it("shows the overview although the run's state is slow to arrive", async () => {
    api.runDetails.mockReturnValue(new Promise(() => undefined));
    void module.enterStack();
    await vi.waitFor(() => expect(module.stack.overview).not.toBeNull());
    expect(module.stack.results).toHaveLength(2);
  });

  it("shows the overview although listening to the run fails", async () => {
    api.onRunEvent.mockRejectedValueOnce(new Error("no events"));
    await module.enterStack();
    expect(module.stack.overview).not.toBeNull();
  });

  it("keeps the newer answer when an older read of the project ends last", async () => {
    let finishOlder: (value: unknown) => void = () => undefined;
    api.snapshot.mockReturnValueOnce(new Promise((resolve) => (finishOlder = resolve)));
    const older = module.refresh();
    api.snapshot.mockResolvedValueOnce({ ...snapshot, overview: { folder: "/sky/newer" } });
    await module.refresh();
    finishOlder({ ...snapshot, overview: { folder: "/sky/older" } });
    await older;
    expect((module.stack.overview as unknown as { folder: string }).folder).toBe("/sky/newer");
  });
});

describe("continueFromStack", () => {
  it("opens the newest result before the next step when no image is open", async () => {
    await module.refresh();
    outer.openPath.mockResolvedValue({ id: "w1", document: { path: "/sky/m31/results/new.fits" }, canvas: {} });
    await module.continueFromStack("linear");
    expect(outer.openPath).toHaveBeenCalledWith("/sky/m31/results/new.fits");
    expect(app.showStep).toHaveBeenCalledWith("linear");
  });

  it("leaves the open image alone", async () => {
    await module.refresh();
    app.state.doc = { path: "/sky/m31.fits" };
    await module.continueFromStack("linear");
    expect(outer.openPath).not.toHaveBeenCalled();
    expect(app.showStep).toHaveBeenCalledWith("linear");
  });

  it("goes on without an image when the project has no result", async () => {
    api.snapshot.mockResolvedValue({ ...snapshot, results: [] });
    await module.refresh();
    await module.continueFromStack("linear");
    expect(outer.openPath).not.toHaveBeenCalled();
    expect(app.showStep).toHaveBeenCalledWith("linear");
  });
});
