import { describe, expect, it } from "vitest";
import { COMMANDS } from "./commands";
import { NO_CONTEXT, buildMenuBar, commandIdsOf, isCommandEnabled, type Menu, type MenuContext, type MenuNode } from "./menuModel";

const WORKING: MenuContext = {
  hasImage: true, hasProject: true, recents: [{ title: "~/M31", available: true }, { title: "Andromeda — /Volumes/Sky/M31", available: false }],
  hasLights: true, stackRunning: false, typing: false, framesSelection: { shown: false, facts: null }, historyShown: true, syncViews: false, loupe: { available: true, open: true }, help: { acts: false, canGoBack: false, canGoForward: false }, viewerAvailable: true, waitingForGraxpert: false, step: "stretch", canApply: true, canCopySteps: true, canPasteSteps: true, canPaint: true, paintMode: true, erasing: false, showMask: true, showsImage: true, crosshair: false,
  windows: [
    { id: "a", title: "m31.fits", active: true, minimized: false },
    { id: "b", title: "m42.fits", active: false, minimized: false },
  ],
  canArrange: true,
  desktops: { labels: ["Desktop 1", "2 · Lights", "Desktop 3"], activeIndex: 1, canAdd: true },
  compared: false, linked: false, blinking: false,
  frame: { available: true, playing: false, excluded: false },
  display: { autoStretch: true, linkedChannels: true, colorImage: true },
  undo: { target: "image", enabled: true, title: "Undo" }, redo: { target: "image", enabled: false, title: "Redo" },
};

const FACTS = {
  count: 1,
  moveDisabled: { lights: true, darks: false, flats: false, bias: false },
  excludesAll: false,
  existing: ["/sky/a.fits"],
  canOpenAsImage: true,
};

const find = (menus: Menu[], id: string): Extract<MenuNode, { kind: "command" }> => {
  const found = (nodes: MenuNode[]): Extract<MenuNode, { kind: "command" }> | undefined => {
    for (const node of nodes) {
      if (node.kind === "command" && node.id === id) return node;
      if (node.kind === "submenu") {
        const inner = found(node.items);
        if (inner) return inner;
      }
    }
    return undefined;
  };
  for (const menu of menus) {
    const hit = found(menu.items);
    if (hit) return hit;
  }
  throw new Error(`no item ${id}`);
};
const titles = (menus: Menu[]): string[] => menus.map((menu) => menu.title);

describe("the menu bar", () => {
  it("has the menus of the Swift app on the Mac, the app menu first", () => {
    expect(titles(buildMenuBar(NO_CONTEXT, "mac"))).toEqual(["Siderea Stack", "File", "Edit", "View", "Image", "Frame", "Stack", "Window", "Help"]);
  });
  it("has the same menus without the app menu on Windows and Linux", () => {
    expect(titles(buildMenuBar(NO_CONTEXT, "windows"))).toEqual(["File", "Edit", "View", "Image", "Frame", "Stack", "Window", "Help"]);
    expect(titles(buildMenuBar(NO_CONTEXT, "linux"))).toEqual(["File", "Edit", "View", "Image", "Frame", "Stack", "Window", "Help"]);
  });
  it("puts About, Settings and Quit in the app menu of the Mac and in File, Edit and Help elsewhere", () => {
    const mac = buildMenuBar(NO_CONTEXT, "mac")[0]!;
    expect(mac.items.filter((node) => node.kind === "predefined").map((node) => (node.kind === "predefined" ? node.item : ""))).toEqual(
      ["services", "hide", "hideOthers", "showAll"],
    );
    // The About window is ours (it shows the catalog credits and the licences), not the system's panel.
    expect(find([mac], "app.about").title).toBe("About Siderea Stack");
    // Not the system's Quit item: it ends the app without asking about unsaved edits.
    expect(find([mac], "app.quit")).toMatchObject({ title: "Quit Siderea Stack", accelerator: "CmdOrCtrl+Q", enabled: true });
    expect(find([mac], "app.settings").accelerator).toBe("CmdOrCtrl+Comma");
    const windows = buildMenuBar(NO_CONTEXT, "windows");
    expect(find(windows, "app.quit").shortcut).toBe("Ctrl+Q");
    expect(find(windows, "app.about").title).toBe("About Siderea Stack");
    expect(find(windows, "app.settings").shortcut).toBe("Ctrl+,");
  });
  it("gives the Window and Help menus their role on the Mac", () => {
    const menus = buildMenuBar(NO_CONTEXT, "mac");
    expect(menus.find((menu) => menu.title === "Window")?.role).toBe("window");
    expect(menus.find((menu) => menu.title === "Help")?.role).toBe("help");
  });
  it("has system items (Cut, Copy, Paste) only on the Mac", () => {
    const flat = (menus: Menu[]): string[] => menus.flatMap((menu) => menu.items.map((node) => (node.kind === "predefined" ? node.item : "")));
    expect(flat(buildMenuBar(NO_CONTEXT, "mac"))).toContain("paste");
    expect(flat(buildMenuBar(NO_CONTEXT, "windows"))).not.toContain("paste");
  });
  it("shows every command of the table in the menu of at least one system", () => {
    // The Frame menu holds other items in the Frames step, so that step is looked at too.
    const framesStep: MenuContext = { ...WORKING, step: "frames", framesSelection: { shown: true, facts: FACTS } };
    const shown = new Set(
      [WORKING, framesStep].flatMap((context) => [...commandIdsOf(buildMenuBar(context, "mac")), ...commandIdsOf(buildMenuBar(context, "windows"))]),
    );
    // Nine desktops exist only when nine desktops exist: the rest of them are in the table for their key.
    const missing = COMMANDS.map((command) => command.id).filter((id) => !shown.has(id) && !/^desktop\.show\.[4-9]$/.test(id));
    expect(missing).toEqual([]);
  });
  it("shows one desktop item per desktop with its name, the shown one checked", () => {
    const menus = buildMenuBar(WORKING, "mac");
    expect(find(menus, "desktop.show.2")).toMatchObject({ title: "2 · Lights", checked: true, accelerator: "Control+Alt+2" });
    expect(find(menus, "desktop.show.1").checked).toBe(false);
    expect(() => find(menus, "desktop.show.4")).toThrow();
  });
  it("lists the images of the desktop by name and checks the active one", () => {
    const menus = buildMenuBar(WORKING, "mac");
    expect(find(menus, "window.show.a")).toMatchObject({ title: "m31.fits", checked: true });
    expect(find(menus, "window.show.b").checked).toBe(false);
  });
  it("offers to move the image to every other desktop and to a new one", () => {
    const menus = buildMenuBar(WORKING, "mac");
    expect(commandIdsOf(menus).filter((id) => id.startsWith("window.moveToDesktop."))).toEqual(["window.moveToDesktop.0", "window.moveToDesktop.2"]);
    expect(find(menus, "window.moveToNewDesktop").enabled).toBe(true);
    expect(find(buildMenuBar({ ...WORKING, desktops: { ...WORKING.desktops, canAdd: false } }, "mac"), "window.moveToNewDesktop").enabled).toBe(false);
  });
});

