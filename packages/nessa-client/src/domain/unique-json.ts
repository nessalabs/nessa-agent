/**
 * Parse JSON from outside, refusing it when any object repeats a key.
 * `JSON.parse` keeps the last copy of a repeated key, so an answer with two
 * `error` fields would be read as whichever came last; such an answer is
 * ambiguous and means nothing. Answers `undefined` for that or for text that
 * is not JSON.
 */
export function parseUniqueJson(text: string): unknown {
  if (repeatsAKey(text)) return undefined
  try {
    return JSON.parse(text) as unknown
  } catch {
    return undefined
  }
}

function repeatsAKey(text: string): boolean {
  const open: Array<Set<string> | undefined> = []
  let expectKey = false
  for (let at = 0; at < text.length; at += 1) {
    const char = text[at]
    if (char === '"') {
      let end = at + 1
      while (end < text.length && text[end] !== '"') end += text[end] === "\\" ? 2 : 1
      const keys = open.at(-1)
      if (expectKey && keys) {
        let key: string
        try {
          key = JSON.parse(text.slice(at, end + 1)) as string
        } catch {
          return false
        }
        if (keys.has(key)) return true
        keys.add(key)
        expectKey = false
      }
      at = end
    } else if (char === "{") {
      open.push(new Set())
      expectKey = true
    } else if (char === "[") {
      open.push(undefined)
      expectKey = false
    } else if (char === "}" || char === "]") {
      open.pop()
      expectKey = false
    } else if (char === ",") {
      expectKey = open.at(-1) !== undefined
    } else if (char === ":") {
      expectKey = false
    }
  }
  return false
}
