import { expect, it, vi } from "vitest"
import { sendAsks, type Ask } from "./send-asks"

function source(asks: Ask[]) {
  const did: string[] = []
  return {
    did,
    next: async () => asks[0] ?? null,
    picture: async (id: number) => {
      did.push(`picture ${id}`)
      return new File(["x"], "Screenshot.jpg")
    },
    taken: async (id: number) => {
      did.push(`taken ${id}`)
      const at = asks.findIndex((ask) => ask.id === id)
      if (at >= 0) asks.splice(at, 1)
    },
    notSent: async () => void did.push("not sent"),
  }
}

it("HOLDASK-003 sends each ask once, in order, however often it is told", async () => {
  const asks = [
    { id: 1, words: "one", seen: true, isPanelOpen: false },
    { id: 2, words: "two", seen: false, isPanelOpen: false },
  ]
  const from = source(asks)
  const send = vi.fn(async ({ words }: Ask) => {
    from.did.push(`send ${words}`)
    return true
  })
  const asked = sendAsks(from, send)
  asked()
  asked()
  await vi.waitFor(() => expect(send).toHaveBeenCalledTimes(2))
  expect(from.did).toEqual(["picture 1", "send one", "taken 1", "send two", "taken 2"])
  asks.push({ id: 3, words: "three", seen: false, isPanelOpen: false })
  asked()
  await vi.waitFor(() => expect(send).toHaveBeenCalledTimes(3))
})

it("HOLDASK-005 brings the panel up when an ask was not sent, and goes on", async () => {
  const from = source([
    { id: 1, words: "one", seen: false, isPanelOpen: false },
    { id: 2, words: "two", seen: false, isPanelOpen: false },
  ])
  const send = vi.fn(async ({ words }: Ask) => {
    if (words === "one") throw new Error("no")
    return true
  })
  sendAsks(from, send)()
  await vi.waitFor(() => expect(send).toHaveBeenCalledTimes(2))
  expect(from.did).toEqual(["taken 1", "not sent", "taken 2"])
})
