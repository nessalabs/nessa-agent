import ts from "typescript"

const definitionsName = "$defs"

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
    ts.forEachChild(node, visit)
  }
  visit(tree)
  return edits
}
