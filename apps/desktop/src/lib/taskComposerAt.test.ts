import { describe, expect, it } from "vitest";
import { getAtCompletionContext } from "./taskComposerAt";

describe("getAtCompletionContext", () => {
  it("returns null when no @", () => {
    expect(getAtCompletionContext("hello", 5)).toBeNull();
  });

  it("captures query after @", () => {
    const s = "foo @src/";
    expect(getAtCompletionContext(s, s.length)).toEqual({ from: 4, query: "src/" });
  });

  it("returns null if @ token closed by space before cursor", () => {
    expect(getAtCompletionContext("foo @bar baz", 11)).toBeNull();
  });

  it("handles cursor at end of partial query", () => {
    expect(getAtCompletionContext("x @apps", 7)).toEqual({ from: 2, query: "apps" });
  });
});