describe("what is enabled", () => {
  it("always enables the commands that need nothing open", () => {
    for (const id of ["app.settings", "file.newProject", "file.openProject", "help.help"]) expect(find(buildMenuBar(NO_CONTEXT, "mac"), id).enabled).toBe(true);
  });
  it("saves, copies (Save Project As…) and switches a project only while one is open", () => {
    for (const id of ["file.saveProject", "file.saveProjectAs", "file.switchProject"]) {
      expect(find(buildMenuBar(NO_CONTEXT, "mac"), id).enabled, id).toBe(false);
      expect(find(buildMenuBar(WORKING, "mac"), id).enabled, id).toBe(true);
    }
  });
  it("lists the recent projects, the ones that are gone disabled, and nothing to open without any", () => {
    const menus = buildMenuBar(WORKING, "mac");
    expect(find(menus, "file.openRecent.0")).toMatchObject({ title: "~/M31", enabled: true });
    expect(find(menus, "file.openRecent.1")).toMatchObject({ title: "Andromeda — /Volumes/Sky/M31", enabled: false });
    const file = buildMenuBar(NO_CONTEXT, "mac").find((menu) => menu.title === "File");
    expect(file?.items.find((node) => node.kind === "submenu" && node.title === "Open Recent Project")).toMatchObject({ enabled: false, items: [] });
  });
  it("needs an image for snapshots, edit projects and GraXpert, and a waiting image to stop waiting", () => {
    for (const id of ["file.saveSnapshot", "file.saveSnapshotAs", "file.saveEditProject", "image.openInGraxpert"]) {
      expect(find(buildMenuBar(NO_CONTEXT, "mac"), id).enabled, id).toBe(false);
      expect(find(buildMenuBar(WORKING, "mac"), id).enabled, id).toBe(true);
    }
    expect(find(buildMenuBar(NO_CONTEXT, "mac"), "file.openEditProject").enabled).toBe(true);
    expect(find(buildMenuBar(WORKING, "mac"), "image.stopGraxpert").enabled).toBe(false);
    expect(find(buildMenuBar({ ...WORKING, waitingForGraxpert: true }, "mac"), "image.stopGraxpert").enabled).toBe(true);
  });
  it("offers Siderea Viewer on the Mac only, and only when iCloud Drive is there", () => {
    expect(find(buildMenuBar(WORKING, "mac"), "file.sendToViewer").enabled).toBe(true);
    expect(find(buildMenuBar({ ...WORKING, viewerAvailable: false }, "mac"), "file.sendToViewer").enabled).toBe(false);
    expect(commandIdsOf(buildMenuBar(WORKING, "windows"))).not.toContain("file.sendToViewer");
    expect(commandIdsOf(buildMenuBar(WORKING, "linux"))).not.toContain("file.sendToViewer");
  });
  it("needs an image for closing, saving, exporting and zooming", () => {
    const empty = buildMenuBar(NO_CONTEXT, "mac");
    for (const id of ["file.closeImage", "file.saveSession", "file.exportTiff", "file.showHeader", "view.fit", "view.zoomIn"]) expect(find(empty, id).enabled).toBe(false);
    const working = buildMenuBar(WORKING, "mac");
    for (const id of ["file.closeImage", "file.saveSession", "file.exportTiff", "file.showHeader", "view.fit", "view.zoomIn"]) expect(find(working, id).enabled).toBe(true);
    expect(find(empty, "file.openImage").enabled).toBe(true);
    expect(find(empty, "file.openSession").enabled).toBe(true);
  });
  it("has Open Raw Sensor Data right after Open Image, without a key and usable without an image (SIDEREA-265)", () => {
    for (const platform of ["mac", "windows"] as const) {
      const menus = buildMenuBar(NO_CONTEXT, platform);
      const file = menus.find((menu) => menu.title === "File");
      const ids = (file?.items ?? []).map((node) => (node.kind === "command" ? node.id : ""));
      expect(ids.indexOf("file.openRawSensor")).toBe(ids.indexOf("file.openImage") + 1);
      expect(find(menus, "file.openRawSensor")).toMatchObject({ title: "Open Raw Sensor Data…", enabled: true });
      expect(find(menus, "file.openRawSensor").accelerator).toBeUndefined();
    }
  });
  it("keeps Undo and Redo usable while a text field has the focus, so they can undo typing in it", () => {
    const typing = { target: "text", enabled: true, title: "Undo" } as const;
    const menus = buildMenuBar({ ...NO_CONTEXT, undo: typing, redo: { ...typing, title: "Redo" } }, "mac");
    expect(find(menus, "edit.undo").enabled).toBe(true);
    expect(find(menus, "edit.redo").enabled).toBe(true);
  });
  it("follows the steps and the clipboard", () => {
    const menus = buildMenuBar({ ...WORKING, canCopySteps: false, canPasteSteps: false, canApply: false }, "mac");
    expect(find(menus, "edit.copySteps").enabled).toBe(false);
    expect(find(menus, "edit.pasteSteps").enabled).toBe(false);
    expect(find(menus, "image.applyModule").enabled).toBe(false);
    expect(find(buildMenuBar(WORKING, "mac"), "image.applyModule").enabled).toBe(true);
  });
  it("needs two visible windows for the neighbours and for comparing", () => {
    const one = { ...WORKING, windows: [{ id: "a", title: "m31.fits", active: true, minimized: false }] };
    expect(find(buildMenuBar(one, "mac"), "window.next").enabled).toBe(false);
    expect(find(buildMenuBar(one, "mac"), "window.compare").enabled).toBe(false);
    expect(find(buildMenuBar(WORKING, "mac"), "window.next").enabled).toBe(true);
    expect(find(buildMenuBar(WORKING, "mac"), "window.compare").enabled).toBe(true);
    const minimized = { ...WORKING, windows: WORKING.windows.map((window) => ({ ...window, minimized: window.id === "b" })) };
    expect(find(buildMenuBar(minimized, "mac"), "window.next").enabled).toBe(false);
  });
  it("moves and resizes only a window that may be arranged", () => {
    expect(find(buildMenuBar(WORKING, "mac"), "window.move.left").enabled).toBe(true);
    const locked = buildMenuBar({ ...WORKING, canArrange: false }, "mac");
    expect(find(locked, "window.move.left").enabled).toBe(false);
    expect(find(locked, "window.resize.wider").enabled).toBe(false);
  });
  it("lets the toggles say what they do and check the ones that are on", () => {
    const compared = buildMenuBar({ ...WORKING, compared: true, linked: true, blinking: true }, "mac");
    expect(find(compared, "window.compare").title).toBe("Stop Comparing");
    expect(find(compared, "window.link").title).toBe("Unlink Compared Windows");
    expect(find(compared, "window.blink").title).toBe("Stop Blinking");
    expect(find(compared, "window.link").enabled).toBe(true);
    const plain = buildMenuBar(WORKING, "mac");
    expect(find(plain, "window.link").enabled).toBe(false);
    expect(find(plain, "window.blink").enabled).toBe(false);
    expect(find(plain, "window.blink").title).toBe("Blink Compared Images");
  });
  it("checks the open step, the mask and the eraser", () => {
    const menus = buildMenuBar({ ...WORKING, erasing: true, showMask: false }, "mac");
    expect(find(menus, "step.stretch").checked).toBe(true);
    expect(find(menus, "step.linear").checked).toBe(false);
    expect(find(menus, "view.showMask").checked).toBe(false);
    expect(find(menus, "view.paintMask").checked).toBe(true);
    expect(find(menus, "view.eraser").checked).toBe(true);
    expect(find(buildMenuBar({ ...WORKING, paintMode: false }, "mac"), "view.eraser").enabled).toBe(false);
  });
});

