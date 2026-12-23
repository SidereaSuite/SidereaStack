import { beforeEach, describe, expect, it, vi } from "vitest";

const guard = vi.fn();
const stopForQuit = vi.fn(async () => undefined);
vi.mock("./api", () => ({ guard: () => guard(), stopForQuit: () => stopForQuit() }));

import { askStackBeforeQuit, quitQuestion, refuseSwitchWhileStacking } from "./lifecycle";

beforeEach(() => {
  guard.mockReset();
  stopForQuit.mockClear();
});

describe("refuseSwitchWhileStacking", () => {
  it("throws the note while a stack runs and lets the switch go otherwise", async () => {
    guard.mockResolvedValue({ switchRefusal: "A stack is running.", quitLines: [] });
    await expect(refuseSwitchWhileStacking()).rejects.toBe("A stack is running.");
    guard.mockResolvedValue({ switchRefusal: null, quitLines: [] });
    await expect(refuseSwitchWhileStacking()).resolves.toBeUndefined();
  });
});

describe("askStackBeforeQuit", () => {
  it("does not ask when nothing stacks", async () => {
    guard.mockResolvedValue({ switchRefusal: null, quitLines: [] });
    expect(await askStackBeforeQuit()).toBe(true);
    expect(stopForQuit).not.toHaveBeenCalled();
  });

  it("keeps the run when the person cancels", async () => {
    guard.mockResolvedValue({ switchRefusal: null, quitLines: ["A stack is still running. Quitting cancels it."] });
    const asked = askStackBeforeQuit();
    await vi.waitFor(() => expect(quitQuestion.resolve).not.toBeNull());
    expect(quitQuestion.lines).toEqual(["A stack is still running. Quitting cancels it."]);
    quitQuestion.resolve?.(false);
    expect(await asked).toBe(false);
    expect(stopForQuit).not.toHaveBeenCalled();
  });

  it("cancels the run and waits for it when the person quits", async () => {
    guard.mockResolvedValue({ switchRefusal: null, quitLines: ["A stack is still running. Quitting cancels it."] });
    const asked = askStackBeforeQuit();
    await vi.waitFor(() => expect(quitQuestion.resolve).not.toBeNull());
    quitQuestion.resolve?.(true);
    expect(await asked).toBe(true);
    expect(stopForQuit).toHaveBeenCalledOnce();
  });
});
