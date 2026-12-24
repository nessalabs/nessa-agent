const rule = /^\s*(?:[-*+]\s+)?\*\*([A-Z][A-Z0-9]*-\d+)\*\*(?:\s*\[\w+\])*:\s*.+$/
const declaration = /^\s*(Required scenarios|Model rules)\s*:\s*(.*?)\s*$/i
const fence = /^ {0,3}(`{3,}|~{3,})(.*)$/
const names = {
  "required scenarios": /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/,
  "model rules": /^[a-z0-9]+(?:-[a-z0-9]+)*#[A-Za-z][A-Za-z0-9_]*$/,
}

export function featureRuleFailures(files) {
  const failures = []
  const owners = new Map()
  for (const [file, text] of files) {
    let fenced
    let open
    for (const [index, line] of text.split("\n").entries()) {
      const place = `${file}:${index + 1}`
      const [, marker, rest] = line.match(fence) ?? []
      if (fenced !== undefined) {
        if (marker?.startsWith(fenced) && rest.trim() === "") fenced = undefined
        continue
      }
      if (marker !== undefined) {
        fenced = marker
        open = undefined
        continue
      }
      const [, id] = line.match(rule) ?? []
      const [, declared, list] = line.match(declaration) ?? []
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
        const listed = list.split(",").map((name) => name.trim())
        if (
          new Set(listed).size !== listed.length ||
          !listed.every((name) => names[kind].test(name))
        )
          failures.push(`${place}: "${declared}:" must list distinct, well-formed names`)
      } else if (line.trim() !== "") open = undefined
    }
  }
  return failures
}