describe("the pixel crosshair item", () => {
  it("sits in the View menu after Actual Size and is checked while the crosshair is shown", () => {
    const view = buildMenuBar(WORKING, "mac").find((menu) => menu.title === "View")!;
    const ids = commandIdsOf([view]);
    expect(ids.indexOf("view.pixelCrosshair")).toBe(ids.indexOf("view.actualSize") + 1);
    expect(find(buildMenuBar(WORKING, "mac"), "view.pixelCrosshair").checked).toBe(false);
    expect(find(buildMenuBar({ ...WORKING, crosshair: true }, "mac"), "view.pixelCrosshair").checked).toBe(true);
    expect(find(buildMenuBar(WORKING, "mac"), "view.pixelCrosshair").shortcut).toBe("⌥⌘P");
    expect(find(buildMenuBar(WORKING, "windows"), "view.pixelCrosshair").shortcut).toBe("Ctrl+Alt+P");
  });
  it("needs an image on screen: a page of its own in place of the windows disables it", () => {
    expect(find(buildMenuBar(WORKING, "mac"), "view.pixelCrosshair").enabled).toBe(true);
    expect(find(buildMenuBar({ ...WORKING, showsImage: false }, "mac"), "view.pixelCrosshair").enabled).toBe(false);
    expect(find(buildMenuBar({ ...WORKING, hasImage: false }, "mac"), "view.pixelCrosshair").enabled).toBe(false);
  });
});

