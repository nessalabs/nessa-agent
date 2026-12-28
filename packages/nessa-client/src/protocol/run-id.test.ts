import { describe, expect, it } from "vitest"
import { errorCode, runIdFrom } from "./run-id.js"
import { systemIds } from "../transport/system-ids.js"

describe("a run's id", () => {
  it("[DEVRUN-002|test|same-letters-as-the-gateway] is written like the gateway's and the cloud's", () => {
    const random = Uint8Array.of(0, 1, 31, 32, 63, 64, 10, 20, 30, 40, 50, 255)
    expect(runIdFrom(random)).toBe("01Z0Z0AMY8JZ")
    expect(errorCode("01Z0Z0AMY8JZ")).toBe("01Z0-Z0AM-Y8JZ")
  })

  it("is a new one each time", () => {
    const ids = new Set(Array.from({ length: 1000 }, systemIds.runId))
    expect(ids.size).toBe(1000)
    for (const id of ids) expect(id).toMatch(/^[0-9A-HJKMNP-TV-Z]{12}$/)
  })
})
