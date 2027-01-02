import { bounds } from "../generated/product.js"
import { sharedRefusals } from "../generated/product-methods.js"
import { codesListed } from "../domain/method-rules.js"
import type * as ProductShapes from "../generated/product-shapes.js"
import type {
  ProductShapeKeyword,
  ProductShapeName,
  ProductShapeNode,
} from "../generated/product-shapes.js"
import { decimal, validPositiveReadEpoch } from "./passive-read-validate.js"
import { wellFormedText } from "./unicode.js"

type Unread = Exclude<ProductShapeKeyword, keyof ProductShapeNode>
const everyKeywordRead: Unread extends never ? true : Unread = true
void everyKeywordRead

const UTF8 = new TextEncoder()
const parsedShapes = new Map<ProductShapeName, ProductShapeNode>()

let held: typeof ProductShapes | undefined

export function holdProductShapes(shapes: typeof ProductShapes): void {
  held = shapes
}

function shapes(): typeof ProductShapes {
  if (held === undefined)
    throw new Error("An answer was read before the client loaded what answers look like")
  return held
}

export function productShape(name: ProductShapeName): ProductShapeNode {
  return shapeOf(name) as ProductShapeNode
}

function shapeOf(name: string): ProductShapeNode | undefined {
  const { productShapeSources } = shapes()
  if (!Object.hasOwn(productShapeSources, name)) return undefined
  const shapeName = name as ProductShapeName
  let parsed = parsedShapes.get(shapeName)
  if (parsed === undefined) {
    parsed = JSON.parse(productShapeSources[shapeName]) as ProductShapeNode
    parsedShapes.set(shapeName, parsed)
  }
  return parsed
}

const patterns = new Map<string, RegExp>()
const refinements = new Map<string, (text: string) => boolean>([
  [bounds.decimalU64Pattern, decimal],
  [bounds.positiveEpochPattern, validPositiveReadEpoch],
])

function pattern(source: string): RegExp {
  let compiled = patterns.get(source)
  if (!compiled) {
    compiled = new RegExp(source, "u")
    patterns.set(source, compiled)
  }
  return compiled
}

function record(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value)
}

function typeOf(value: unknown): string {
  if (value === null) return "null"
  if (Array.isArray(value)) return "array"
  if (typeof value === "number") return Number.isInteger(value) ? "integer" : "number"
  return typeof value
}