describe("the display items of the View menu (SIDEREA-268)", () => {
  it("come after the mask items behind a line, Auto-Stretch first, with ⇧⌘A for it", () => {
    const view = buildMenuBar(WORKING, "mac").find((menu) => menu.title === "View")!;
    const ids = commandIdsOf([view]);
    expect(ids).toEqual(expect.arrayContaining(["view.autoStretch", "view.linkedChannels"]));
    expect(ids.indexOf("view.linkedChannels")).toBe(ids.indexOf("view.autoStretch") + 1);
    expect(ids.indexOf("view.autoStretch")).toBeGreaterThan(ids.indexOf("view.eraser"));
    expect(find(buildMenuBar(WORKING, "mac"), "view.autoStretch").shortcut).toBe("⇧⌘A");
    expect(find(buildMenuBar(WORKING, "mac"), "view.autoStretch").accelerator).toBe("CmdOrCtrl+Shift+A");
    expect(find(buildMenuBar(WORKING, "windows"), "view.autoStretch").shortcut).toBe("Ctrl+Shift+A");
    expect(find(buildMenuBar(WORKING, "mac"), "view.linkedChannels").shortcut).toBeUndefined();
  });
  it("are checked as the active window shows its image", () => {
    const off = { autoStretch: false, linkedChannels: false, colorImage: true };
    expect(find(buildMenuBar(WORKING, "mac"), "view.autoStretch").checked).toBe(true);
    expect(find(buildMenuBar(WORKING, "mac"), "view.linkedChannels").checked).toBe(true);
    expect(find(buildMenuBar({ ...WORKING, display: off }, "mac"), "view.autoStretch").checked).toBe(false);
    expect(find(buildMenuBar({ ...WORKING, display: off }, "mac"), "view.linkedChannels").checked).toBe(false);
  });
  it("need an image on screen; Linked Channels also a color image with the stretch on", () => {
    const enabled = (context: MenuContext, id: string): boolean => find(buildMenuBar(context, "mac"), id).enabled;
    expect(enabled(WORKING, "view.autoStretch")).toBe(true);
    expect(enabled(WORKING, "view.linkedChannels")).toBe(true);
    expect(enabled({ ...WORKING, hasImage: false }, "view.autoStretch")).toBe(false);
    expect(enabled({ ...WORKING, showsImage: false }, "view.autoStretch")).toBe(false);
    expect(enabled({ ...WORKING, showsImage: false }, "view.linkedChannels")).toBe(false);
    expect(enabled({ ...WORKING, display: { autoStretch: true, linkedChannels: true, colorImage: false } }, "view.linkedChannels")).toBe(false);
    expect(enabled({ ...WORKING, display: { autoStretch: false, linkedChannels: true, colorImage: true } }, "view.autoStretch")).toBe(true);
    expect(enabled({ ...WORKING, display: { autoStretch: false, linkedChannels: true, colorImage: true } }, "view.linkedChannels")).toBe(false);
  });
});

describe("the Frame menu of the Analyze step", () => {
  const ids = ["frame.previous", "frame.next", "frame.play", "frame.exclude"];
  const frameMenu = (menus: Menu[]): Menu | undefined => menus.find((menu) => menu.title === "Frame");
  it("has Previous, Next, Play and Exclude in the order of the Swift app, Exclude after a line", () => {
    const items = frameMenu(buildMenuBar(WORKING, "mac"))?.items ?? [];
    expect(items.map((node) => (node.kind === "command" ? node.id : node.kind))).toEqual(["frame.previous", "frame.next", "frame.play", "separator", "frame.exclude"]);
  });
  it("has the keys of the Swift app", () => {
    const menus = buildMenuBar(WORKING, "mac");
    expect(commandIdsOf(menus)).toEqual(expect.arrayContaining(ids));
    expect(ids.map((id) => find(menus, id).shortcut)).toEqual(["⌘[", "⌘]", "⇧⌘P", "⌘E"]);
    expect(ids.map((id) => find(menus, id).accelerator)).toEqual(["CmdOrCtrl+BracketLeft", "CmdOrCtrl+BracketRight", "CmdOrCtrl+Shift+P", "CmdOrCtrl+E"]);
    expect(find(buildMenuBar(WORKING, "windows"), "frame.play").shortcut).toBe("Ctrl+Shift+P");
  });
  it("is usable while the Analyze step shows frames and disabled otherwise", () => {
    expect(commandIdsOf(buildMenuBar(NO_CONTEXT, "mac"))).toEqual(expect.arrayContaining(ids));
    for (const id of ids) {
      expect(find(buildMenuBar(NO_CONTEXT, "mac"), id).enabled, id).toBe(false);
      expect(find(buildMenuBar(WORKING, "mac"), id).enabled, id).toBe(true);
    }
  });
  it("says what Play and Exclude would do now", () => {
    const plain = buildMenuBar(WORKING, "mac");
    expect(find(plain, "frame.play").title).toBe("Play");
    expect(find(plain, "frame.exclude").title).toBe("Exclude from Stack");
    const running = buildMenuBar({ ...WORKING, frame: { available: true, playing: true, excluded: true } }, "mac");
    expect(find(running, "frame.play").title).toBe("Pause");
    expect(find(running, "frame.exclude").title).toBe("Include in Stack");
  });
});

