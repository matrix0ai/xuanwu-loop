import { useState } from "react";

export const PANES = {
  left: { initial: 260, min: 180, max: 480 },
  right: { initial: 320, min: 260, max: 640 },
} as const;

export type Side = keyof typeof PANES;

export function clampPane(side: Side, width: number): number {
  const { min, max } = PANES[side];
  return Math.round(Math.min(max, Math.max(min, width)));
}

const storageKey = (side: Side) => `xuanwu.pane.${side}`;

/** Width of a side pane, kept across launches. */
export function usePaneWidth(side: Side) {
  const [width, setWidth] = useState(() =>
    clampPane(side, Number(localStorage.getItem(storageKey(side))) || PANES[side].initial)
  );
  const set = (next: number) => {
    const clamped = clampPane(side, next);
    localStorage.setItem(storageKey(side), String(clamped));
    setWidth(clamped);
  };
  return [width, set] as const;
}
