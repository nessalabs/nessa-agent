import ts from "typescript"

const definitionsName = "$defs"

function prefixTargets(methods, texts) {
  const names = [...methods.keys()]
  const covers = (key, name) => (key.endsWith(".") ? name.startsWith(key) : name === key)
  const keys = [...texts].filter((text) => names.some((name) => covers(text, name)))
  const owned = new Map(keys.map((key) => [key, []]))
  for (const name of names) {
    const [longest] = keys
      .filter((key) => covers(key, name))
      .sort((one, other) => other.length - one.length)
    if (longest !== undefined) owned.get(longest).push(methods.get(name).target)
  }
  const targets = [...methods.values()].map(({ target }) => target)
  return new Map(
    [...owned]
      .filter(([key, found]) => key.endsWith(".") && found.length)
      .map(([key, found]) => {
        const start = found[0].slice(0, found[0].indexOf(".") + 1)
        const whole = targets.every(
          (target) => target.startsWith(start) === found.includes(target),
        )
        return [key, whole ? [start] : [...new Set(found)]]
      }),
  )
}

export function schemaReadEdits(file, source, plan) {
  const tree = ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true)
  const bound = new Map()
  const edits = []
  const targetOf = (map, name) => map?.get(name)?.target ?? name
  const edit = (node, from, to, quoted) => {
    if (from === to) return
    edits.push({
      file,
      start: node.getStart(tree) + (quoted ? 1 : 0),
      end: node.getEnd() - (quoted ? 1 : 0),
      from,
      to,
    })
  }
  const step = (place, name, node, quoted) => {
    if (name === definitionsName) return { at: "definitions" }
    if (!place) return name === "properties" ? { at: "fields" } : undefined
    if (place.at === "definitions") {
      edit(node, name, targetOf(plan.types, name), quoted)
      return { at: "node", type: name }
    }
    if (place.at === "fields") {
      const target = place.type
        ? targetOf(plan.fields.get(place.type), name)
        : (plan.everywhere.get(name) ?? name)
      edit(node, name, target, quoted)
      return { at: "node", type: place.type }
    }
    return name === "properties" ? { at: "fields", type: place.type } : place
  }
  const seen = new Map()
  const placeOf = (node) => {
    if (seen.has(node)) return seen.get(node)
    seen.set(node, undefined)
    let place
    if (ts.isParenthesizedExpression(node) || ts.isNonNullExpression(node))
      place = placeOf(node.expression)
    else if (ts.isIdentifier(node)) place = bound.get(node.text)
    else if (ts.isPropertyAccessExpression(node))
      place = step(placeOf(node.expression), node.name.text, node.name, false)
    else if (ts.isElementAccessExpression(node)) {
      const holder = placeOf(node.expression)
      const key = node.argumentExpression
      if (ts.isStringLiteral(key)) place = step(holder, key.text, key, true)
    }
    seen.set(node, place)
    return place
  }
  const texts = new Set()
  const collect = (node) => {
    if (ts.isStringLiteral(node)) texts.add(node.text)
    ts.forEachChild(node, collect)
  }
  collect(tree)
  const prefixes = prefixTargets(plan.methods, texts)
  const visit = (node) => {
    if (ts.isVariableDeclaration(node) && node.initializer) {
      const place = placeOf(node.initializer)
      if (place && ts.isIdentifier(node.name)) bound.set(node.name.text, place)
      if (place && ts.isObjectBindingPattern(node.name))
        for (const element of node.name.elements) {
          const key = element.propertyName ?? element.name
          if (!ts.isIdentifier(key) || !ts.isIdentifier(element.name)) continue
          const before = edits.length
          bound.set(element.name.text, step(place, key.text, key, false))
          if (!element.propertyName && edits.length > before)
            edits.at(-1).to += `: ${key.text}`
        }
    }
    placeOf(node)
    if (ts.isStringLiteral(node) && !seen.get(node.parent))
      edit(
        node,
        node.text,
        plan.everywhere.get(node.text) ?? targetOf(plan.types, node.text),
        true,
      )
    if (ts.isPropertyAssignment(node) && ts.isIdentifier(node.name))
      edit(node.name, node.name.text, targetOf(plan.types, node.name.text), false)
    if (ts.isStringLiteral(node) && prefixes.has(node.text))
      edit(node, node.text, prefixes.get(node.text).join('", "'), true)
    ts.forEachChild(node, visit)
  }
  visit(tree)
  return edits
}
