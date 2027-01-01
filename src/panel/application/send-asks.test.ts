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
    { id: 1, words: "one", seen: true, screen: null, near: { x: 0, y: 0 } },
    { id: 2, words: "two", seen: false, screen: null, near: { x: 0, y: 0 } },
  ]
  const from = source(asks)
  const send = vi.fn(async ({ words }: Ask) => {
    from.did.push(`send ${words}`)
    return true
  })
  const asked = sendAsks(from, () => {}, send)
  asked()
  asked()
  await vi.waitFor(() => expect(send).toHaveBeenCalledTimes(2))
  expect(from.did).toEqual(["picture 1", "send one", "taken 1", "send two", "taken 2"])
  asks.push({ id: 3, words: "three", seen: false, screen: null, near: { x: 0, y: 0 } })
  asked()
  await vi.waitFor(() => expect(send).toHaveBeenCalledTimes(3))
})

it("HOLDASK-005 brings the panel up when an ask was not sent, and goes on", async () => {
  const from = source([
    { id: 1, words: "one", seen: false, screen: null, near: { x: 0, y: 0 } },
    { id: 2, words: "two", seen: false, screen: null, near: { x: 0, y: 0 } },
  ])
  const send = vi.fn(async ({ words }: Ask) => {
    if (words === "one") throw new Error("no")
    return true
  })
  sendAsks(from, () => {}, send)()
  await vi.waitFor(() => expect(send).toHaveBeenCalledTimes(2))
  expect(from.did).toEqual(["taken 1", "not sent", "taken 2"])
})

it("[ONSCREEN-039|test|as-it-was-asked] what is noted of an ask is from before its picture is read", async () => {
  const from = source([
    { id: 1, words: "one", seen: true, screen: null, near: { x: 0, y: 0 } },
  ])
  const note = ({ id }: Ask) => {
    from.did.push(`note ${id}`)
    return "noted"
  }
  const send = vi.fn(async () => true)
  sendAsks(from, note, send)()
  await vi.waitFor(() => expect(from.did).toEqual(["note 1", "picture 1", "taken 1"]))
  expect(send).toHaveBeenCalledExactlyOnceWith(
    expect.anything(),
    expect.any(File),
    expect.any(Function),
    "noted",
  )
})
