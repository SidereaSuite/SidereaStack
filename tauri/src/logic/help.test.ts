import { describe, expect, it } from "vitest";
import { HOME_TOPIC, NO_HELP_WINDOW, WHATS_NEW_TOPIC, helpKeysActing, moduleTopic, stepTopic } from "./help";
import { WORKFLOW_STEPS } from "./workflow";

// The topics are what the window sends to `help_open`; the Rust enum `Topic` (`help/pages.rs`) reads exactly this JSON.
describe("the help topics", () => {
  it("are the JSON that Rust reads", () => {
    expect(JSON.stringify(HOME_TOPIC)).toBe('{"kind":"home"}');
    expect(JSON.stringify(WHATS_NEW_TOPIC)).toBe('{"kind":"whatsNew"}');
    expect(JSON.stringify(moduleTopic("builtin.crop"))).toBe('{"kind":"module","id":"builtin.crop"}');
    expect(JSON.stringify(stepTopic("export"))).toBe('{"kind":"step","step":"export"}');
  });

  it("name every workflow step by the id Rust knows", () => {
    // The step names of the Rust enum `Step` (`help/pages.rs`), in the order of the workflow.
    const rustSteps = ["frames", "analyze", "stack", "linear", "stretch", "finish", "export"];
    expect(WORKFLOW_STEPS.map((step) => stepTopic(step.id))).toEqual(rustSteps.map((step) => ({ kind: "step", step })));
  });
});

describe("helpKeysActing", () => {
  const open = { ...NO_HELP_WINDOW, open: true };
  it("is off without a help window", () => {
    expect(helpKeysActing("mac", NO_HELP_WINDOW)).toBe(false);
    expect(helpKeysActing("windows", NO_HELP_WINDOW)).toBe(false);
  });
  it("is on while the help window is the key window on the Mac, and only then", () => {
    expect(helpKeysActing("mac", open)).toBe(false);
    expect(helpKeysActing("mac", { ...open, focused: true })).toBe(true);
  });
  it("is on while the help window is open on Windows and Linux, where the menu is in the other window", () => {
    expect(helpKeysActing("windows", open)).toBe(true);
    expect(helpKeysActing("linux", open)).toBe(true);
  });
  it("is off when the help window closes with the focus still reported", () => {
    expect(helpKeysActing("mac", { ...NO_HELP_WINDOW, focused: true })).toBe(false);
  });
});
