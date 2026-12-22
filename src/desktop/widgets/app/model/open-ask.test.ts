import { describe, expect, it } from "vitest"
import { openAsk } from "./open-ask"

const reference = { kind: "chat", conversationId: "c1" }

describe("what a page asks to open", () => {
  it("[APPREF-003|unit|says-where] reads where, apart from the reference", () => {
    expect(openAsk(reference)).toEqual({ reference })
    expect(openAsk({ ...reference, opens: "here" })).toEqual({ reference, opens: "here" })
    expect(openAsk({ ...reference, opens: "beside" })).toEqual({
      reference,
      opens: "beside",
    })
  })

  it("[APPREF-003|unit|other-place-refused] refuses any other place, and what is not an object", () => {
    for (const asked of [
      { ...reference, opens: "over" },
      { ...reference, opens: null },
      [reference],
      "c1",
      null,
      undefined,
    ])
      expect(openAsk(asked)).toBeUndefined()
  })
})