describe("shortcuts in the menu", () => {
  it("writes them for the system: glyphs on the Mac, Ctrl elsewhere", () => {
    expect(find(buildMenuBar(WORKING, "mac"), "file.openImage").shortcut).toBe("⌘O");
    expect(find(buildMenuBar(WORKING, "windows"), "file.openImage").shortcut).toBe("Ctrl+O");
    expect(find(buildMenuBar(WORKING, "linux"), "view.paintMask").shortcut).toBe("Ctrl+Alt+B");
  });
  it("hands the native menu the accelerator", () => {
    expect(find(buildMenuBar(WORKING, "mac"), "edit.redo").accelerator).toBe("CmdOrCtrl+Shift+Z");
    expect(find(buildMenuBar(WORKING, "mac"), "window.move.left").accelerator).toBe("CmdOrCtrl+Control+Left");
  });
  it("has none for the items without a key", () => {
    expect(find(buildMenuBar(WORKING, "mac"), "window.tile").accelerator).toBeUndefined();
    expect(find(buildMenuBar(WORKING, "mac"), "window.show.a").shortcut).toBeUndefined();
  });
});

describe("Undo and Redo in the menu", () => {
  it("show the title and the state the target gives", () => {
    const menus = buildMenuBar({
      ...WORKING,
      undo: { target: "project", enabled: true, title: "Undo Exclude Frames" },
      redo: { target: "project", enabled: false, title: "Redo" },
    }, "mac");
    expect(find(menus, "edit.undo")).toMatchObject({ title: "Undo Exclude Frames", enabled: true });
    expect(find(menus, "edit.redo")).toMatchObject({ title: "Redo", enabled: false });
  });
  it("are disabled with nothing to undo", () => {
    const menus = buildMenuBar(NO_CONTEXT, "windows");
    expect(find(menus, "edit.undo").enabled).toBe(false);
    expect(find(menus, "edit.redo").enabled).toBe(false);
  });
});

describe("the project commands of the File menu (SIDEREA-274)", () => {
  const fileIds = (platform: "mac" | "windows" | "linux" = "mac"): string[] => {
    const file = buildMenuBar(WORKING, platform).find((menu) => menu.title === "File")!;
    return file.items.map((node) => (node.kind === "command" ? node.id : node.kind === "submenu" ? `submenu:${node.title}` : node.kind));
  };
  const enabled = (context: MenuContext, id: string): boolean => find(buildMenuBar(context, "mac"), id).enabled;
  const project = ["file.newStack", "file.reviewFrames", "file.addFrames", "file.addFolders", "file.manageSessions", "file.showLogs"];

  it("puts New Stack and Review Frames after Open Session and the frame commands after Add to Stack Queue, as in the Swift app", () => {
    const ids = fileIds();
    expect(ids.slice(ids.indexOf("file.openSession"), ids.indexOf("file.openSession") + 3)).toEqual(["file.openSession", "file.newStack", "file.reviewFrames"]);
    const queue = ids.indexOf("file.addToStackQueue");
    expect(ids.slice(queue, queue + 8)).toEqual([
      "file.addToStackQueue", "separator", "file.addFrames", "file.addFolders", "file.sessionsAndCalibration", "file.manageSessions", "file.clearProject", "file.importMasters",
    ]);
    expect(ids[queue + 8]).toBe("file.showLogs");
    expect(ids).toContain("submenu:Open Recent Project");
  });
  it("has the keys of the Swift app, with Ctrl for Command on Windows and Linux", () => {
    const keys = (platform: "mac" | "windows", id: string): string | undefined => find(buildMenuBar(WORKING, platform), id).shortcut;
    expect(["file.newStack", "file.reviewFrames", "file.addFrames", "file.addFolders"].map((id) => keys("mac", id))).toEqual(["⇧⌘N", "⇧⌘R", "⇧⌘I", "⌥⇧⌘I"]);
    expect(["file.newStack", "file.reviewFrames", "file.addFrames", "file.addFolders"].map((id) => keys("windows", id))).toEqual(
      ["Ctrl+Shift+N", "Ctrl+Shift+R", "Ctrl+Shift+I", "Ctrl+Alt+Shift+I"],
    );
    for (const id of ["file.sessionsAndCalibration", "file.manageSessions", "file.clearProject", "file.importMasters", "file.showLogs"]) expect(keys("mac", id), id).toBeUndefined();
  });
  it("needs an open project, except Import Master Frames: the library belongs to the app", () => {
    for (const id of project) {
      expect(enabled(NO_CONTEXT, id), id).toBe(false);
      expect(enabled(WORKING, id), id).toBe(true);
    }
    expect(enabled(NO_CONTEXT, "file.importMasters")).toBe(true);
    expect(enabled(NO_CONTEXT, "file.clearProject")).toBe(false);
  });
  it("opens Sessions and Calibration only for a project with light frames, as the Swift app does", () => {
    expect(enabled({ ...WORKING, hasLights: false }, "file.sessionsAndCalibration")).toBe(false);
    expect(enabled({ ...WORKING, hasLights: false }, "file.manageSessions")).toBe(true);
    expect(enabled(WORKING, "file.sessionsAndCalibration")).toBe(true);
  });
  it("does not clear a project while a stack runs", () => {
    expect(enabled({ ...WORKING, stackRunning: true }, "file.clearProject")).toBe(false);
    expect(enabled({ ...WORKING, stackRunning: true }, "file.addFrames")).toBe(true);
  });
  it("names the file manager of the system in Show Logs", () => {
    const title = (platform: "mac" | "windows" | "linux"): string => find(buildMenuBar(WORKING, platform), "file.showLogs").title;
    expect([title("mac"), title("windows"), title("linux")]).toEqual(["Show Logs in Finder", "Show Logs in Explorer", "Show Logs in Files"]);
  });
});

