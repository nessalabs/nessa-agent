import { productReadyMethods, bounds } from "../generated/product.js"
import { describe, expect, it } from "vitest"

import { assertProductSessionReady, parseResponseFrame } from "./validate.js"

describe("protocol validate", () => {
  it("rejects contradictory response envelopes", () => {
    expect(
      parseResponseFrame({
        type: "res",
        id: "1",
        ok: true,
        payload: {},
        error: { code: "x", message: "y" },
      }),
    ).toBeNull()

    expect(
      parseResponseFrame({
        type: "res",
        id: "1",
        ok: false,
        payload: {},
        error: { code: "x", message: "y" },
      }),
    ).toBeNull()
  })
})

describe("response presence schema agreement", () => {
  it("accepts only success with present payload and failure with structured error", () => {
    for (let index = 0; index < 8; index++) {
      const frame: Record<string, unknown> = {
        type: "res",
        id: "1",
        ok: Boolean(index & 4),
      }
      if (index & 2) frame.payload = null
      if (index & 1) frame.error = { code: "refused", message: "" }
      expect(parseResponseFrame(frame) !== null, `presence ${index}`).toBe(
        index === 1 || index === 6,
      )
    }
  })

  it("requires own payload evidence", () => {
    const frame = Object.assign(Object.create({ payload: null }), {
      type: "res",
      id: "1",
      ok: true,
    })
    expect(parseResponseFrame(frame)).toBeNull()
  })
})

it("accepts the actual manifest ready inventory and refuses one beyond its published bound", () => {
  const ready = {
    version: 1,
    gatewayId: "gateway",
    buildVersion: "0.2.1",
    principalId: "owner",
    organizationId: "org",
    membershipId: "member",
    credentialId: "credential",
    audienceId: "gateway",
    expiresAtSeconds: null,
    grants: [],
    complete: true,
    methods: [...productReadyMethods],
  }
  expect(assertProductSessionReady(ready)).toBe(ready)
  expect(() => assertProductSessionReady({ ...ready, complete: false })).toThrow(
    "invalid grants",
  )
  const most = Array.from({ length: bounds.maxReadyMethods }, (_, n) => `method.${n}`)
  expect(ready.methods.length).toBeLessThanOrEqual(most.length)
  expect(assertProductSessionReady({ ...ready, methods: most }).methods).toBe(most)
  expect(() =>
    assertProductSessionReady({ ...ready, methods: [...most, "extra"] }),
  ).toThrow("invalid methods")
})
