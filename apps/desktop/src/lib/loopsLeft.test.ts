import { describe, expect, it } from "vitest";
import { loopsLeft, maxLoopsFor } from "./loopsLeft";

describe("loop countdown", () => {
  it("counts down as runs start and finish", () => {
    expect(loopsLeft({ status: "queued", maxLoops: 3 })).toBe(3);
    expect(loopsLeft({ status: "running", maxLoops: 3, loopsUsed: 1 })).toBe(3);
    expect(loopsLeft({ status: "queued", maxLoops: 3, loopsUsed: 1 })).toBe(2);
    expect(loopsLeft({ status: "done", maxLoops: 3, loopsUsed: 3 })).toBe(0);
  });

  it("has no number for a schedule without a limit", () => {
    expect(loopsLeft({ status: "queued", every: "1h", loopsUsed: 4 })).toBeUndefined();
  });

  it("turns an edited count back into maxLoops", () => {
    const task = { status: "running", maxLoops: 40, loopsUsed: 5 };
    expect(loopsLeft({ ...task, maxLoops: maxLoopsFor(task, 2) })).toBe(2);
  });
});
