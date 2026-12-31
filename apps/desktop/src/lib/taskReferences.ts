/**
 * RFC 0011 Phase B：从草稿/备注中抽取 `@workspace/relative/path` 为 `references[]`。
 * 规则：按 `@` 起至空白为止的 token；去掉前导 `./`；拒绝含 `..` 的片段；去重保序。
 */
const AT_TOKEN_RE = /@([^\s@]+)/g;

export function extractAtReferences(text: string): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  let m: RegExpExecArray | null;
  const re = new RegExp(AT_TOKEN_RE.source, AT_TOKEN_RE.flags);
  while ((m = re.exec(text)) !== null) {
    const raw = m[1].replace(/^\.\//, "").trim();
    if (!raw || raw.split("/").includes("..")) continue;
    if (seen.has(raw)) continue;
    seen.add(raw);
    out.push(raw);
  }
  return out;
}

/** 从标题+备注同步结构化引用（编辑任务卡片时与 notes 内 `@` 一致）。 */
export function referencesFromTaskParts(title: string, notes: string | undefined): string[] {
  return extractAtReferences(`${title}\n${notes ?? ""}`);
}