describe("the History, Loupe and Sync Views items (SIDEREA-275)", () => {
  const menu = (context: MenuContext, title: string, platform: "mac" | "windows" = "mac"): Menu => buildMenuBar(context, platform).find((entry) => entry.title === title)!;
  const enabled = (context: MenuContext, id: string): boolean => find(buildMenuBar(context, "mac"), id).enabled;
  const submenu = (context: MenuContext, title: string): Extract<MenuNode, { kind: "submenu" }> | undefined =>
    menu(context, "View").items.find((node): node is Extract<MenuNode, { kind: "submenu" }> => node.kind === "submenu" && node.title === title);

  it("puts History in the View menu right after the workflow steps, checked while the strip is shown", () => {
    const ids = commandIdsOf([menu(WORKING, "View")]);
    expect(ids.indexOf("view.history")).toBe(ids.indexOf("step.export") + 1);
    expect(find(buildMenuBar(WORKING, "mac"), "view.history")).toMatchObject({ title: "History", checked: true, shortcut: "⇧⌘H", accelerator: "CmdOrCtrl+Shift+H" });
    expect(find(buildMenuBar(WORKING, "windows"), "view.history").shortcut).toBe("Ctrl+Shift+H");
    expect(find(buildMenuBar({ ...WORKING, historyShown: false }, "mac"), "view.history").checked).toBe(false);
    expect(enabled(NO_CONTEXT, "view.history")).toBe(true);
  });
  it("puts Loupe at Center and Move Loupe behind the mask items, before the display items, usable where a frame can be magnified", () => {
    const ids = commandIdsOf([menu(WORKING, "View")]);
    expect(ids.indexOf("view.loupeCenter")).toBeGreaterThan(ids.indexOf("view.eraser"));
    expect(ids.indexOf("view.loupe.left")).toBeGreaterThan(ids.indexOf("view.loupeCenter"));
    expect(ids.indexOf("view.autoStretch")).toBeGreaterThan(ids.indexOf("view.loupe.down"));
    expect(find(buildMenuBar(WORKING, "mac"), "view.loupeCenter").shortcut).toBe("⌥⌘L");
    expect(find(buildMenuBar(WORKING, "windows"), "view.loupeCenter").shortcut).toBe("Ctrl+Alt+L");
    expect(enabled(WORKING, "view.loupeCenter")).toBe(true);
    expect(enabled({ ...WORKING, loupe: { available: false, open: false } }, "view.loupeCenter")).toBe(false);
    expect(enabled(NO_CONTEXT, "view.loupeCenter")).toBe(false);
  });
  it("moves the loupe with the Option arrows (Alt on Windows and Linux), only while a loupe is open", () => {
    const keys = (platform: "mac" | "windows"): (string | undefined)[] => ["left", "right", "up", "down"].map((side) => find(buildMenuBar(WORKING, platform), `view.loupe.${side}`).shortcut);
    expect(keys("mac")).toEqual(["⌥←", "⌥→", "⌥↑", "⌥↓"]);
    expect(keys("windows")).toEqual(["Alt+Left", "Alt+Right", "Alt+Up", "Alt+Down"]);
    expect(submenu(WORKING, "Move Loupe")?.items.map((node) => (node.kind === "command" ? node.title : ""))).toEqual(["Left", "Right", "Up", "Down"]);
    const unopened = { ...WORKING, loupe: { available: true, open: false } };
    expect(submenu(WORKING, "Move Loupe")?.enabled).toBe(true);
    expect(submenu(unopened, "Move Loupe")?.enabled).toBe(false);
    for (const side of ["left", "right", "up", "down"]) {
      expect(enabled(WORKING, `view.loupe.${side}`), side).toBe(true);
      expect(enabled(unopened, `view.loupe.${side}`), side).toBe(false);
    }
  });
  it("puts Sync Views in the Window menu after Cascade Windows: a toggle that needs two windows", () => {
    const ids = commandIdsOf([menu(WORKING, "Window")]);
    expect(ids.indexOf("window.syncViews")).toBe(ids.indexOf("window.cascade") + 1);
    const on = find(buildMenuBar({ ...WORKING, syncViews: true }, "mac"), "window.syncViews");
    expect(on).toMatchObject({ title: "Sync Views", checked: true, enabled: true });
    expect(on.accelerator).toBeUndefined();
    expect(find(buildMenuBar(WORKING, "mac"), "window.syncViews").checked).toBe(false);
    expect(enabled({ ...WORKING, windows: WORKING.windows.slice(0, 1) }, "window.syncViews")).toBe(false);
    expect(enabled(NO_CONTEXT, "window.syncViews")).toBe(false);
  });
  it("tells a key whether its command is enabled", () => {
    expect(isCommandEnabled("view.loupe.left", WORKING)).toBe(true);
    expect(isCommandEnabled("view.loupe.left", { ...WORKING, loupe: { available: true, open: false } })).toBe(false);
    expect(isCommandEnabled("file.openImage", NO_CONTEXT)).toBe(true);
    expect(isCommandEnabled("no.such.command", NO_CONTEXT)).toBe(false);
  });
});

