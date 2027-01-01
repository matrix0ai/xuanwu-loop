import { describe, expect, it } from "vitest";
import { normalizeTheme } from "./theme";

describe("normalizeTheme", () => {
  it("defaults to xuanwu", () => {
    expect(normalizeTheme(undefined)).toBe("xuanwu");
    expect(normalizeTheme("solarized")).toBe("xuanwu");
    expect(normalizeTheme("midnight")).toBe("midnight");
  });
});
