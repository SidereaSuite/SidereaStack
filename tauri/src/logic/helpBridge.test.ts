import { describe, expect, it } from "vitest";

// The script every page of the help carries (`src-tauri/src/help/bridge.js`, SIDEREA-276): it tells the app whether the window's history has a
// page before and after, and gives the help window its own keys on Windows and Linux. It runs in a web view, so it is run here against a
// stand-in for the page: the same code, with the window, the history and the storage faked.
const SOURCE = Object.values(import.meta.glob<string>("../../src-tauri/src/help/bridge.js", { query: "?raw", import: "default", eager: true }))[0] ?? "";

type Listener = (event: Record<string, unknown>) => void;

interface FakePage {
  reports: string[];
  history: { state: unknown; pushState: (state: unknown, title: string, url?: string) => void; replaceState: (state: unknown, title: string, url?: string) => void; back: () => void; forward: () => void };
  calls: string[];
  fire: (type: string, event?: Record<string, unknown>) => void;
  clicked: string[];
  keys: Record<string, unknown>[];
  window: Record<string, unknown>;
}

interface Options {
  mac?: boolean;
  navigation?: { canGoBack: boolean; canGoForward: boolean; listeners: Listener[]; addEventListener: (type: string, listener: Listener) => void };
  search?: boolean;
  state?: unknown;
  storage?: Record<string, string>;
}

function run(options: Options = {}): FakePage {
  const listeners = new Map<string, Listener[]>();
  const reports: string[] = [];
  const calls: string[] = [];
  const clicked: string[] = [];
  const keys: Record<string, unknown>[] = [];
  const store: Record<string, string> = { ...options.storage };
  const history: FakePage["history"] = {
    state: options.state ?? null,
    pushState(state: unknown): void {
      history.state = state;
    },
    replaceState(state: unknown): void {
      history.state = state;
    },
    back: (): void => void calls.push("back"),
    forward: (): void => void calls.push("forward"),
  };
  const fakeWindow: Record<string, unknown> = {
    history,
    sessionStorage: { getItem: (key: string) => store[key] ?? null, setItem: (key: string, value: string) => void (store[key] = value) },
    addEventListener: (type: string, listener: Listener) => void listeners.set(type, [...(listeners.get(type) ?? []), listener]),
    navigation: options.navigation,
  };
  const document = {
    querySelector: (selector: string) => (options.search && selector.includes("local-search") ? { click: () => void clicked.push("search") } : null),
    dispatchEvent: (event: Record<string, unknown>) => void keys.push(event),
  };
  class FakeKeyboardEvent {
    constructor(public type: string, init: Record<string, unknown>) {
      Object.assign(this, init);
    }
  }
  const navigator = { platform: options.mac ? "MacIntel" : "Win32", userAgent: "" };
  new Function("window", "document", "navigator", "history", "sessionStorage", "fetch", "KeyboardEvent", SOURCE)(
    fakeWindow, document, navigator, history, fakeWindow.sessionStorage, (url: string) => void reports.push(url), FakeKeyboardEvent,
  );
  return { reports, history, calls, clicked, keys, window: fakeWindow, fire: (type, event = {}) => (listeners.get(type) ?? []).forEach((listener) => listener(event)) };
}

const query = (report: string | undefined): string => (report ?? "").replace(/&t=\d+$/, "");

describe("the help bridge reports the history of the window", () => {
  it("reports where the window stands as soon as the page is there, to the address the app answers", () => {
    const page = run();
    expect(query(page.reports[page.reports.length - 1])).toBe("/__help/state?back=0&forward=0");
  });

  it("asks the Navigation API where the web view has one", () => {
    const navigation = { canGoBack: false, canGoForward: false, listeners: [] as Listener[], addEventListener(_type: string, listener: Listener) { this.listeners.push(listener); } };
    const page = run({ navigation });
    navigation.canGoBack = true;
    navigation.listeners.forEach((listener) => listener({}));
    expect(query(page.reports[page.reports.length - 1])).toBe("/__help/state?back=1&forward=0");
    navigation.canGoBack = false;
    navigation.canGoForward = true;
    navigation.listeners.forEach((listener) => listener({}));
    expect(query(page.reports[page.reports.length - 1])).toBe("/__help/state?back=0&forward=1");
  });

  it("counts the pages itself where it has not: a new page gives a page before it, going back gives one after", () => {
    const page = run();
    page.history.pushState(null, "", "/guide/window");
    expect(query(page.reports[page.reports.length - 1])).toBe("/__help/state?back=1&forward=0");
    page.history.pushState(null, "", "/guide/analyze");
    page.fire("popstate", { state: page.history.state });
    page.fire("popstate", { state: { __helpIndex: 1 } });
    expect(query(page.reports[page.reports.length - 1])).toBe("/__help/state?back=1&forward=1");
    page.fire("popstate", { state: { __helpIndex: 0 } });
    expect(query(page.reports[page.reports.length - 1])).toBe("/__help/state?back=0&forward=1");
  });

  it("goes on counting in a page that was loaded after another one", () => {
    const page = run({ storage: { "siderea-help-position": JSON.stringify({ index: 2, last: 2 }) } });
    expect(query(page.reports[page.reports.length - 1])).toBe("/__help/state?back=1&forward=0");
  });
});

describe("the help bridge gives the help window its keys", () => {
  const key = (name: string, extra: Record<string, unknown> = {}): Record<string, unknown> => ({ key: name, altKey: false, ctrlKey: false, metaKey: false, shiftKey: false, preventDefault() {}, ...extra });

  it("goes back and forward with Alt and the arrows on Windows and Linux", () => {
    const page = run();
    page.fire("keydown", key("ArrowLeft", { altKey: true }));
    page.fire("keydown", key("ArrowRight", { altKey: true }));
    expect(page.calls).toEqual(["back", "forward"]);
  });

  it("leaves those keys to the menu on the Mac, which would otherwise run each one twice", () => {
    const page = run({ mac: true });
    page.fire("keydown", key("ArrowLeft", { altKey: true }));
    page.fire("keydown", key("f", { metaKey: true }));
    expect(page.calls).toEqual([]);
    expect(page.clicked).toEqual([]);
  });

  it("finds with Ctrl+F on Windows and Linux, by opening the search of the docs", () => {
    const page = run({ search: true });
    page.fire("keydown", key("f", { ctrlKey: true }));
    expect(page.clicked).toEqual(["search"]);
  });

  it("does not take the arrows with another modifier, or Alt+Left in a page that has no history keys to give", () => {
    const page = run();
    page.fire("keydown", key("ArrowLeft", { altKey: true, shiftKey: true }));
    page.fire("keydown", key("ArrowLeft"));
    expect(page.calls).toEqual([]);
  });

  it("offers Find to the app: it opens the search, or types the key of the search when the button is missing", () => {
    const withButton = run({ search: true });
    (withButton.window.__helpFind as () => void)();
    expect(withButton.clicked).toEqual(["search"]);
    expect(withButton.keys).toEqual([]);

    const without = run({ mac: true });
    (without.window.__helpFind as () => void)();
    expect(without.keys).toMatchObject([{ type: "keydown", key: "k", metaKey: true, ctrlKey: false }]);
  });
});
