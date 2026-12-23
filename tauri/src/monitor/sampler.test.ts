import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { startSampling } from "./sampler";
import type { Reading } from "../stack/types";

const reading = (): Reading => ({ cpuPercent: 10, cpuText: " 10 %", isHigh: false, cores: 8, memoryBytes: 1, memoryText: "1 MB", disk: null, diskText: null });

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

describe("startSampling", () => {
  it("samples at once and then every interval while the window is visible", async () => {
    const read = vi.fn(async () => reading());
    const show = vi.fn();
    const stop = startSampling(read, show, () => true, 2000);
    await vi.advanceTimersByTimeAsync(0);
    expect(read).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(4000);
    expect(read).toHaveBeenCalledTimes(3);
    expect(show).toHaveBeenCalledTimes(3);
    stop();
  });

  it("asks for nothing while the window is hidden", async () => {
    const read = vi.fn(async () => reading());
    let visible = false;
    const stop = startSampling(read, vi.fn(), () => visible, 2000);
    await vi.advanceTimersByTimeAsync(10000);
    expect(read).not.toHaveBeenCalled();
    visible = true;
    await vi.advanceTimersByTimeAsync(2000);
    expect(read).toHaveBeenCalledTimes(1);
    stop();
  });

  it("stops for good when stopped", async () => {
    const read = vi.fn(async () => reading());
    const stop = startSampling(read, vi.fn(), () => true, 2000);
    await vi.advanceTimersByTimeAsync(0);
    stop();
    await vi.advanceTimersByTimeAsync(10000);
    expect(read).toHaveBeenCalledTimes(1);
  });

  it("skips a reading that failed and goes on", async () => {
    const read = vi.fn().mockRejectedValueOnce("no").mockResolvedValue(reading());
    const show = vi.fn();
    const stop = startSampling(read, show, () => true, 2000);
    await vi.advanceTimersByTimeAsync(2000);
    expect(show).toHaveBeenCalledTimes(1);
    stop();
  });
});
