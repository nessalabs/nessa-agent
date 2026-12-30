import { expect, it } from "vitest"
import { contentOf, kindOf, laidOut, sizeWords, statusWord, timeWords } from "./answer"
import type { Answer } from "./request"

const answer = (body: string | Uint8Array, type?: string, over: Partial<Answer> = {}) => {
  const bytes = typeof body === "string" ? new TextEncoder().encode(body) : body
  return contentOf({
    status: 200,
    headers: type === undefined ? [] : [{ name: "Content-Type", value: type }],
    body: bytes,
    size: bytes.length,
    isCut: false,
    milliseconds: 1,
    leftOut: [],
    ...over,
  })
}

it("[APITEST-007|test|json-as-it-came] lays JSON out and changes no letter of it", () => {
  const came =
    '{"id":12345678901234567890,"id":1.0,"a":[],"b":{ },"c":[1,"x, {\\"y\\": 2}"],"d":null}'
  expect(laidOut(came)).toBe(
    [
      "{",
      '  "id": 12345678901234567890,',
      '  "id": 1.0,',
      '  "a": [],',
      '  "b": {},',
      '  "c": [',
      "    1,",
      '    "x, {\\"y\\": 2}"',
      "  ],",
      '  "d": null',
      "}",
    ].join("\n"),
  )
  expect(answer(came, "application/json")).toMatchObject({ is: "text", language: "json" })
  for (const text of ["{", "{'a': 1}", "hello"]) expect(laidOut(text)).toBeUndefined()
  const long = JSON.stringify("x".repeat(1_000_000))
  expect(laidOut(long)).toBe(long)
})

it("[APITEST-007|test|deep-json] shows JSON as it came when laying it out would be endless", () => {
  const deep = "[".repeat(100_000) + "]".repeat(100_000)
  expect(answer(deep, "application/json")).toEqual({
    is: "text",
    text: deep,
    language: "text",
  })
  const wide = `${"[".repeat(90)}${"1,".repeat(100_000)}1${"]".repeat(90)}`
  expect(laidOut(wide)).toBeUndefined()
})

it("[APITEST-007|test|not-text] tells what is no text by its kind", () => {
  const png = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0, 0])
  expect(answer(png, "image/png")).toEqual({ is: "bytes", type: "image/png" })
  expect(answer(new Uint8Array([65, 0]))).toEqual({ is: "bytes" })
  expect(answer(new Uint8Array([0xfc]), "text/plain; charset=iso-8859-1")).toMatchObject({
    text: "ü",
  })
  expect(answer("<b>", "text/html")).toEqual({
    is: "text",
    text: "<b>",
    language: "text",
  })
  expect(answer("x", "text/plain; charset=nonsense")).toEqual({
    is: "bytes",
    type: "text/plain; charset=nonsense",
  })
})

it("[APITEST-007|test|cut] shows the first part of a long answer, also when it ends inside a letter", () => {
  const part = new TextEncoder().encode("[1, ü").slice(0, -1)
  expect(answer(part, "application/json", { size: 9_000_000 })).toEqual({
    is: "text",
    text: "[1, ",
    language: "text",
  })
})

it("[APITEST-007|test|stream-of-events] says that it is one", () => {
  expect(answer("", "text/event-stream; charset=utf-8", { isCut: true })).toEqual({
    is: "events",
  })
})

it("[APITEST-007|test|no-body] says that there is none", () => {
  expect(answer("")).toEqual({ is: "nothing" })
})

it("puts a status, a size and a time in words", () => {
  expect([statusWord(201), statusWord(299)]).toEqual(["201 Created", "299"])
  expect([204, 302, 404, 500, 700].map(kindOf)).toEqual([
    "good",
    "moved",
    "wrong",
    "failed",
    "failed",
  ])
  expect([12, 1536, 12_800, 4_194_304].map(sizeWords)).toEqual([
    "12 B",
    "1.5 KB",
    "13 KB",
    "4.0 MB",
  ])
  expect([12.4, 1_240].map(timeWords)).toEqual(["12 ms", "1.2 s"])
})
