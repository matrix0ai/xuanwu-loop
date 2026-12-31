/** RFC 0016: the terminal tab is permanent; file and diff tabs open and close. */
export interface ViewTab {
  kind: "file" | "diff";
  /** Project-relative POSIX path. */
  path: string;
}

export const TERMINAL_TAB = "terminal";

export interface TabState {
  tabs: ViewTab[];
  active: string;
}

export const initialTabs: TabState = { tabs: [], active: TERMINAL_TAB };

export const tabId = (tab: ViewTab) => `${tab.kind}:${tab.path}`;

export function openTab(state: TabState, tab: ViewTab): TabState {
  const id = tabId(tab);
  const tabs = state.tabs.some((t) => tabId(t) === id) ? state.tabs : [...state.tabs, tab];
  return { tabs, active: id };
}

export function closeTab(state: TabState, id: string): TabState {
  const index = state.tabs.findIndex((t) => tabId(t) === id);
  if (index < 0) return state;
  const tabs = state.tabs.filter((_, i) => i !== index);
  if (state.active !== id) return { tabs, active: state.active };
  const next = tabs[Math.min(index, tabs.length - 1)];
  return { tabs, active: next ? tabId(next) : TERMINAL_TAB };
}

/** Path of a `git status --porcelain` line; a rename shows the new name. */
export function porcelainPath(line: string): string {
  const path = line.slice(3);
  const arrow = path.indexOf(" -> ");
  return arrow < 0 ? path : path.slice(arrow + 4);
}