function canonical(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(canonical).join(",")}]`
  if (record(value))
    return `{${Object.keys(value)
      .sort()
      .map((key) => `${JSON.stringify(key)}:${canonical(value[key])}`)
      .join(",")}}`
  return JSON.stringify(value)
}

export function mismatch(
  value: unknown,
  node: ProductShapeNode,
  at: string,
): string | undefined {
  if (node.$ref !== undefined) {
    const target = shapeOf(node.$ref)
    if (target === undefined) return `${at}: unknown schema ${node.$ref}`
    const inner = mismatch(value, target, at)
    if (inner !== undefined) return inner
  }
  const type = typeOf(value)
  const types = node.type === undefined ? [type] : [node.type].flat()
  if (!types.includes(type)) return `${at}: expected ${types.join(" or ")}, got ${type}`
  if (node.const !== undefined && canonical(value) !== canonical(node.const))
    return `${at}: expected ${JSON.stringify(node.const)}`
  if (
    node.enum !== undefined &&
    !node.enum.some((item) => canonical(item) === canonical(value))
  )
    return `${at}: not one of the allowed values`
  if (typeof value === "string") {
    if (!wellFormedText(value)) return `${at}: not Unicode text`
    const length =
      node.minLength !== undefined || node.maxLength !== undefined ? [...value].length : 0
    if (node.minLength !== undefined && length < node.minLength) return `${at}: too short`
    if (node.maxLength !== undefined && length > node.maxLength) return `${at}: too long`
    if (
      node["x-utf8MaxBytes"] !== undefined &&
      UTF8.encode(value).length > node["x-utf8MaxBytes"]
    )
      return `${at}: too many bytes`
    if (node.pattern !== undefined) {
      if (!pattern(node.pattern).test(value)) return `${at}: does not match its pattern`
      const refine = refinements.get(node.pattern)
      if (refine && !refine(value)) return `${at}: out of range`
    }
  }
  if (typeof value === "number") {
    if (node.minimum !== undefined && value < node.minimum) return `${at}: below minimum`
    if (node.maximum !== undefined && value > node.maximum) return `${at}: above maximum`
  }
  if (Array.isArray(value)) {
    if (node.minItems !== undefined && value.length < node.minItems)
      return `${at}: too few items`
    if (node.maxItems !== undefined && value.length > node.maxItems)
      return `${at}: too many items`
    if (node.uniqueItems && new Set(value.map(canonical)).size !== value.length)
      return `${at}: repeated items`
    if (node.items !== undefined)
      for (const [index, item] of value.entries()) {
        const inner = mismatch(item, node.items, `${at}[${index}]`)
        if (inner !== undefined) return inner
      }
  }
  if (record(value)) {
    const properties = node.properties ?? {}
    for (const key of node.required ?? [])
      if (value[key] === undefined) return `${at}: missing ${key}`
    for (const [key, item] of Object.entries(value)) {
      if (item === undefined) continue
      if (Object.hasOwn(properties, key)) {
        const inner = mismatch(item, properties[key], `${at}.${key}`)
        if (inner !== undefined) return inner
      } else if (node.additionalProperties === false) return `${at}: unexpected ${key}`
    }
  }
  for (const part of node.allOf ?? []) {
    const inner = mismatch(value, part, at)
    if (inner !== undefined) return inner
  }
  if (node.anyOf && !node.anyOf.some((part) => mismatch(value, part, at) === undefined))
    return `${at}: fits none of its alternatives`
  if (
    node.oneOf &&
    node.oneOf.filter((part) => mismatch(value, part, at) === undefined).length !== 1
  )
    return `${at}: does not fit exactly one alternative`
  if (node.not && mismatch(value, node.not, at) === undefined)
    return `${at}: fits a shape it must not`
  if (node.if) {
    const branch = mismatch(value, node.if, at) === undefined ? node.then : node.else
    if (branch) {
      const inner = mismatch(value, branch, at)
      if (inner !== undefined) return inner
    }
  }
  return undefined
}

export class NessaAnswerShapeError extends TypeError {
  constructor(
    readonly answerOf: string,
    readonly detail: string,
    cause?: unknown,
  ) {
    super(
      `Invalid ${answerOf} answer: ${detail}`,
      cause === undefined ? undefined : { cause },
    )
  }
}

export function brokenAnswer(
  answerOf: string,
  detail: string,
  cause?: unknown,
): NessaAnswerShapeError {
  const error = new NessaAnswerShapeError(answerOf, detail, cause)
  console.error(error.message)
  return error
}

function fitting(
  name: string,
  answer: unknown,
  named: readonly string[] | null | undefined,
) {
  if (!named) return answer
  const value: unknown = structuredClone(answer)
  const misses: string[] = []
  for (const shape of named) {
    const target = shapeOf(shape)
    const miss =
      target === undefined ? `unknown schema ${shape}` : mismatch(value, target, shape)
    if (miss === undefined) return value
    misses.push(miss)
  }
  throw brokenAnswer(name, misses.join("; "))
}

export const fitsShape = (value: unknown, node: ProductShapeNode): boolean =>
  mismatch(value, node, "value") === undefined

export function fitsProductShape(value: unknown, shape: ProductShapeName): boolean {
  const target = shapeOf(shape)
  return target !== undefined && mismatch(value, target, shape) === undefined
}

export function checkedShape(
  answerOf: string,
  value: unknown,
  shape: ProductShapeName,
): unknown {
  return fitting(answerOf, value, [shape])
}

export function fittingAnswer(method: string, value: unknown): unknown {
  return fitting(method, value, shapes().productMethodResults[method])
}

export function checkedChange(
  method: keyof typeof ProductShapes.productMethodChanges,
  value: unknown,
): unknown {
  return fitting(method, value, [shapes().productMethodChanges[method]])
}

export function checkedEvent(event: string, payload: unknown): unknown {
  return fitting(event, payload, shapes().productEventPayloads[event])
}

export function productListsCode(method: string, code: string): boolean {
  return codesListed(shapes().productMethodErrors, sharedRefusals)(method, code)
}
