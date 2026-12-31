import { describe, expect, it } from "vitest";
import { closeTab, initialTabs, openTab, porcelainPath, TERMINAL_TAB } from "./mainTabs";

describe("main tabs", () => {
  const file = { kind: "file", path: "a.ts" } as const;
  const diff = { kind: "diff", path: "a.ts" } as const;

  it("opens once and focuses an open tab", () => {
    const state = openTab(openTab(openTab(initialTabs, file), diff), file);
    expect(state.tabs).toHaveLength(2);
    expect(state.active).toBe("file:a.ts");
  });

  it("falls back to a neighbour, then the terminal", () => {
    let state = openTab(openTab(initialTabs, file), diff);
    state = closeTab(state, "diff:a.ts");
    expect(state.active).toBe("file:a.ts");
    state = closeTab(state, "file:a.ts");
    expect(state).toEqual({ tabs: [], active: TERMINAL_TAB });
  });

  it("cannot close the terminal", () => {
    expect(closeTab(initialTabs, TERMINAL_TAB)).toBe(initialTabs);
  });

  it("reads porcelain paths", () => {
    expect(porcelainPath(" M src/a.ts")).toBe("src/a.ts");
    expect(porcelainPath("R  old.ts -> new.ts")).toBe("new.ts");
  });
});
