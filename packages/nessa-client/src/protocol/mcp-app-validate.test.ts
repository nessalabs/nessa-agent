import { describe, expect, it, vi } from "vitest"
import { bounds } from "../generated/product.js"
import {
  MAX_MCP_ARGUMENTS_BYTES,
  MAX_MCP_CONTEXT_BYTES,
  MAX_MCP_MESSAGE_BYTES,
  mcpAppRequestProblem as problem,
} from "./mcp-app-validate.js"

const twoByte = (bytes: number) => "é".repeat(bytes / 2)
const parts = ["text", "structuredContentJson"] as const

function withoutEncoding<Answer>(check: () => Answer): Answer {
  const encode = vi.spyOn(TextEncoder.prototype, "encode")
  try {
    const answer = check()
    expect(encode).not.toHaveBeenCalled()
    return answer
  } finally {
    encode.mockRestore()
  }
}

describe("what an MCP App may ask", () => {
  it.each([
    ["tool", bounds.maxMcpNameBytes],
    ["uri", bounds.maxMcpResourceUriBytes],
  ] as const)("holds a %s to its bytes and to Unicode", (kind, most) => {
    expect(problem[kind]("x")).toBeUndefined()
    expect(problem[kind](twoByte(most))).toBeUndefined()
    expect(problem[kind]("")).toMatch(String(most))
    expect(problem[kind](`${twoByte(most)}x`)).toMatch(String(most))
    expect(problem[kind]("a\ud800")).toMatch(/Unicode/)
  })

  it("holds arguments to their bytes and to Unicode", () => {
    expect(problem.argumentsJson(twoByte(MAX_MCP_ARGUMENTS_BYTES))).toBeUndefined()
    expect(problem.argumentsJson(`${twoByte(MAX_MCP_ARGUMENTS_BYTES)}x`)).toMatch(
      String(MAX_MCP_ARGUMENTS_BYTES),
    )
    expect(problem.argumentsJson('"\ud800"')).toMatch(/Unicode/)
  })

  it.each(["x", twoByte(MAX_MCP_MESSAGE_BYTES)])("K1: takes a message", (text) => {
    expect(problem.message(text)).toBeUndefined()
  })

  it.each([
    ["no string", 7, /string/],
    ["undefined", undefined, /string/],
    ["null", null, /string/],
    ["a String object", new String("x"), /string/],
    ["an array", ["x"], /string/],
    ["empty", "", /1 character/],
    ["one byte too long", `${twoByte(MAX_MCP_MESSAGE_BYTES)}x`, /UTF-8 bytes/],
    ["a lone surrogate", "a\ud800", /Unicode/],
    ["too long and no Unicode", "\ud800".repeat(MAX_MCP_MESSAGE_BYTES + 1), /bytes/],
  ])("K1: refuses a message that is %s", (_name, text, words) => {
    expect(problem.message(text)).toMatch(words)
  })

  it("K1: refuses a text far past its bound without reading it", () => {
    const text = "x".repeat(MAX_MCP_MESSAGE_BYTES * 1024)
    expect(withoutEncoding(() => problem.message(text))).toMatch(/bytes/)
  })

  it.each([
    ["null", null],
    ["a number", 5],
    ["a string", "Showing April"],
    ["an array", []],
    ["an array carrying a part", Object.assign([], { text: "Showing April" })],
    ["a class instance", new Date(0)],
  ])("K2: refuses a context that is %s", (_name, context) => {
    expect(problem.context(context)).toMatch(/must be an object/)
  })

  it.each([
    ["with no prototype", Object.assign(Object.create(null), { text: "April" })],
    ["with no part", {}],
    ["with an absent part", { text: undefined }],
    ["with an empty text", { text: "" }],
  ])("K2, K5: takes a context %s", (_name, context) => {
    expect(problem.context(context)).toBeUndefined()
  })

  it.each([
    ["another field", { content: "April" }],
    ["a part beside another field", { text: "April", sequence: 1 }],
    ["a symbol key", { text: "April", [Symbol("part")]: "x" }],
    ["a hidden key", Object.defineProperty({}, "extra", { value: "x" })],
  ])("K3: refuses a context with %s", (_name, context) => {
    expect(problem.context(context)).toMatch(/only text and structuredContentJson/)
  })

  it("K3: reads a context's own parts only", () => {
    Object.defineProperty(Object.prototype, "text", { value: 5, configurable: true })
    try {
      expect(problem.context({ structuredContentJson: "{}" })).toBeUndefined()
    } finally {
      delete (Object.prototype as { text?: unknown }).text
    }
  })

  it("K4: takes both parts at their own bounds together", () => {
    const most = twoByte(MAX_MCP_CONTEXT_BYTES)
    expect(problem.context({ text: most, structuredContentJson: most })).toBeUndefined()
  })

  it.each(parts)("K4: refuses a context whose %s is outside its bounds", (part) => {
    const said = (value: unknown) => problem.context({ [part]: value })
    expect(said(5)).toBe(`Context ${part} must be a string`)
    expect(said(null)).toBe(`Context ${part} must be a string`)
    expect(said(`${twoByte(MAX_MCP_CONTEXT_BYTES)}x`)).toMatch(/UTF-8 bytes/)
    expect(said("\udc00")).toMatch(/Unicode/)
    expect(said("\ud800".repeat(MAX_MCP_CONTEXT_BYTES + 1))).toMatch(/UTF-8 bytes/)
    const far = "x".repeat(MAX_MCP_CONTEXT_BYTES * 1024)
    expect(withoutEncoding(() => said(far))).toMatch(/UTF-8 bytes/)
  })
})
