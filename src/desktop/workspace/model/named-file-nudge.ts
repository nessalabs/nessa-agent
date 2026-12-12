/**
 * The named-file nudge: the one Nessa turn the gateway queues when a turn's
 * reply named a file in the chat's folder without showing it
 * (`crates/nessa-protocol/src/conversation/nudge.rs`). The agent reads the
 * whole input; the window shows one quiet line, "Asked to show report.md".
 *
 * Its id is `nudge-{settled execution}` and its first line lists the names in
 * code spans. Both are a contract both sides test against the same cases
 * (`crates/nessa-conversation/tests/fixtures/named-file-nudge.json`).
 */

const PREFIX = "nudge-"
const START = "[Named files] Your reply names "
const END = " but did not show them."
const MOST = 4

/** The names a nudge asks about; `null` for any other input. */
export function nudgeNames(executionId: string, text: string): readonly string[] | null {
  if (!executionId.startsWith(PREFIX) || executionId.length === PREFIX.length) return null
  const first = text.split("\n", 1)[0] ?? ""
  if (!first.startsWith(START) || !first.endsWith(END)) return null
  const listed = first.slice(START.length, first.length - END.length)
  if (!listed.startsWith("`") || !listed.endsWith("`") || listed.length < 3) return null
  const names = listed.slice(1, -1).split("`, `")
  if (names.length > MOST) return null
  if (names.some((name) => name.trim() === "" || /[`\r\n]/.test(name))) return null
  return names
}

/** What the line says: "report.md", "a.md and b.md", "a.md, b.md and c.md". */
export function nudgeList(names: readonly string[]): string {
  if (names.length <= 1) return names[0] ?? ""
  return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`
}
