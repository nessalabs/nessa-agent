import { describe, expect, it } from "vitest"
import type { ProfileAnswer, ProfileQuery } from "../../host/window"
import { createBrowserSession } from "./browser-session"
import { LeftPages } from "./left-pages"

describe("sign out of all sites", () => {
  it("closes views before the wipe and reopens only after it", async () => {
    const left = new LeftPages()
    const tab = {}
    left.keep(tab, { url: "https://a.test/", image: "signed in", color: null })
    const session = createBrowserSession(left)
    const order: string[] = []
    let views = 1
    const unregister = session.register({
      async close() {
        order.push("close")
        views = 0
      },
      async reopen() {
        order.push("reopen")
        views = 1
      },
    })
    const ask = async (query: ProfileQuery): Promise<ProfileAnswer> => {
      order.push(query.kind)
      if (query.kind === "signOut" && views > 0) {
        return {
          kind: "refused",
          code: "views-open",
          message: "Sign-out waits until every browser view is closed.",
        }
      }
      return { kind: "wiped" }
    }
    const answer = await session.signOutAll(ask)
    unregister()
    expect(answer.kind).toBe("wiped")
    expect(order).toEqual(["close", "signOut", "reopen"])
    expect(left.of(tab, "https://a.test/")).toBeNull()
  })

  it("forgets a picture kept while the first try was refused", async () => {
    const left = new LeftPages()
    const tab = {}
    const session = createBrowserSession(left)
    let tries = 0
    await session.signOutAll(async () => {
      tries++
      if (tries > 1) return { kind: "wiped" }
      left.keep(tab, { url: "https://a.test/", image: "signed in", color: null })
      return { kind: "refused", code: "views-open", message: "" }
    })
    expect(tries).toBe(2)
    expect(left.of(tab, "https://a.test/")).toBeNull()
  })

  it("reopens the pages when only some history could not be removed", async () => {
    const session = createBrowserSession(new LeftPages())
    const order: string[] = []
    session.register({
      close: async () => void order.push("close"),
      reopen: async () => void order.push("reopen"),
    })
    const stays = { kind: "refused", code: "history-stays", message: "left" } as const
    expect(await session.signOutAll(async () => stays)).toEqual(stays)
    expect(order).toEqual(["close", "reopen"])
    order.length = 0
    await session.signOutAll(async () => ({ ...stays, code: "unavailable" }))
    expect(order).toEqual(["close"])
  })
})
