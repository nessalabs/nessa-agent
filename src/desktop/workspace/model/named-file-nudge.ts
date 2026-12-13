const PREFIX = "nudge-"
const START = "[Unshown files] Your turn wrote or named "
const END = " but did not show them."
const MOST = 4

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

export function nudgeList(names: readonly string[]): string {
  if (names.length <= 1) return names[0] ?? ""
  return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`
}
