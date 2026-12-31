import { describe, expect, it } from "vitest";
import { extractAtReferences, referencesFromTaskParts } from "./taskReferences";

describe("extractAtReferences", () => {
  it("collects path tokens", () => {
    expect(extractAtReferences("see @src/a.ts and @b.rs")).toEqual(["src/a.ts", "b.rs"]);
  });

  it("dedupes and preserves order", () => {
    expect(extractAtReferences("@x @y @x")).toEqual(["x", "y"]);
  });

  it("rejects parent segments", () => {
    expect(extractAtReferences("@../../etc/passwd")).toEqual([]);
  });

  it("strips leading ./", () => {
    expect(extractAtReferences("@./apps/x")).toEqual(["apps/x"]);
  });
});

describe("referencesFromTaskParts", () => {
  it("scans title and notes", () => {
    expect(referencesFromTaskParts("fix @pkg/a", "see @pkg/b")).toEqual(["pkg/a", "pkg/b"]);
  });
});
