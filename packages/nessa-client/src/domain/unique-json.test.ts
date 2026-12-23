import { readFileSync } from "node:fs"
import { describe, expect, it } from "vitest"
import { parseUniqueJson } from "./unique-json.js"

describe("JSON from outside", () => {
  it("is refused when any object repeats a key, in either order, even with equal copies", () => {
    for (const text of [
      '{"error":"temporarily_unavailable","error":"invalid_grant"}',
      '{"error":"invalid_grant","error":"temporarily_unavailable"}',
      '{"error":"invalid_grant","error":"invalid_grant"}',
      '{"error":"invalid_grant","\\u0065rror":"x"}',
      '{"a":{"b":1,"b":2}}',
      '{"keys":[{"kid":"a","kid":"b"}]}',
    ])
      expect(parseUniqueJson(text), text).toBeUndefined()
  })

  it("reads JSON whose keys are unique per object, and nothing that is not JSON", () => {
    expect(
      parseUniqueJson(
        '{"a":{"id":1},"b":{"id":2},"c":[{"id":3},{"id":4}],"d":"{\\"a\\":1,\\"a\\":2}"}',
      ),
    ).toEqual({
      a: { id: 1 },
      b: { id: 2 },
      c: [{ id: 3 }, { id: 4 }],
      d: '{"a":1,"a":2}',
    })
    expect(parseUniqueJson("not json")).toBeUndefined()
    expect(parseUniqueJson("")).toBeUndefined()
  })

  it("is how hosted sign-in reads every answer from a gateway or provider", () => {
    const source = readFileSync(
      new URL("../application/hosted-sign-in.ts", import.meta.url),
      "utf8",
    )
    expect(source).not.toMatch(/\.json\(\)|JSON\.parse\(/)
  })
})
