import { describe, expect, it } from "vitest";
import { NO_CONTEXT, buildMenuBar, commandIdsOf } from "../logic/menuModel";

// The stack queue is reachable from the menus on every step and with no project open (SIDEREA-259; Swift: File ▸ Add to Stack Queue…,
// Window ▸ Stack Queue).
describe("the stack queue in the menu bar", () => {
  for (const platform of ["mac", "windows", "linux"] as const) {
    it(`has Add to Stack Queue… in File and Stack Queue in Window on ${platform}, both enabled without a project`, () => {
      const menus = buildMenuBar(NO_CONTEXT, platform);
      const file = menus.find((menu) => menu.title === "File");
      const window = menus.find((menu) => menu.role === "window");
      const add = file?.items.find((node) => node.kind === "command" && node.id === "file.addToStackQueue");
      const queue = window?.items.find((node) => node.kind === "command" && node.id === "window.stackQueue");
      expect(add).toMatchObject({ kind: "command", title: "Add to Stack Queue…", enabled: true });
      expect(queue).toMatchObject({ kind: "command", title: "Stack Queue", enabled: true });
      expect(commandIdsOf(menus)).toContain("window.stackQueue");
    });
  }
});
