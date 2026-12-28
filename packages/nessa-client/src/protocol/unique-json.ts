export function hasUniqueObjectKeys(raw: string): boolean {
  const objects: (Set<string> | null)[] = []
  for (let index = 0; index < raw.length; index++) {
    const character = raw[index]
    if (character === "{") objects.push(new Set())
    else if (character === "[") objects.push(null)
    else if (character === "}" || character === "]") objects.pop()
    else if (character === '"') {
      const start = index
      index++
      while (index < raw.length && raw[index] !== '"') {
        if (raw[index] === "\\") index++
        index++
      }
      let following = index + 1
      while (/^[\t\n\r ]$/.test(raw[following] ?? "")) following++
      const keys = objects.at(-1)
      if (keys && raw[following] === ":") {
        const key: string = JSON.parse(raw.slice(start, index + 1))
        if (keys.has(key)) return false
        keys.add(key)
      }
    }
  }
  return true
}
