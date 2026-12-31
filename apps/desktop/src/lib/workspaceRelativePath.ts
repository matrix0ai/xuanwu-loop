/**
 * 将后端返回的绝对路径转为工作区根下的 POSIX 相对路径（供 RFC 0011 activeFile / `@` 插入）。
 */
export function toWorkspaceRelativePath(
  workspaceRoot: string,
  absolutePath: string
): string | null {
  const norm = (p: string) => p.replace(/\\/g, "/").replace(/\/+$/, "");
  const root = norm(workspaceRoot);
  const abs = norm(absolutePath);
  const prefix = `${root}/`;
  if (abs === root) return "";
  if (!abs.startsWith(prefix)) return null;
  return abs.slice(prefix.length);
}
