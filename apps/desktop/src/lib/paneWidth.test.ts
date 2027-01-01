import { describe, expect, it } from "vitest";
import { clampPane } from "./paneWidth";

describe("clampPane", () => {
  it("keeps a pane within its limits", () => {
    expect(clampPane("left", 20)).toBe(180);
    expect(clampPane("left", 300.4)).toBe(300);
    expect(clampPane("right", 9000)).toBe(640);
  });
});
