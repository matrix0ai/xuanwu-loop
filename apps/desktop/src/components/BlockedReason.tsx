import { useState } from "react";

/** Why a task stopped: four lines, more on request. */
export function BlockedReason({ text }: { text: string }) {
  const [open, setOpen] = useState(false);
  const long = text.length > 160;
  return (
    <>
      <p className={`task-blocked${long && !open ? " clamped" : ""}`}>{text}</p>
      {long ? (
        <button type="button" className="task-more" aria-expanded={open} onClick={() => setOpen(!open)}>
          {open ? "Show less" : "Show more"}
        </button>
      ) : null}
    </>
  );
}
