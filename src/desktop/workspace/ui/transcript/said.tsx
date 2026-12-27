import { bidiControls } from "./bidi-controls.mjs"

export type Said = readonly (string | { readonly name: string; readonly target?: true })[]

export const named = (name: string) => ({ name })

const isBidi = (char: string): boolean => bidiControls.test(char)

export const shownName = (name: string): string =>
  [...name].map((char) => (isBidi(char) ? "\uFFFD" : char)).join("")

const unicodeEscape = (char: string): string => {
  const code = char.codePointAt(0) ?? 0
  return `\\u${code.toString(16).padStart(4, "0")}`
}

export function shownJson(json: string): string {
  let out = ""
  let inString = false
  let escaped = false
  for (const char of json) {
    if (inString) {
      if (escaped) {
        escaped = false
        out += char
        continue
      }
      if (char === "\\") {
        escaped = true
        out += char
        continue
      }
      if (char === '"') {
        inString = false
        out += char
        continue
      }
      out += isBidi(char) ? unicodeEscape(char) : char
      continue
    }
    if (char === '"') {
      inString = true
      out += char
      continue
    }
    out += isBidi(char) ? "\uFFFD" : char
  }
  return out
}

const isJsonArgument = (text: string): boolean => {
  try {
    const value = JSON.parse(text) as unknown
    return value !== null && typeof value === "object"
  } catch {
    return false
  }
}

export function shownCommand(command: string): string {
  const space = command.indexOf(" ")
  if (space > 0) {
    const name = command.slice(0, space)
    const rest = command.slice(space + 1)
    if (isJsonArgument(rest)) return `${shownName(name)} ${shownJson(rest)}`
  }
  return [...command].map((char) => (isBidi(char) ? unicodeEscape(char) : char)).join("")
}

export function naming(text: string, names: readonly string[]): Said {
  const sought = names.filter((name) => name.length > 0)
  if (sought.length === 0 || text.length === 0) return [text]
  const parts: (string | { readonly name: string })[] = []
  let cursor = 0
  while (cursor < text.length) {
    let match: { readonly name: string; readonly at: number } | undefined
    for (const name of sought) {
      const at = text.indexOf(name, cursor)
      if (at === -1) continue
      if (
        match === undefined ||
        at < match.at ||
        (at === match.at && name.length > match.name.length)
      )
        match = { name, at }
    }
    if (match === undefined) {
      parts.push(text.slice(cursor))
      break
    }
    if (match.at > cursor) parts.push(text.slice(cursor, match.at))
    parts.push(named(match.name))
    cursor = match.at + match.name.length
  }
  return parts
}

export function Saying({ said }: { said: Said }) {
  return (
    <>
      {said.map((part, index) =>
        typeof part === "string" ? (
          part
        ) : (
          <bdi key={index} data-target={part.target || undefined}>
            {shownName(part.name)}
          </bdi>
        ),
      )}
    </>
  )
}

export function spoken(said: Said): string {
  return said
    .map((part) =>
      typeof part === "string" ? part : `\u2068${shownName(part.name)}\u2069`,
    )
    .join("")
}
