import { describe, expect, it } from "vitest";
import { toWorkspaceRelativePath } from "./workspaceRelativePath";

describe("toWorkspaceRelativePath", () => {
  it("returns posix relative segment", () => {
    expect(
      toWorkspaceRelativePath("/Volumes/proj", "/Volumes/proj/apps/x.ts")
    ).toBe("apps/x.ts");
  });

  it("handles backslashes in absolute path", () => {
    expect(
      toWorkspaceRelativePath("C:/proj", "C:\\proj\\a\\b.txt")
    ).toBe("a/b.txt");
  });

  it("returns null when path escapes workspace", () => {
    expect(toWorkspaceRelativePath("/a", "/b/c")).toBeNull();
  });
});
