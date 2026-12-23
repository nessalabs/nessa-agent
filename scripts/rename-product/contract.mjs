import { valuesOf } from "../product-protocol/names.mjs"

const definitionPath = "#/$defs/"

const isObject = (value) =>
  value !== null && typeof value === "object" && !Array.isArray(value)

function mapObject(object, change) {
  const entries = Object.entries(object).map(([key, value]) => change(key, value))
  const result = Object.fromEntries(entries)
  if (Object.keys(result).length < entries.length) {
    const names = entries.map(([key]) => key)
    const twice = names.find((name, index) => names.indexOf(name) < index)
    throw new Error(`${twice} would be the name of two things in one place`)
  }
  return result
}

export function renamer(plan) {
  const target = (map, name) => map?.get(name)?.target ?? name
  return {
    method: (name) => target(plan.methods, name),
    event: (name) => target(plan.events, name),
    type: (name) => target(plan.types, name),
    field: (type, name) => target(plan.fields.get(type), name),
    value: (type, field, value) =>
      plan.values.get(field ? `${type}.${field}` : type)?.get(value) ?? value,
  }
}

function keptApart(plan, schema) {
  const values = [...plan.values.values()]
  const listed = values.flatMap((map) => [...map])
  const count = new Map()
  for (const [place, map] of plan.values) {
    const [type, field] = place.split(".")
    const targets = [...valuesOf(schema.$defs[type], field)].map(
      (value) => map.get(value) ?? value,
    )
    for (const to of targets)
      if (targets.filter((each) => each === to).length > 1) count.set(to, true)
  }
  const marks = new Map()
  for (const [from, to] of listed)
    if (from !== to && (count.has(to) || Object.hasOwn(plan.sharedErrors, to)))
      marks.set(from, marks.get(from) ?? marks.size + 1)
  return {
    ...plan,
    sharedErrors: {},
    values: new Map(
      [...plan.values].map(([place, map]) => [
        place,
        new Map(
          [...map].map(([from, to]) => [
            from,
            from !== to && marks.has(from) ? `${to}_merged${marks.get(from)}` : to,
          ]),
        ),
      ]),
    ),
  }
}

function renameDefinition(type, definition, rename) {
  const visit = (node, field) => {
    if (Array.isArray(node)) return node.map((part) => visit(part, field))
    if (!isObject(node)) return node
    return mapObject(node, (key, value) => {
      if (key === "properties")
        return [
          key,
          mapObject(value, (name, part) => [rename.field(type, name), visit(part, name)]),
        ]
      if (key === "required") return [key, value.map((name) => rename.field(type, name))]
      if (key === "x-continues")
        return [
          key,
          value
            .split(" ")
            .map((name) => rename.field(type, name))
            .join(" "),
        ]
      if (key === "$ref" && value.startsWith(definitionPath))
        return [key, definitionPath + rename.type(value.slice(definitionPath.length))]
      if (key === "enum") {
        const values = value.map((each) => rename.value(type, field, each))
        return [key, [...new Set(values)]]
      }
      if (key === "const" || key === "x-default")
        return [key, rename.value(type, field, value)]
      return [key, visit(value, field)]
    })
  }
  return visit(definition, undefined)
}

export function renameSchema(schema, plan) {
  const rename = renamer(plan)
  return {
    ...schema,
    $defs: mapObject(schema.$defs, (type, definition) => [
      rename.type(type),
      renameDefinition(type, definition, rename),
    ]),
  }
}

export function renameSample(type, sample, schema, plan) {
  const rename = renamer(plan)
  const fits = (value, node) => {
    if (node.$ref)
      return fits(value, schema.$defs[node.$ref.slice(definitionPath.length)])
    if (node.const !== undefined) return value === node.const
    if (value === null) return node.type === "null" || node.type?.includes?.("null")
    if (Array.isArray(value)) return Boolean(node.items)
    if (isObject(value))
      return (
        Boolean(node.properties) &&
        (node.required ?? []).every((name) => Object.hasOwn(value, name)) &&
        Object.entries(value).every(
          ([name, part]) =>
            Object.hasOwn(node.properties, name) &&
            (node.properties[name].const === undefined ||
              node.properties[name].const === part),
        )
      )
    return !node.enum || node.enum.includes(value)
  }
  const visit = (value, node, owner, field) => {
    if (!isObject(node)) return value
    if (node.$ref) {
      const next = node.$ref.slice(definitionPath.length)
      return visit(value, schema.$defs[next], next, undefined)
    }
    const choices = node.oneOf ?? node.anyOf
    if (choices && !node.properties) {
      const choice = choices.find((each) => fits(value, each))
      return choice ? visit(value, choice, owner, field) : value
    }
    if (Array.isArray(value))
      return value.map((each) => visit(each, node.items, owner, field))
    if (isObject(value))
      return mapObject(value, (name, part) => [
        node.properties && Object.hasOwn(node.properties, name)
          ? rename.field(owner, name)
          : name,
        visit(part, node.properties?.[name] ?? node.additionalProperties, owner, name),
      ])
    return typeof value === "string" ? rename.value(owner, field, value) : value
  }
  return visit(sample, { $ref: definitionPath + type }, type, undefined)
}