describe("the Help menu of the help window (SIDEREA-276)", () => {
  const acting = { ...WORKING, help: { acts: true, canGoBack: true, canGoForward: false } };
  const help = (context: MenuContext, platform: "mac" | "windows"): string[] => {
    const menu = buildMenuBar(context, platform).find((entry) => entry.title === "Help")!;
    return menu.items.map((node) => (node.kind === "command" ? node.id : node.kind));
  };
  it("lists Back, Forward and Find after the help item", () => {
    expect(help(WORKING, "mac")).toEqual(["help.help", "separator", "help.back", "help.forward", "help.find"]);
    expect(help(WORKING, "windows")).toEqual(["help.help", "separator", "help.back", "help.forward", "help.find", "separator", "app.about"]);
  });
  it("greys Back and Forward out when there is nothing to go to, and all three when the help window is not the one the menu acts on", () => {
    const enabled = (context: MenuContext, id: string): boolean => find(buildMenuBar(context, "mac"), id).enabled;
    expect(enabled(acting, "help.back")).toBe(true);
    expect(enabled(acting, "help.forward")).toBe(false);
    expect(enabled(acting, "help.find")).toBe(true);
    expect(enabled(WORKING, "help.back")).toBe(false);
    expect(enabled(WORKING, "help.find")).toBe(false);
    expect(enabled({ ...acting, help: { acts: false, canGoBack: true, canGoForward: true } }, "help.forward")).toBe(false);
  });
  it("shows the keys of each system", () => {
    expect(find(buildMenuBar(acting, "mac"), "help.back")).toMatchObject({ shortcut: "⌘[", accelerator: "CmdOrCtrl+BracketLeft" });
    expect(find(buildMenuBar(acting, "mac"), "help.find").shortcut).toBe("⌘F");
    expect(find(buildMenuBar(acting, "windows"), "help.back").shortcut).toBe("Alt+Left");
    expect(find(buildMenuBar(acting, "windows"), "help.forward").shortcut).toBe("Alt+Right");
    expect(find(buildMenuBar(acting, "windows"), "help.find").shortcut).toBe("Ctrl+F");
  });
});

