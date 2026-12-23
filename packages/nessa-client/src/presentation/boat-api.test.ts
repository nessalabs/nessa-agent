import { describe, expect, it, vi } from "vitest"
import { createBoatApi } from "./boat-api.js"

const boatStatus = (answer: unknown) =>
  createBoatApi({ request: async () => answer }).status()

describe("Boat connection", () => {
  it("uses the authenticated connection and sends only the token for setup", async () => {
    const connected = { state: "connected", environment: "nessa", image: "fixture-image" }
    const request = vi.fn(async () => connected)
    const boat = createBoatApi({ request })
    await boat.save({ token: "fixture-token" })
    await boat.status()
    await boat.signIn()
    await boat.cancelSignIn()
    await boat.disconnect()
    expect(request.mock.calls).toEqual([
      ["boat.save", { token: "fixture-token" }, { atLeastMs: 245_000 }],
      ["boat.status", {}, { atLeastMs: 65_000 }],
      ["boat.signIn", {}, { atLeastMs: 65_000 }],
      ["boat.cancelSignIn", {}, { atLeastMs: 65_000 }],
      ["boat.disconnect", {}, { atLeastMs: 65_000 }],
    ])
  })

  it("rejects credential-bearing, partial and inherited status projections", async () => {
    for (const value of [
      {
        state: "connected",
        token: "must-not-be-returned",
        environment: "nessa",
        image: "fixture-image",
      },
      { state: "connected", environment: "nessa" },
      { state: "locked", image: "fixture-image" },
      Object.create({ state: "disconnected" }),
      { state: "connected", environment: "nessa", image: null },
    ])
      await expect(boatStatus(value)).rejects.toThrow()
    for (const value of [
      { state: "disconnected", login: "octo" },
      {
        state: "connected",
        environment: "nessa",
        image: "i",
        via: "token",
        login: "octo",
      },
      { state: "connected", environment: "nessa", image: "i", via: "password" },
      { state: "disconnected", signIn: { state: "waiting", url: "javascript:alert(1)" } },
      {
        state: "disconnected",
        signIn: { state: "waiting", url: "https://boat.dev", code: "x" },
      },
      { state: "disconnected", signInAvailable: "yes" },
    ])
      await expect(boatStatus(value)).rejects.toThrow()
    expect(
      await boatStatus({
        state: "connected",
        environment: "nessa",
        image: "i",
        via: "signIn",
        login: "octo",
        signInAvailable: true,
      }),
    ).toEqual({
      state: "connected",
      environment: "nessa",
      image: "i",
      via: "signIn",
      login: "octo",
      signInAvailable: true,
    })
    expect(
      await boatStatus({
        state: "disconnected",
        signIn: {
          state: "waiting",
          url: "https://boat.dev/api/boat/oauth2/authorize?x=1",
        },
      }),
    ).toEqual({
      state: "disconnected",
      signIn: { state: "waiting", url: "https://boat.dev/api/boat/oauth2/authorize?x=1" },
    })
    expect(await boatStatus({ state: "locked" })).toEqual({ state: "locked" })
    expect(await boatStatus({ state: "disconnected" })).toEqual({ state: "disconnected" })
  })
})

it("discards untrusted provider diagnostics and secret parameters on failure", async () => {
  const { NessaRpcError } = await import("../ports/rpc-error.js")
  const { NessaBoatError } = await import("./boat-api.js")
  const boat = createBoatApi({
    request: async () => {
      throw new NessaRpcError("boat_environment_blocks_credentials", "fixture-secret", {
        token: "fixture-secret",
      })
    },
  })
  const error = await boat
    .save({ token: "fixture-secret" })
    .catch((value: unknown) => value)
  expect(error).toBeInstanceOf(NessaBoatError)
  expect(String(error)).not.toContain("fixture-secret")
  expect(JSON.stringify(error)).not.toContain("fixture-secret")
  expect(error).toMatchObject({ refusal: "boat_environment_blocks_credentials" })
})
