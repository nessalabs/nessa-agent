import { shapeKeywords } from "./answer-shapes.mjs"
import { productAreas, SHARED, shapesNamedBy } from "./areas.mjs"
import { typescriptMethodRuleRows } from "./method-facts.mjs"
import { typescriptMethodRows, typescriptSharedErrors } from "./method-types.mjs"
import { clientAreaSource, productOutputs } from "./outputs.mjs"

const pascal = (name) => name[0].toUpperCase() + name.slice(1)

const wireKey = (name) =>
  name
    .split(".")
    .map((part) => part[0].toUpperCase() + part.slice(1))
    .join("")

const header = (source) =>
  `/* eslint-disable */\n/* Generated from ${source}. Do not edit. */\n`

const importTypes = (names, from) =>
  names.length > 0
    ? `import type { ${names.join(", ")} } from ${JSON.stringify(from)}\n`
    : ""

const groupTable = (groups) =>
  `{ ${Object.entries(groups)
    .map(([group, calls]) => `${group}: ${JSON.stringify(calls)}`)
    .join(", ")} } as const`

export function tsContract({ defs, areas, events }) {
  const places = [SHARED, ...productAreas]
  const typeBodies = new Map(places.map((place) => [place, ""]))
  const constantBodies = new Map(places.map((place) => [place, ""]))

  const areaOfShape = (name) => {
    if (!Object.hasOwn(areas, name)) throw new Error(`${name} has no area`)
    return areas[name]
  }

  const areaOfEvent = (name) => {
    if (!Object.hasOwn(events, name)) throw new Error(`${name} has no area`)
    return events[name]
  }

  const areaOfMethod = (names, method) => {
    if (!Object.hasOwn(names.methods, method))
      throw new Error(`names.json gives ${method} no area`)
    return names.methods[method].area
  }

  const typesFile = (place) => {
    const borrowed =
      place === SHARED
        ? []
        : [
            ...new Set(
              Object.keys(defs)
                .filter((shape) => areaOfShape(shape) === place)
                .flatMap((shape) => [...shapesNamedBy(defs[shape])])
                .filter((shape) => areaOfShape(shape) !== place),
            ),
          ].sort()
    return `${header("protocol/product/v1.json and manifest.json")}${importTypes(borrowed, "../shared/types.js")}${typeBodies.get(place)}${constantBodies.get(place)}`
  }

  const shapesFile = (
    place,
    { methodResults, methodChanges, eventPayloads, shapes },
    facts,
    names,
  ) => {
    const ownShapes = Object.entries(shapes).filter(
      ([name]) => areaOfShape(name) === place,
    )
    const ownEvents = Object.entries(eventPayloads).filter(
      ([event]) => areaOfEvent(event) === place,
    )
    const shapeNameType =
      ownShapes.length > 0
        ? ownShapes.map(([name]) => JSON.stringify(name)).join(" | ")
        : "never"
    const shapeSourceRows = ownShapes
      .map(
        ([name, shape]) =>
          `  ${JSON.stringify(name)}: ${JSON.stringify(JSON.stringify(shape))},`,
      )
      .join("\n")
    let extra = ""
    if (place !== SHARED) {
      const ownResults = Object.fromEntries(
        Object.entries(methodResults).filter(
          ([method]) => areaOfMethod(names, method) === place,
        ),
      )
      const ownChanges = Object.fromEntries(
        Object.entries(methodChanges).filter(
          ([method]) => areaOfMethod(names, method) === place,
        ),
      )
      const ownErrors = Object.fromEntries(
        Object.entries(facts).flatMap(([method, { errors }]) =>
          errors !== undefined && areaOfMethod(names, method) === place
            ? [[method, errors]]
            : [],
        ),
      )
      extra = `export const areaMethodResults: Readonly<Record<string, readonly string[]>> = ${JSON.stringify(ownResults)}
export const areaMethodChanges = ${JSON.stringify(ownChanges)} as const
export const areaMethodErrors: Readonly<Record<string, readonly string[]>> = ${JSON.stringify(ownErrors)}
`
    }
    return `${header("protocol/product/v1.json and manifest.json")}export type AreaShapeName = ${shapeNameType}
export const areaShapeSources: Readonly<Record<AreaShapeName, string>> = {
${shapeSourceRows}
}
export const areaEventPayloads: Readonly<Record<string, readonly string[] | null>> = ${JSON.stringify(Object.fromEntries(ownEvents))}
${extra}`
  }

  const eventNames = (place) => {
    const own = Object.keys(events)
      .filter((event) => areaOfEvent(event) === place)
      .map((event) => [wireKey(event), event])
    return `export const areaEventNames = ${JSON.stringify(Object.fromEntries(own))} as const\n`
  }

  const earlyShapesFile = (
    fields,
  ) => `${header("protocol/product/v1.json")}import type { ProductShapeNode } from "./product-shapes.js"

/** The schema definitions and fields the client reads before it has connected, so before it has loaded product-shapes.ts (shapesReadEarly in scripts/product-protocol/answer-shapes.mjs). */
export const earlyShapes = {
${Object.entries(fields)
  .map(([name, node]) => `  ${JSON.stringify(name)}: ${JSON.stringify(node)},`)
  .join("\n")}
} as const satisfies Readonly<Record<string, ProductShapeNode>>
`

  const methodsFile = (area, { methods, readyMethods, facts, names }) => {
    const ownEntries = Object.entries(methods).filter(
      ([method]) => areaOfMethod(names, method) === area,
    )
    const ownMethods = Object.fromEntries(ownEntries)
    const referenced = [
      ...new Set(
        ownEntries
          .flatMap(([, { params, result, change }]) => [params, result, change].flat())
          .filter(Boolean),
      ),
    ].sort()
    const ownImports = referenced.filter((shape) => areaOfShape(shape) === area)
    const sharedImports = referenced.filter((shape) => areaOfShape(shape) === SHARED)
    const ownMethodNames = Object.fromEntries(
      ownEntries.map(([method]) => [wireKey(method), method]),
    )
    const ownReady = readyMethods.filter((method) => areaOfMethod(names, method) === area)
    const ownGrants = Object.fromEntries(
      ownEntries.map(([method, spec]) => [method, spec.grant]),
    )
    return `${header("protocol/product/manifest.json")}${importTypes(ownImports, "./types.js")}${importTypes(sharedImports, "../shared/types.js")}
export interface AreaMethods {
${typescriptMethodRows(ownMethods, facts).join("\n")}
}

export const areaMethodNames = ${JSON.stringify(ownMethodNames)} as const
export const areaReadyMethods = ${JSON.stringify(ownReady)} as const
export const areaMethodGrants = ${JSON.stringify(ownGrants)} as const
${eventNames(area)}`
  }

  const sharedMethodRulesFile = ({ ordinaryMs, travelMs }) =>
    `${header("protocol/product/method-facts.json")}/** What a caller may do about a method when its answer is lost. */
export interface ProductMethodRule {
  readonly changes: boolean
  readonly repeat: "safe" | "remembered" | "once"
  /** Whether the change carries the id of its call. An id that names an earlier request stays in the params. */
  readonly requestId: boolean
  /** How long the gateway may work on it. Missing when that is the ordinary time. */
  readonly answeredWithin?: ProductTimeLimit
}

/** A time that holds for every call, only for a call that has one of the params in "with", or on top of the seconds a param says. */
export interface ProductTimeLimit {
  readonly ms: number
  readonly with?: readonly string[]
  readonly plusSeconds?: string
}

/** The time the gateway has for a method that names none, and how much longer than the gateway a client waits. */
export const productTimeLimits = { ordinaryMs: ${ordinaryMs}, travelMs: ${travelMs} } as const
`

  const areaMethodRulesFile = (area, facts, names) => {
    const ownFacts = Object.fromEntries(
      Object.entries(facts).filter(([method]) => areaOfMethod(names, method) === area),
    )
    const rows = typescriptMethodRuleRows(ownFacts)
    return `${header("protocol/product/method-facts.json")}import type { ProductMethodRule } from "../shared/method-rules.js"

export const areaMethodRules: { readonly [method: string]: ProductMethodRule } = {
${rows.join("\n")}
}
`
  }

  const areaGroupsFile = (area, { groups, plugins, pluginFollows, internal }, names) => {
    const ownGroupSet = new Set(Object.hasOwn(names.areas, area) ? names.areas[area] : [])
    const pickGroups = (table) =>
      Object.fromEntries(
        Object.entries(table).filter(([group]) => ownGroupSet.has(group)),
      )
    const ownInternal = Object.fromEntries(
      Object.entries(internal).filter(([method]) => areaOfMethod(names, method) === area),
    )
    return `${header("protocol/product/manifest.json and names.json")}export const areaProductGroups = ${groupTable(pickGroups(groups))}
export const areaPluginGroups = ${groupTable(pickGroups(plugins))}
export const areaPluginFollows = ${groupTable(pickGroups(pluginFollows))}
export const areaInternalMethods = ${JSON.stringify(ownInternal)} as const
`
  }

  const productBarrel =
    () => `${header("protocol/product/v1.json and manifest.json")}${places
      .map((place) => `export * from "./areas/${place}/types.js"`)
      .join("\n")}
${productAreas
  .map(
    (area) => `import {
  areaMethodGrants as ${area}MethodGrants,
  areaMethodNames as ${area}MethodNames,
  areaReadyMethods as ${area}ReadyMethods,
} from "./areas/${area}/methods.js"`,
  )
  .join("\n")}
${places
  .map(
    (place) =>
      `import { areaEventNames as ${place}EventNames } from "./areas/${place}/methods.js"`,
  )
  .join("\n")}

export const ProductMethod = {
${productAreas.map((area) => `  ...${area}MethodNames,`).join("\n")}
} as const

export const ProductEvent = {
${places.map((place) => `  ...${place}EventNames,`).join("\n")}
} as const

export const productReadyMethods = [
${productAreas.map((area) => `  ...${area}ReadyMethods,`).join("\n")}
] as const

/** The grant each product method asks Cedar for, generated from protocol/product/manifest.json. null means another owner admits the method: the handshake or connection.get. What a person works with has a permission for each thing, such as sessions.change or issues.read; reading what is stored of a chat asks for sessions.history; administration has its own permission for each thing too, such as plugins.manage or machines.manage. */
export const productMethodGrants = {
${productAreas.map((area) => `  ...${area}MethodGrants,`).join("\n")}
} as const
`

  const shapesBarrel =
    () => `${header("protocol/product/v1.json and manifest.json")}import {
  areaEventPayloads as sharedEventPayloads,
  areaShapeSources as sharedShapeSources,
  type AreaShapeName as SharedShapeName,
} from "./areas/shared/shapes.js"
${productAreas
  .map(
    (area) => `import {
  areaEventPayloads as ${area}EventPayloads,
  areaMethodChanges as ${area}MethodChanges,
  areaMethodErrors as ${area}MethodErrors,
  areaMethodResults as ${area}MethodResults,
  areaShapeSources as ${area}ShapeSources,
  type AreaShapeName as ${pascal(area)}ShapeName,
} from "./areas/${area}/shapes.js"`,
  )
  .join("\n")}

/** The name of a schema definition in productShapeSources. */
export type ProductShapeName =
${places.map((place) => `  | ${pascal(place)}ShapeName`).join("\n")}

/** A keyword the client's answer checker reads (protocol/product-shape.ts). */
export type ProductShapeKeyword = ${shapeKeywords.map((keyword) => JSON.stringify(keyword)).join(" | ")}

/** The schema definitions each product method answers with. */
export const productMethodResults: Readonly<Record<string, readonly string[]>> = {
${productAreas.map((area) => `  ...${area}MethodResults,`).join("\n")}
}

/** The schema definition of each change a follow tells. */
export const productMethodChanges = {
${productAreas.map((area) => `  ...${area}MethodChanges,`).join("\n")}
} as const

/** The codes a method adds to the ones any method may be refused with (sharedRefusals). A method missing here has not listed its codes yet. */
export const productMethodErrors: Readonly<Record<string, readonly string[]>> = {
${productAreas.map((area) => `  ...${area}MethodErrors,`).join("\n")}
}

/** The schema definition each product event carries. */
export const productEventPayloads: Readonly<Record<string, readonly string[] | null>> = {
${places.map((place) => `  ...${place}EventPayloads,`).join("\n")}
}

/** The schema definitions an answer or event leads to, and those the client reads by name (namedByClient in scripts/product-protocol/answer-shapes.mjs), as JSON text, annotations left out; references name a definition. Parsed on first use (protocol/product-shape.ts). */
export const productShapeSources: Readonly<Record<ProductShapeName, string>> = {
${places.map((place) => `  ...${place}ShapeSources,`).join("\n")}
}

/** One schema node of a definition in productShapeSources. */
export type ProductShapeType = "object" | "array" | "string" | "integer" | "boolean" | "null"

export type ProductShapeNode = {
  readonly $ref?: string
  readonly type?: ProductShapeType | readonly ProductShapeType[]
  readonly const?: unknown
  readonly enum?: readonly unknown[]
  readonly properties?: Readonly<Record<string, ProductShapeNode>>
  readonly required?: readonly string[]
  readonly additionalProperties?: false
  readonly items?: ProductShapeNode
  readonly minItems?: number
  readonly maxItems?: number
  readonly uniqueItems?: boolean
  readonly minLength?: number
  readonly maxLength?: number
  readonly pattern?: string
  readonly "x-utf8MaxBytes"?: number
  readonly minimum?: number
  readonly maximum?: number
  readonly allOf?: readonly ProductShapeNode[]
  readonly anyOf?: readonly ProductShapeNode[]
  readonly oneOf?: readonly ProductShapeNode[]
  readonly not?: ProductShapeNode
  readonly if?: ProductShapeNode
  readonly then?: ProductShapeNode
  readonly else?: ProductShapeNode
}
`

  const methodsBarrel = () => `${header("protocol/product/manifest.json")}${productAreas
    .map(
      (area) =>
        `import type { AreaMethods as ${pascal(area)}Methods } from "./areas/${area}/methods.js"`,
    )
    .join("\n")}

/** Every product method by its wire name, with the params it takes and what it answers. Where requestId is true, the request id belongs to the call and is not among the params. Errors are the codes the method adds to the shared refusals; without them, its codes are not listed yet. A follow tells changes of the type named by change. */
export interface ProductMethods
  extends ${productAreas.map((area) => `${pascal(area)}Methods`).join(", ")} {}

export { sharedRefusals, type SharedRefusal } from "./areas/shared/methods.js"
`

  const methodRulesBarrel =
    () => `${header("protocol/product/method-facts.json")}import type { ProductMethodRule } from "./areas/shared/method-rules.js"
${productAreas
  .map(
    (area) =>
      `import { areaMethodRules as ${area}MethodRules } from "./areas/${area}/method-rules.js"`,
  )
  .join("\n")}

export {
  productTimeLimits,
  type ProductMethodRule,
  type ProductTimeLimit,
} from "./areas/shared/method-rules.js"

/** A method missing here changes something, may happen twice when repeated and takes no request id. It has the ordinary time. */
export const productMethodRules: { readonly [method: string]: ProductMethodRule } = {
${productAreas.map((area) => `  ...${area}MethodRules,`).join("\n")}
}
`

  const groupsBarrel =
    () => `${header("protocol/product/manifest.json and names.json")}${productAreas
      .map(
        (area) => `import {
  areaInternalMethods as ${area}InternalMethods,
  areaPluginFollows as ${area}PluginFollows,
  areaPluginGroups as ${area}PluginGroups,
  areaProductGroups as ${area}ProductGroups,
} from "./areas/${area}/groups.js"`,
      )
      .join("\n")}

/** Every call of the client by its group, with the method it sends. */
export const productGroups = {
${productAreas.map((area) => `  ...${area}ProductGroups,`).join("\n")}
} as const

/** The calls a plugin may make: the methods that name a right, or that are every caller's. */
export const pluginGroups = {
${productAreas.map((area) => `  ...${area}PluginGroups,`).join("\n")}
} as const

/** What a plugin may follow: the follows that name a right. */
export const pluginFollows = {
${productAreas.map((area) => `  ...${area}PluginFollows,`).join("\n")}
} as const

/** The methods no group has, and what uses them. */
export const internalMethods = {
${productAreas.map((area) => `  ...${area}InternalMethods,`).join("\n")}
} as const
`

  return {
    shape(name, snippet) {
      const place = areaOfShape(name)
      typeBodies.set(place, typeBodies.get(place) + snippet)
    },
    constant(place, snippet) {
      if (!constantBodies.has(place)) throw new Error(`${place} is not an area`)
      constantBodies.set(place, constantBodies.get(place) + snippet)
    },
    files({
      methods,
      readyMethods,
      facts,
      names,
      sharedErrors,
      commonTimeLimits,
      answerShapes,
      groups,
    }) {
      const emitted = [
        [`${clientAreaSource(SHARED)}/types.ts`, typesFile(SHARED)],
        [
          `${clientAreaSource(SHARED)}/shapes.ts`,
          shapesFile(SHARED, answerShapes, facts, names),
        ],
        [
          `${clientAreaSource(SHARED)}/methods.ts`,
          `${header("protocol/product/manifest.json")}${typescriptSharedErrors(sharedErrors).trimStart()}${eventNames(SHARED)}`,
        ],
        [
          `${clientAreaSource(SHARED)}/method-rules.ts`,
          sharedMethodRulesFile(commonTimeLimits),
        ],
      ]
      for (const area of productAreas) {
        const source = clientAreaSource(area)
        emitted.push(
          [`${source}/types.ts`, typesFile(area)],
          [`${source}/shapes.ts`, shapesFile(area, answerShapes, facts, names)],
          [
            `${source}/methods.ts`,
            methodsFile(area, { methods, readyMethods, facts, names }),
          ],
          [`${source}/method-rules.ts`, areaMethodRulesFile(area, facts, names)],
          [`${source}/groups.ts`, areaGroupsFile(area, groups, names)],
        )
      }
      emitted.push(
        [productOutputs.typescript, productBarrel()],
        [productOutputs.answerShapes, shapesBarrel()],
        [productOutputs.earlyShapes, earlyShapesFile(answerShapes.early)],
        [productOutputs.methodMap, methodsBarrel()],
        [productOutputs.methodRules, methodRulesBarrel()],
        [productOutputs.methodGroups, groupsBarrel()],
      )
      return emitted
    },
  }
}