export function renameManifest(manifest, plan) {
  const rename = renamer(plan)
  return {
    ...manifest,
    path: plan.path?.[manifest.path] ?? manifest.path,
    ...(manifest.sharedErrors && {
      sharedErrors: mapObject(manifest.sharedErrors, (name, { wire, ...error }) => [
        name,
        wire === undefined || Object.hasOwn(plan.sharedErrors, name)
          ? error
          : { wire, ...error },
      ]),
    }),
    methods: mapObject(manifest.methods, (method, declared) => [
      rename.method(method),
      mapObject(declared, (key, value) => {
        if (key === "params" || key === "result")
          return [key, Array.isArray(value) ? value.map(rename.type) : rename.type(value)]
        return [key, value]
      }),
    ]),
    events: mapObject(manifest.events, (event, type) => [
      rename.event(event),
      rename.type(type),
    ]),
    handshakeMethod: rename.method(manifest.handshakeMethod),
  }
}

export function renameFacts(facts, manifest, plan) {
  const rename = renamer(plan)
  const codes = new Map()
  for (const map of plan.values.values())
    for (const [from, to] of map) codes.set(from, (codes.get(from) ?? new Set()).add(to))
  const codeOf = (method, code) => {
    const targets = [...(codes.get(code) ?? [code])]
    if (targets.length > 1)
      throw new Error(
        `method facts of ${method}: ${code} could be ${targets.join(" or ")}`,
      )
    return targets[0]
  }
  return {
    ...facts,
    ...(facts.sharedErrorDetails && {
      sharedErrorDetails: mapObject(facts.sharedErrorDetails, (code, type) => [
        code,
        rename.type(type),
      ]),
    }),
    methods: mapObject(facts.methods, (method, fact) => [
      rename.method(method),
      mapObject(fact, (key, value) => {
        if (key === "guard" || key === "ends")
          return [key, rename.field(manifest.methods[method].params, value)]
        if (key === "errors") {
          const own = value.map((code) => codeOf(method, code))
          const listed = [...new Set(own)]
          return [key, listed.filter((code) => !Object.hasOwn(plan.sharedErrors, code))]
        }
        if (key === "errorDetails")
          return [
            key,
            Object.fromEntries(
              Object.entries(value)
                .map(([code, type]) => [codeOf(method, code), rename.type(type)])
                .filter(([code]) => !Object.hasOwn(plan.sharedErrors, code)),
            ),
          ]
        return [key, value]
      }),
    ]),
  }
}

export function renameContract(contract, wanted, { apart = false } = {}) {
  const plan = apart ? keptApart(wanted, contract.schema) : wanted
  const rename = renamer(plan)
  const present = new Map([...plan.types].map(([now, { original }]) => [original, now]))
  const byMethod = (rows) =>
    rows && mapObject(rows, (method, row) => [rename.method(method), row])
  return {
    manifest: renameManifest(contract.manifest, wanted),
    schema: renameSchema(contract.schema, plan),
    fixtures: mapObject(contract.fixtures, (type, sample) => [
      rename.type(type),
      contract.schema.$defs[type]
        ? renameSample(type, sample, contract.schema, plan)
        : sample,
    ]),
    samples: mapObject(contract.samples, (type, sample) => [
      type,
      renameSample(present.get(type) ?? type, sample, contract.schema, plan),
    ]),
    hints: byMethod(contract.hints),
    exclusions: byMethod(contract.exclusions),
    ...(contract.facts && {
      facts: renameFacts(contract.facts, contract.manifest, plan),
    }),
  }
}
