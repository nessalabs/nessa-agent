import { readFileSync } from "node:fs"

export const SHARED = "shared"

const names = new URL("../../protocol/product/names.json", import.meta.url)

export const productAreas = Object.keys(JSON.parse(readFileSync(names, "utf8")).areas)

export function shapesNamedBy(node, found = new Set()) {
  if (Array.isArray(node)) for (const value of node) shapesNamedBy(value, found)
  else if (node && typeof node === "object")
    for (const [key, value] of Object.entries(node))
      if (key === "$ref" && typeof value === "string")
        found.add(value.slice("#/$defs/".length))
      else shapesNamedBy(value, found)
  return found
}

const withNewNames = (rows) => ({
  ...Object.fromEntries(Object.values(rows).map((row) => [row.name, row])),
  ...rows,
})

export const byEitherName = (table) => ({
  ...table,
  methods: withNewNames(table.methods),
  events: withNewNames(table.events),
})

function areaOf(table, name) {
  if (!Object.hasOwn(table, name)) throw new Error(`names.json gives ${name} no area`)
  return table[name].area
}

function areasReaching({ defs, methods, events, names, errorEnums, errorDetails }) {
  const reached = new Map(Object.keys(defs).map((shape) => [shape, new Set()]))
  const visit = (shape, area) => {
    const areas = reached.get(shape)
    if (areas === undefined) throw new Error(`${shape}: unknown schema`)
    if (areas.has(area)) return
    areas.add(area)
    for (const named of shapesNamedBy(defs[shape])) visit(named, area)
  }
  const detailsOf = (name) =>
    Object.entries(errorDetails)
      .filter(([code]) =>
        code.includes(".") ? code.split(".")[0] === name : defs[name].enum.includes(code),
      )
      .map(([, { shape }]) => shape)
  for (const [method, { params, result, change }] of Object.entries(methods)) {
    const area = areaOf(names.methods, method)
    for (const shape of [params, result, change].flat())
      if (typeof shape === "string") visit(shape, area)
    for (const name of errorEnums[method])
      for (const shape of [name, ...detailsOf(name)]) visit(shape, area)
  }
  for (const [event, shape] of Object.entries(events))
    visit(shape, areaOf(names.events, event))
  return { reached, visit }
}

export function placedByHand(byArea, what) {
  const placed = {}
  for (const [area, names] of Object.entries(byArea)) {
    if (area !== SHARED && !productAreas.includes(area))
      throw new Error(`areas.json: ${area} is not an area`)
    for (const name of names) {
      if (Object.hasOwn(placed, name))
        throw new Error(`areas.json places ${what} ${name} twice`)
      placed[name] = area
    }
  }
  return placed
}

export function shapeAreas({ declared, ...published }) {
  const { defs } = published
  for (const shape of Object.keys(declared))
    if (!Object.hasOwn(defs, shape)) throw new Error(`areas.json names no shape ${shape}`)
  const { reached, visit } = areasReaching(published)
  const unused = new Set(
    [...reached].filter(([, found]) => found.size === 0).map(([shape]) => shape),
  )
  for (const [shape, area] of Object.entries(declared))
    if (unused.has(shape) && area !== SHARED) visit(shape, area)
  const areas = Object.fromEntries(
    [...reached].map(([shape, found]) => [
      shape,
      found.size > 1 ? SHARED : [...found][0],
    ]),
  )
  const share = (shape) => {
    areas[shape] = SHARED
    for (const named of shapesNamedBy(defs[shape]))
      if (areas[named] !== SHARED) share(named)
  }
  for (const shape of Object.keys(defs)) if (areas[shape] === SHARED) share(shape)
  for (const [shape, said] of Object.entries(declared)) {
    if (areas[shape] === SHARED || (said !== SHARED && !unused.has(shape)))
      throw new Error(`${shape} has its place without areas.json: ${areas[shape]}`)
  }
  for (const [shape, said] of Object.entries(declared)) if (said === SHARED) share(shape)
  for (const shape of Object.keys(defs))
    if (areas[shape] === undefined)
      throw new Error(`No method or event uses ${shape}, so areas.json must place it`)
  return areas
}

export function eventAreas({ events, names, declared }) {
  for (const [event, area] of Object.entries(declared))
    if (!Object.hasOwn(events, event) || area !== SHARED)
      throw new Error(`areas.json: ${event} is not an event to share`)
  return Object.fromEntries(
    Object.keys(events).map((event) => [
      event,
      declared[event] ?? areaOf(names.events, event),
    ]),
  )
}
