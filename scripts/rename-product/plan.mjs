const own = (object, key) => (Object.hasOwn(object, key) ? object[key] : undefined)

function presentName(kind, original, target, present, earlier) {
  const candidates = [...new Set([original, ...earlier, target])]
  const found = candidates.filter((name) => present.has(name))
  if (found.length > 1)
    throw new Error(`${kind} ${original} has two names in the contract: ${found}`)
  return found[0]
}

function renames(kind, targets, earlierTargets, present, required) {
  const result = new Map()
  const origins = new Map()
  for (const [original, target] of Object.entries(targets)) {
    const earlier = earlierTargets.map((table) => own(table, original) ?? original)
    const name = presentName(kind, original, target, present, earlier)
    if (name === undefined) {
      if (required) throw new Error(`${kind} ${original} is not in the contract`)
      continue
    }
    if (origins.has(name))
      throw new Error(`${kind} ${name} could be ${origins.get(name)} or ${original}`)
    origins.set(name, original)
    result.set(name, { original, target })
  }
  return result
}

const nameOf = (rows) =>
  Object.fromEntries(Object.entries(rows).map(([key, { name }]) => [key, name]))

export function propertiesOf(definition, names = new Set()) {
  if (Array.isArray(definition)) for (const part of definition) propertiesOf(part, names)
  else if (definition && typeof definition === "object")
    for (const [key, part] of Object.entries(definition)) {
      if (key === "properties") for (const name of Object.keys(part)) names.add(name)
      propertiesOf(part, names)
    }
  return names
}

export function valuesOf(definition, field) {
  const found = new Set()
  const visit = (node, at) => {
    if (Array.isArray(node)) for (const part of node) visit(part, at)
    else if (node && typeof node === "object")
      for (const [key, part] of Object.entries(node))
        if (key === "properties")
          for (const [name, inner] of Object.entries(part)) visit(inner, name)
        else if (key === "enum" && at === field)
          for (const value of part) found.add(value)
        else if (key === "const" && at === field) found.add(part)
        else visit(part, at)
  }
  visit(definition, undefined)
  return found
}

function planMethods(table, earlier, contract) {
  const targets = { ...nameOf(table.methods), ...nameOf(table.comingMethods ?? {}) }
  const present = new Set(Object.keys(contract.manifest.methods))
  const methods = renames(
    "method",
    targets,
    earlier.map((old) => ({
      ...nameOf(old.methods),
      ...nameOf(old.comingMethods ?? {}),
    })),
    present,
    false,
  )
  for (const name of present)
    if (!methods.has(name)) throw new Error(`method ${name} is not in the table`)
  return methods
}

function planEvents(table, earlier, contract) {
  const present = new Set(Object.keys(contract.manifest.events))
  const events = renames(
    "event",
    nameOf(table.events),
    earlier.map((old) => nameOf(old.events)),
    present,
    false,
  )
  for (const name of present)
    if (!events.has(name)) throw new Error(`event ${name} is not in the table`)
  return events
}

function uniformFields(definitions, fields) {
  const targets = new Map()
  for (const [type, definition] of Object.entries(definitions))
    for (const name of propertiesOf(definition)) {
      const target = fields.get(type)?.get(name)?.target ?? name
      targets.set(name, (targets.get(name) ?? new Set()).add(target))
    }
  return new Map(
    [...targets].flatMap(([name, found]) =>
      found.size === 1 && !found.has(name) ? [[name, [...found][0]]] : [],
    ),
  )
}

export function planRename({ table, earlier = [], contract }) {
  const methods = planMethods(table, earlier, contract)
  const events = planEvents(table, earlier, contract)
  const definitions = contract.schema.$defs
  const types = renames(
    "type",
    table.types,
    earlier.map((old) => old.types),
    new Set(Object.keys(definitions)),
    false,
  )
  const typeNow = new Map([...types].map(([now, { original }]) => [original, now]))
  const definitionOf = (original) => {
    const now = typeNow.get(original) ?? original
    return [now, own(definitions, now)]
  }
  const fields = new Map()
  for (const [original, targets] of Object.entries(table.fields)) {
    const [now, definition] = definitionOf(original)
    if (!definition) continue
    fields.set(
      now,
      renames(
        `field of ${original}:`,
        targets,
        earlier.map((old) => own(old.fields, original) ?? {}),
        propertiesOf(definition),
        false,
      ),
    )
  }
  const values = new Map()
  for (const section of ["values", "errors"])
    for (const [place, targets] of Object.entries(table[section])) {
      const [original, field] = place.split(".")
      const [now, definition] = definitionOf(original)
      if (!definition) continue
      const olderField = field && table.fields[original]?.[field]
      const present = valuesOf(definition, field)
      const holder = present.size ? field : olderField
      const held = present.size ? present : valuesOf(definition, holder)
      for (const [value, target] of Object.entries(targets))
        if (
          ![
            value,
            target,
            ...earlier.map((old) => own(own(old[section], place) ?? {}, value)),
          ].some((name) => held.has(name))
        )
          throw new Error(`value ${place}: ${value} is not in the contract`)
      const changes = new Map(
        Object.entries(targets).filter(([value]) => held.has(value)),
      )
      for (const old of earlier)
        for (const [value, target] of Object.entries(targets)) {
          const before = own(own(old[section], place) ?? {}, value)
          if (before && before !== target && held.has(before)) changes.set(before, target)
        }
      values.set(holder ? `${now}.${holder}` : now, changes)
    }
  return {
    methods,
    events,
    types,
    fields,
    everywhere: uniformFields(definitions, fields),
    values,
    path: table.connection,
    sharedErrors: table.sharedErrors ?? {},
  }
}

export function changesIn(plan) {
  const count = (map) => [...map].filter(([now, { target }]) => now !== target).length
  return {
    methods: count(plan.methods),
    events: count(plan.events),
    types: count(plan.types),
    fields: [...plan.fields.values()].reduce((sum, map) => sum + count(map), 0),
    values: [...plan.values.values()].reduce((sum, map) => sum + map.size, 0),
  }
}
