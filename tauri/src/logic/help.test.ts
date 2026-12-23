import { describe, expect, it } from "vitest";
import { HOME_TOPIC, WHATS_NEW_TOPIC, moduleTopic, stepTopic } from "./help";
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
