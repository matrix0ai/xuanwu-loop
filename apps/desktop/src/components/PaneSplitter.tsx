import { PANES, type Side } from "../lib/paneWidth";

/** Drag, arrow keys or double click (reset) to size a side pane. */
export function PaneSplitter({
  side,
  width,
  onResize,
}: {
  side: Side;
  width: number;
  onResize: (width: number) => void;
}) {
  // Dragging right grows the left pane and shrinks the right one.
  const sign = side === "left" ? 1 : -1;

  return (
    <div
      className="pane-splitter"
      role="separator"
      aria-orientation="vertical"
      aria-label={`Resize ${side} pane`}
      aria-valuenow={width}
      aria-valuemin={PANES[side].min}
      aria-valuemax={PANES[side].max}
      tabIndex={0}
      onPointerDown={(e) => {
        e.preventDefault();
        e.currentTarget.setPointerCapture(e.pointerId);
      }}
      onPointerMove={(e) => {
        if (!e.currentTarget.hasPointerCapture(e.pointerId)) return;
        onResize(side === "left" ? e.clientX : window.innerWidth - e.clientX);
      }}
      onKeyDown={(e) => {
        if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
        e.preventDefault();
        onResize(width + sign * (e.key === "ArrowRight" ? 16 : -16));
      }}
      onDoubleClick={() => onResize(PANES[side].initial)}
    />
  );
}
