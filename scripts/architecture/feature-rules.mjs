const rule = /^\s*(?:[-*+]\s+)?\*\*([A-Z][A-Z0-9]*-\d+)\*\*(?:\s*\[\w+\])*:\s*\S/
const declaration = /^\s*(Required scenarios|Model rules)\s*:/i
const fence = /^ {0,3}(`{3,}|~{3,})/

export function featureRuleFailures(files) {
  const failures = []
  const owners = new Map()
  for (const [file, text] of files) {
    let fenced = false
    let open
    for (const [index, line] of text.split("\n").entries()) {
      const place = `${file}:${index + 1}`
      if (fence.test(line)) {
        fenced = !fenced
        open = undefined
        continue
      }
      if (fenced) continue
      const [, id] = line.match(rule) ?? []
      const [, declared] = line.match(declaration) ?? []
      if (id !== undefined) {
        if (owners.has(id)) failures.push(`${place}: ${owners.get(id)} already has ${id}`)
        owners.set(id, place)
        open = new Set()
      } else if (declared !== undefined) {
        const kind = declared.toLowerCase()
        if (!open || open.has(kind))
          failures.push(
            `${place}: "${declared}:" must follow its rule, and the rule must be one line`,
          )
        open?.add(kind)
      } else if (line.trim() !== "") open = undefined
    }
  }
  return failures
}
