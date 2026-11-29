/** 与 Rust `sources::shared::author_from_title` 同一口径(后端已归一,此处仅兜底旧数据):
 *  可跳过前置 `(C99)` 类括号组;取开头 `[作者 (别名)]` / `【作者】` 中括号前的部分。 */
const AUTHOR_RE = /^\s*(?:[(（][^)）]*[)）]\s*)*(?:\[([^\]]*)\]|【([^】]*)】)/

/** 剥离作者名末尾的 `(...)` / `（...）` 别名(与 Rust `normalize_author` 同口径)。 */
function stripTrailingAlias(part: string): string {
  let s = part.trim()
  while (s.endsWith(')') || s.endsWith('）')) {
    let depth = 0
    let open = -1
    for (let i = s.length - 1; i >= 0; i -= 1) {
      const ch = s[i]
      if (ch === ')' || ch === '）') {
        depth += 1
      } else if (ch === '(' || ch === '（') {
        if (depth === 0) break
        depth -= 1
        if (depth === 0) {
          open = i
          break
        }
      }
    }
    if (open < 0) break
    const head = s.slice(0, open).trimEnd()
    // 整个名字就是括号内容时保留原样
    if (!head) break
    s = head
  }
  return s
}

/** `xxx (yyy)` / `xxx（yyy）` → `xxx`;多作者以 `, ` 连接时逐个处理。 */
export function normalizeAuthorName(name: string): string {
  return name
    .split(', ')
    .map(stripTrailingAlias)
    .filter(Boolean)
    .join(', ')
}

export function extractAuthorFromTitle(title: string): string | null {
  const m = title.match(AUTHOR_RE)
  const inner = m?.[1] ?? m?.[2]
  const name = normalizeAuthorName(inner?.split(/[(（]/)[0]?.trim() ?? '')
  return name || null
}