describe("the Frame menu of the Frames step (SIDEREA-251)", () => {
  const FRAMES: MenuContext = { ...WORKING, step: "frames", frame: { available: false, playing: false, excluded: false }, framesSelection: { shown: true, facts: FACTS } };
  const frameMenu = (context: MenuContext, platform: "mac" | "windows" | "linux" = "mac"): Menu => buildMenuBar(context, platform).find((menu) => menu.title === "Frame")!;
  const enabled = (context: MenuContext, id: string): boolean => find(buildMenuBar(context, "mac"), id).enabled;

  it("acts on the selected frames: Move to, Exclude, Open as Image, Show in Finder, Remove from Project", () => {
    expect(commandIdsOf([frameMenu(FRAMES)])).toEqual([
      "frame.moveTo.lights", "frame.moveTo.darks", "frame.moveTo.flats", "frame.moveTo.bias", "frame.exclude", "frame.openAsImage", "frame.showInFinder", "frame.remove",
    ]);
    const move = frameMenu(FRAMES).items[0];
    expect(move).toMatchObject({ kind: "submenu", title: "Move to", enabled: true });
  });
  it("has the keys of the Swift app, and its own on Windows and Linux where Command and Control do not go together", () => {
    const keys = (platform: "mac" | "windows"): (string | undefined)[] =>
      ["frame.moveTo.lights", "frame.moveTo.darks", "frame.moveTo.flats", "frame.moveTo.bias", "frame.exclude", "frame.openAsImage", "frame.showInFinder", "frame.remove"].map(
        (id) => find(buildMenuBar(FRAMES, platform), id).shortcut,
      );
    expect(keys("mac")).toEqual(["⌃⌘1", "⌃⌘2", "⌃⌘3", "⌃⌘4", "⌘E", "⌘↓", "⌘R", "⌘⌫"]);
    expect(keys("windows")).toEqual(["Ctrl+Alt+Shift+1", "Ctrl+Alt+Shift+2", "Ctrl+Alt+Shift+3", "Ctrl+Alt+Shift+4", "Ctrl+E", "Ctrl+Down", "Ctrl+R", "Ctrl+Delete"]);
    expect(find(buildMenuBar(FRAMES, "mac"), "frame.remove").accelerator).toBe("CmdOrCtrl+Backspace");
  });
  it("says that no frames are selected, in a line that does nothing", () => {
    const none = frameMenu({ ...FRAMES, framesSelection: { shown: true, facts: null } });
    expect(none.items).toEqual([{ kind: "command", id: "frame.none", title: "No Frames Selected", enabled: false }]);
  });
  it("keeps the items of the Analyze step outside the Frames step", () => {
    expect(commandIdsOf([frameMenu(WORKING)])).toEqual(["frame.previous", "frame.next", "frame.play", "frame.exclude"]);
  });
  it("greys Move to a group out when the frames are in it already", () => {
    expect(enabled(FRAMES, "frame.moveTo.lights")).toBe(false);
    expect(enabled(FRAMES, "frame.moveTo.darks")).toBe(true);
  });
  it("opens one frame as an image, not several and not one whose file is gone", () => {
    expect(enabled(FRAMES, "frame.openAsImage")).toBe(true);
    const several = { ...FACTS, count: 2, canOpenAsImage: false };
    expect(enabled({ ...FRAMES, framesSelection: { shown: true, facts: several } }, "frame.openAsImage")).toBe(false);
    expect(enabled({ ...FRAMES, framesSelection: { shown: true, facts: { ...FACTS, existing: [] } } }, "frame.showInFinder")).toBe(false);
    expect(enabled(FRAMES, "frame.showInFinder")).toBe(true);
  });
  it("names the file manager of the system in Show in Finder", () => {
    expect(find(buildMenuBar(FRAMES, "mac"), "frame.showInFinder").title).toBe("Show in Finder");
    expect(find(buildMenuBar(FRAMES, "windows"), "frame.showInFinder").title).toBe("Show in Explorer");
    expect(find(buildMenuBar(FRAMES, "linux"), "frame.showInFinder").title).toBe("Show in Files");
  });
  it("says what Exclude would do to the selected frames", () => {
    expect(find(buildMenuBar(FRAMES, "mac"), "frame.exclude")).toMatchObject({ title: "Exclude from Stack", enabled: true });
    const excluded = { ...FRAMES, framesSelection: { shown: true, facts: { ...FACTS, excludesAll: true } } };
    expect(find(buildMenuBar(excluded, "mac"), "frame.exclude").title).toBe("Include in Stack");
  });
  it("leaves the keys of Remove and Open as Image to a text field that has the focus", () => {
    const typing = { ...FRAMES, typing: true };
    expect(enabled(typing, "frame.remove")).toBe(false);
    expect(enabled(typing, "frame.openAsImage")).toBe(false);
    expect(enabled(typing, "frame.exclude")).toBe(true);
    expect(enabled(FRAMES, "frame.remove")).toBe(true);
  });
});

describe("the Stack menu (SIDEREA-251)", () => {
  const stackMenu = (context: MenuContext): Menu => buildMenuBar(context, "mac").find((menu) => menu.title === "Stack")!;
  it("has Stack Variants… and, after a line, Cancel Stack", () => {
    expect(stackMenu(WORKING).items.map((node) => (node.kind === "command" ? node.id : node.kind))).toEqual(["stack.variants", "separator", "stack.cancel"]);
    expect(find(buildMenuBar(WORKING, "mac"), "stack.cancel")).toMatchObject({ title: "Cancel Stack", shortcut: "⌘.", accelerator: "CmdOrCtrl+Period" });
    expect(find(buildMenuBar(WORKING, "windows"), "stack.cancel").shortcut).toBe("Ctrl+.");
  });
  it("offers the variants with a project in any step, and cancel only while a stack runs", () => {
    const enabled = (context: MenuContext, id: string): boolean => find(buildMenuBar(context, "mac"), id).enabled;
    expect(enabled(WORKING, "stack.variants")).toBe(true);
    expect(enabled({ ...WORKING, hasProject: false }, "stack.variants")).toBe(false);
    expect(enabled(WORKING, "stack.cancel")).toBe(false);
    expect(enabled({ ...WORKING, stackRunning: true, step: "linear" }, "stack.cancel")).toBe(true);
    expect(enabled({ ...WORKING, stackRunning: true, step: "frames" }, "stack.cancel")).toBe(true);
  });
});
