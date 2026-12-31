/**
 * RFC 0011：解析 textarea 中未闭合的 `@query`（从光标前最后一个 `@` 起至光标，中间无空白则视为补全上下文）。
 */
export function getAtCompletionContext(
  text: string,
  cursor: number
): { from: number; query: string } | null {
  if (cursor < 0 || cursor > text.length) return null;
  const before = text.slice(0, cursor);
  const at = before.lastIndexOf("@");
  if (at === -1) return null;
  const afterAt = before.slice(at + 1);
  if (/\s/.test(afterAt)) return null;
  return { from: at, query: afterAt };
}
