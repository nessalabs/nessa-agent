import { describe, expect, it } from "vitest"
import { StageConfigError } from "../application/stage.js"
import type { NessaClient } from "./nessa-client.js"
import { guestReaches, type GuestReachOptions } from "./guest-reach.js"

const client = {} as NessaClient

describe("guestReaches", () => {
  it("refuses a browser cookie session, which has no guest route", () => {
    const options = {
      org: client,
      laptop: client,
      connect: { url: "ws://127.0.0.1:1/browser/session", auth: { browserCookie: true } },
      changed: () => {},
    } as unknown as GuestReachOptions
    expect(() => guestReaches(options)).toThrow(StageConfigError)
  })

  it("takes a bearer credential", () => {
    const reaches = guestReaches({
      org: client,
      laptop: client,
      connect: {
        url: "ws://127.0.0.1:1/session",
        auth: { credential: "c" },
      } as unknown as GuestReachOptions["connect"],
      changed: () => {},
    })
    expect(reaches.view("k")).toBeUndefined()
  })
})
