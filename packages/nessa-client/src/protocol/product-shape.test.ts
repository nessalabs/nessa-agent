import "./product-shapes-at-once.js"
import { describe, expect, it, vi } from "vitest"
import { bounds } from "../generated/product.js"
import {
  productEventPayloads,
  productMethodResults,
  productShapeSources,
  type ProductShapeName,
  type ProductShapeNode,
} from "../generated/product-shapes.js"
import {
  checkedEvent,
  fitsProductShape,
  fittingAnswer,
  mismatch,
  NessaAnswerShapeError,
  productShape,
} from "./product-shape.js"

const fits = (value: unknown, node: ProductShapeNode) =>
  mismatch(value, node, "v") === undefined

function* nodes(node: ProductShapeNode): Generator<ProductShapeNode> {
  yield node
  for (const child of Object.values(node.properties ?? {})) yield* nodes(child)
  for (const list of [node.allOf, node.anyOf, node.oneOf])
    for (const child of list ?? []) yield* nodes(child)
  for (const child of [node.items, node.not, node.if, node.then, node.else])
    if (child) yield* nodes(child)
}

describe("the generated shape table", () => {
  it("names a definition for every method result and event payload", () => {
    const named = [
      ...Object.values(productMethodResults),
      ...Object.values(productEventPayloads),
    ].flatMap((list) => list ?? [])
    expect(named.length).toBeGreaterThan(150)
    for (const name of named) expect(productShapeSources, name).toHaveProperty(name)
  })

  it("compiles every pattern and resolves every reference", () => {
    for (const name of Object.keys(productShapeSources) as ProductShapeName[])
      for (const node of nodes(productShape(name))) {
        if (node.pattern !== undefined)
          expect(() => new RegExp(node.pattern!, "u")).not.toThrow()
        if (node.$ref !== undefined) expect(productShapeSources).toHaveProperty(node.$ref)
      }
  })

  it("parses a definition once, on first read, and knows no other name", () => {
    const parse = vi.spyOn(JSON, "parse")
    const first = productShape("AgentsListResult")
    const calls = parse.mock.calls.length
    expect(productShape("AgentsListResult")).toBe(first)
    expect(parse.mock.calls.length).toBe(calls)
    expect(productShape("toString" as ProductShapeName)).toBeUndefined()
    parse.mockRestore()
  })
})

describe("the shape checker", () => {
  it("reads types, constants and members", () => {
    expect(fits(1, { type: ["integer"] })).toBe(true)
    expect(fits(1.5, { type: ["integer"] })).toBe(false)
    expect(fits(null, { type: ["string", "null"] })).toBe(true)
    expect(fits({ a: [1] }, { const: { a: [1] } })).toBe(true)
    expect(fits("b", { enum: ["a"] })).toBe(false)
  })

  it("holds an object to its required and declared keys", () => {
    const node: ProductShapeNode = {
      type: ["object"],
      properties: { a: { type: ["string"] }, b: { type: ["integer"] } },
      required: ["a"],
      additionalProperties: false,
    }
    expect(fits({ a: "x" }, node)).toBe(true)
    expect(fits({ a: "x", b: undefined }, node)).toBe(true)
    expect(fits({ b: 1 }, node)).toBe(false)
    expect(fits({ a: "x", c: 1 }, node)).toBe(false)
    expect(fits({ a: "x", b: "1" }, node)).toBe(false)
  })

  it("bounds lists, strings and numbers", () => {
    const list: ProductShapeNode = {
      items: { type: ["integer"] },
      minItems: 1,
      maxItems: 2,
      uniqueItems: true,
    }
    expect(fits([1, 2], list)).toBe(true)
    expect(fits([], list)).toBe(false)
    expect(fits([1, 2, 3], list)).toBe(false)
    expect(fits([1, 1], list)).toBe(false)
    expect(fits(["1"], list)).toBe(false)
    expect(fits("😀", { maxLength: 1 })).toBe(true)
    expect(fits("😀", { "x-utf8MaxBytes": 3 })).toBe(false)
    expect(fits("", { minLength: 1 })).toBe(false)
    expect(fits(3, { minimum: 0, maximum: 2 })).toBe(false)
  })

  it("refuses text the gateway could not have written", () => {
    expect(fits("a\ud800", { type: ["string"] })).toBe(false)
  })

  it("holds a decimal pattern to the u64 range", () => {
    const node: ProductShapeNode = { pattern: bounds.decimalU64Pattern }
    expect(fits("18446744073709551615", node)).toBe(true)
    expect(fits("18446744073709551616", node)).toBe(false)
  })

  it("reads the combinators", () => {
    const text: ProductShapeNode = { type: ["string"] }
    const whole: ProductShapeNode = { type: ["integer"] }
    expect(fits(1, { anyOf: [text, whole] })).toBe(true)
    expect(fits(true, { anyOf: [text, whole] })).toBe(false)
    expect(fits(1, { oneOf: [whole, { minimum: 0 }] })).toBe(false)
    expect(fits(1, { allOf: [whole, { minimum: 2 }] })).toBe(false)
    expect(fits("a", { not: text })).toBe(false)
    const conditional: ProductShapeNode = {
      if: { properties: { kind: { const: "a" } } },
      then: { required: ["a"] },
      else: { required: ["b"] },
    }
    expect(fits({ kind: "a", a: 1 }, conditional)).toBe(true)
    expect(fits({ kind: "a", b: 1 }, conditional)).toBe(false)
    expect(fits({ kind: "z", b: 1 }, conditional)).toBe(true)
  })

  it("follows a reference to a definition", () => {
    expect(fitsProductShape({}, "EmptyResult")).toBe(true)
    expect(fitsProductShape({ extra: 1 }, "EmptyResult")).toBe(false)
    expect(fits({ extra: 1 }, { $ref: "EmptyResult" })).toBe(false)
  })
})

describe("an answer at the boundary", () => {
  it("is refused with the method and where it first differs", () => {
    expect(() => fittingAnswer("terminals.focus", { extra: 1 })).toThrow(
      NessaAnswerShapeError,
    )
    expect(() => fittingAnswer("terminals.focus", { extra: 1 })).toThrow(
      "Invalid terminals.focus answer: EmptyResult: unexpected extra",
    )
  })

  it("says so on the console, where the app's end-to-end checks read it", () => {
    const said = vi.spyOn(console, "error").mockImplementation(() => {})
    try {
      expect(() => fittingAnswer("terminals.focus", { secret: "hunter2" })).toThrow()
      expect(said).toHaveBeenCalledWith(
        "Invalid terminals.focus answer: EmptyResult: unexpected secret",
      )
      expect(JSON.stringify(said.mock.calls)).not.toContain("hunter2")
    } finally {
      said.mockRestore()
    }
  })

  it("is a copy, so what was checked is what the caller reads", () => {
    const answer = {}
    const checked = fittingAnswer("terminals.focus", answer)
    expect(checked).toEqual({})
    expect(checked).not.toBe(answer)
  })

  it("[CONTRACT-025|test|a-method-this-build-does-not-know] passes through the answer of a method this build does not know", () => {
    const answer = { anything: true }
    expect(fittingAnswer("group.unheardOf", answer)).toBe(answer)
  })

  it("holds an event to its payload", () => {
    const [event] = Object.keys(productEventPayloads)
    expect(() => checkedEvent(event!, "not an object")).toThrow(NessaAnswerShapeError)
  })
})
