import { describe, expect, it, vi } from "vitest"
import { guestReachOutcome } from "../application/guest-reach.js"
import { StageConfigError } from "../domain/stage.js"
import {
  boundedCredential,
  untilAborted,
  type GuestReachOptions,
} from "../presentation/guest-reach.js"
import { guestReaches } from "./guest-reach.js"
import type { WindowClient } from "./connected-client.js"

const client = {} as WindowClient

describe("guestReaches", () => {
  it("refuses a browser cookie session, which has no guest route", () => {
    const options = {
      org: client,
      laptop: client,
      connect: { url: "ws://127.0.0.1:1/browser/session", auth: { browserCookie: true } },
      changed: () => {},
    } as unknown as GuestReachOptions<WindowClient>
    expect(() => guestReaches(options)).toThrow(StageConfigError)
  })

  it("takes a bearer credential", () => {
    const reaches = guestReaches({
      org: client,
      laptop: client,
      connect: {
        url: "ws://127.0.0.1:1/session",
        auth: { credential: "c" },
      } as unknown as GuestReachOptions<WindowClient>["connect"],
      changed: () => {},
    })
    expect(reaches.view("k")).toBeUndefined()
  })
})

describe("opening a bridged session", () => {
  it("refuses at once when already aborted, without opening", async () => {
    const abort = new AbortController()
    abort.abort(new Error("stopped"))
    const open = vi.fn(async () => "session")
    await expect(untilAborted(open, () => {}, abort.signal)).rejects.toThrow("stopped")
    expect(open).not.toHaveBeenCalled()
  })

  it("refuses when aborted while opening, and closes the session that opens after", async () => {
    const abort = new AbortController()
    let finish: (session: string) => void = () => {}
    const closed: string[] = []
    const opening = untilAborted(
      () => new Promise<string>((resolve) => (finish = resolve)),
      (session) => closed.push(session),
      abort.signal,
    )
    abort.abort(new Error("stopped"))
    await expect(opening).rejects.toThrow("stopped")
    finish("late")
    await Promise.resolve()
    expect(closed).toEqual(["late"])
  })

  it("gives the session when it opens first", async () => {
    const abort = new AbortController()
    await expect(
      untilAborted(
        async () => "s",
        () => {},
        abort.signal,
      ),
    ).resolves.toBe("s")
  })
})

describe("loading the credential for a bridged session", () => {
  it("gives up after its bound, as unavailable", async () => {
    vi.useFakeTimers()
    try {
      const loading = boundedCredential({ load: () => new Promise(() => {}) }, 50).load({
        clientId: "c",
        stage: "prod",
        url: "ws://x",
      } as never)
      const caught = loading.catch((error: unknown) => error)
      await vi.advanceTimersByTimeAsync(50)
      expect(guestReachOutcome(await caught)).toBe("retry")
    } finally {
      vi.useRealTimers()
    }
  })

  it("passes a credential that loads in time", async () => {
    const loaded = await boundedCredential({ load: async () => "secret" }, 50).load({
      clientId: "c",
      stage: "prod",
      url: "ws://x",
    } as never)
    expect(loaded).toBe("secret")
  })
})
