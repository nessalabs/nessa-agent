const rule = /^\s*(?:[-*+]\s+)?\*\*([A-Z][A-Z0-9]*-\d+)\*\*((?:\s*\[\w+\])*):\s*.+$/
const declaration = /^\s*(Required scenarios|Model rules)\s*:\s*(.*?)\s*$/i
const fence = /^ {0,3}(`{3,}|~{3,})(.*)$/
const names = {
  "required scenarios": /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/,
  "model rules": /^[a-z0-9]+(?:-[a-z0-9]+)*#[A-Za-z][A-Za-z0-9_]*$/,
}

export function parseFeatureRules(text) {
  const rules = []
  const modelPages = new Set()
  let fenced
  let current = null

  for (const line of text.split(/\r?\n/)) {
    const [, marker, rest] = line.match(fence) ?? []
    if (fenced !== undefined) {
      if (marker?.startsWith(fenced) && rest.trim() === "") fenced = undefined
      continue
    }
    if (marker !== undefined) {
      fenced = marker
      current = null
      continue
    }
    const ruleMatch = line.match(rule)
    if (ruleMatch) {
      const id = ruleMatch[1]
      const tags = ruleMatch[2] ?? ""
      const prefix = id.split("-")[0]
      let kind = "test"
      if (tags.includes("[model]")) kind = "model"
      else if (tags.includes("[provable]")) kind = "provable"
      else if (tags.includes("[property]")) kind = "property"
      current = { id, prefix, kind, modelPages: [], requiredScenarios: [] }
      rules.push(current)
      continue
    }
    const declMatch = line.match(declaration)
    if (declMatch) {
      const declKind = declMatch[1].toLowerCase()
      if (declKind === "model rules") {
        for (const raw of declMatch[2].split(",")) {
          const page = raw.trim().split("#")[0].trim()
          if (!page) continue
          modelPages.add(page)
          if (current) current.modelPages.push(page)
        }
      } else if (declKind === "required scenarios" && current) {
        for (const raw of declMatch[2].split(",")) {
          const slug = raw.trim()
          if (slug) current.requiredScenarios.push(slug)
        }
      }
      continue
    }
    if (line.trim() !== "") current = null
  }

  return {
    rules,
    prefixes: [...new Set(rules.map((entry) => entry.prefix))].sort(),
    modelPages: [...modelPages].sort(),
  }
}

export function featureRuleFailures(files) {
  const failures = []
  const owners = new Map()
  for (const [file, text] of files) {
    let fenced
    let open
    for (const [index, line] of text.split(/\r?\n/).entries()) {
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
