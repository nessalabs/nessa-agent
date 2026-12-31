const head = /[ \t]*:{2,3}[A-Za-z]\w*(?:-\w+)+\{/y
const attribute =
  /\s*([A-Za-z][\w-]*)\s*=\s*(?:"((?:[^"\\]|\\.)*)"|'((?:[^'\\]|\\.)*)'|([^\s"'{}]+))/y
const end = /\s*\}/y
const codeIndent = /^(?: {4}| {0,3}\t)/
const unfinished = /^ {0,3}:{2,3}(?:[A-Za-z][\w-]*(?:\{.*)?)?$/
const fence = /^(?:[\s>]|[-*+]\s|\d{1,9}[.)]\s)*(`{3,}|~{3,})(.*)$/

type Attributes = ReadonlyMap<string, string>

export interface UnmarkedAnswer {
  readonly text: string
  readonly notes: readonly string[]
}

function markersIn(line: string): readonly Attributes[] | undefined {
  if (codeIndent.test(line)) return undefined
  const markers: Attributes[] = []
  let at = 0
  const next = (form: RegExp) => {
    form.lastIndex = at
    const found = form.exec(line)
    if (found) at = form.lastIndex
    return found
  }
  while (line.slice(at).trim()) {
    if (!next(head)) return undefined
    const attributes = new Map<string, string>()
    for (let pair = next(attribute); pair; pair = next(attribute)) {
      const [, name = "", double, single, bare] = pair
      const quoted = double ?? single
      attributes.set(name, quoted?.replaceAll(/\\(.)/g, "$1") ?? bare ?? "")
    }
    if (!next(end)) return undefined
    markers.push(attributes)
  }
  return markers.length ? markers : undefined
}

export function unmarked(text: string, writing: boolean): UnmarkedAnswer {
  if (!text.includes("::")) return { text, notes: [] }
  const notes: string[] = []
  const lines = text.split("\n")
  let open: string | undefined
  const kept = lines.filter((ended, index) => {
    const line = ended.endsWith("\r") ? ended.slice(0, -1) : ended
    const [, mark, after = ""] = fence.exec(line) ?? []
    if (mark && open === undefined && !(mark.startsWith("`") && after.includes("`"))) {
      open = mark
      return true
    }
    if (mark && open !== undefined && mark.startsWith(open) && !after.trim()) {
      open = undefined
      return true
    }
    if (open !== undefined || !line.includes("::")) return true
    const markers = markersIn(line)
    if (!markers) return !(writing && index === lines.length - 1 && unfinished.test(line))
    if (markers.some((each) => each.has("body") || each.has("label"))) return true
    for (const each of markers) {
      const words = each.get("title")?.trim()
      if (words) notes.push(words)
    }
    return false
  })
  return { text: kept.length === lines.length ? text : kept.join("\n"), notes }
}

export const withoutMarkers = (text: string, writing: boolean): string =>
  unmarked(text, writing).text

export function endsInWords(
  parts: readonly { readonly kind: string; readonly text: string }[] = [],
): boolean {
  let words = ""
  for (const { kind, text } of [...parts].reverse()) {
    if (kind !== "text") break
    words = text + words
  }
  return withoutMarkers(words, true).trim() !== ""
}
