import type { SessionPlace } from "@nessa/client/internal"
import { describe, expect, it, vi } from "vitest"
import { chatPlaces, MOVING_POLL_MS, RESTING_POLL_MS, THERE_POLL_MS } from "./chat-places"

const at = (work: SessionPlace["work"]): SessionPlace => ({
  sessionId: "c1",
  work,
  boxId: work === "here" ? null : "box-1",
  trouble: null,
  told: null,
  folderAsk: null,
})

function setUp(
  answer: { items: SessionPlace[]; complete?: boolean },
  stays: string | null = null,
) {
  const listSessionPlaces = vi.fn(async () => ({ complete: true, ...answer }))
  const moveSessionPlace = vi.fn(async () => ({ place: at("going"), stays }))
  const attention = new Set<() => void>()
  const timers: { ms: number; run: () => void; off: boolean }[] = []
  const places = chatPlaces({
    connected: async () => ({ machines: { listSessionPlaces, moveSessionPlace } }),
    onAttention: (run) => {
      attention.add(run)
      return () => attention.delete(run)
    },
    after: (ms, run) => {
      const timer = { ms, run, off: false }
      timers.push(timer)
      return () => {
        timer.off = true
      }
    },
  })
  const waiting = () => timers.filter((timer) => !timer.off)
  return { places, listSessionPlaces, moveSessionPlace, waiting, attention }
}

describe("CHATMOVE-013: hearing where chats are", () => {
  it("asks often while a chat moves, less once it is there, and seldom once all are here", async () => {
    const answer = { items: [at("going")] }
    const { places, waiting } = setUp(answer)
    const heard = vi.fn()
    places.subscribe(heard)
    await places.read()
    expect(heard).toHaveBeenCalledWith([at("going")])
    expect(waiting().map((timer) => timer.ms)).toEqual([MOVING_POLL_MS])
    answer.items = [at("there")]
    waiting()[0]!.run()
    await vi.waitFor(() => expect(heard).toHaveBeenLastCalledWith([at("there")]))
    await vi.waitFor(() =>
      expect(waiting().map((timer) => timer.ms)).toEqual([THERE_POLL_MS]),
    )
    answer.items = [at("here")]
    waiting()[0]!.run()
    await vi.waitFor(() =>
      expect(waiting().map((timer) => timer.ms)).toEqual([RESTING_POLL_MS]),
    )
  })

  it("says nothing when nothing changed, and stops asking when nobody listens", async () => {
    const { places, waiting } = setUp({ items: [at("there")] })
    const heard = vi.fn()
    const stop = places.subscribe(heard)
    await places.read()
    await places.read()
    expect(heard).toHaveBeenCalledTimes(1)
    stop()
    expect(waiting()).toEqual([])
  })

  it("keeps what it knows of a chat that an incomplete list leaves out", async () => {
    const answer = { items: [at("there")], complete: true }
    const { places } = setUp(answer)
    await places.read()
    Object.assign(answer, { items: [], complete: false })
    expect(await places.read()).toEqual([at("there")])
    answer.complete = true
    expect(await places.read()).toEqual([])
  })

  it("asks at once when the person comes back to the window", async () => {
    const { places, attention, listSessionPlaces } = setUp({ items: [] })
    const stop = places.subscribe(() => {})
    for (const run of attention) run()
    await vi.waitFor(() => expect(listSessionPlaces).toHaveBeenCalledTimes(1))
    stop()
    expect(attention.size).toBe(0)
  })

  it("reads once more when asked during a read, so no answer is older than its question", async () => {
    const { places, listSessionPlaces } = setUp({ items: [] })
    let answer = () => {}
    listSessionPlaces.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          answer = () => resolve({ items: [], complete: true })
        }),
    )
    const first = places.read()
    await vi.waitFor(() => expect(listSessionPlaces).toHaveBeenCalledTimes(1))
    const others = [places.read(), places.read()]
    answer()
    await Promise.all([first, ...others])
    expect(listSessionPlaces).toHaveBeenCalledTimes(2)
  })

  it("holds an accepted move when the list can't be read after it", async () => {
    const { places, listSessionPlaces } = setUp({ items: [at("here")] })
    await places.read()
    listSessionPlaces.mockRejectedValue(new Error("gone"))
    expect(await places.move("c1", "box-1")).toBeNull()
    expect(places.current()).toEqual([at("going")])
  })

  it("lets no list asked before a move replace what the move answered", async () => {
    const { places, listSessionPlaces } = setUp({ items: [at("here")] })
    const heard = vi.fn()
    places.subscribe(heard)
    let answer = (_: { items: SessionPlace[]; complete: boolean }) => {}
    listSessionPlaces.mockImplementationOnce(
      () => new Promise((resolve) => (answer = resolve)),
    )
    listSessionPlaces.mockRejectedValueOnce(new Error("gone"))
    const old = places.read().catch(() => "failed")
    await vi.waitFor(() => expect(listSessionPlaces).toHaveBeenCalledTimes(1))
    const moved = places.move("c1", "box-1")
    await vi.waitFor(() => expect(places.current()).toEqual([at("going")]))
    answer({ items: [at("here")], complete: true })
    expect(await moved).toBeNull()
    expect(await old).toBe("failed")
    expect(places.current()).toEqual([at("going")])
    expect(heard).toHaveBeenCalledTimes(1)
  })

  it("answers a move with why the chat stays, once the new places are read", async () => {
    const { places, moveSessionPlace } = setUp({ items: [at("here")] }, "It is working.")
    expect(await places.move("c1", "box-1")).toBe("It is working.")
    expect(moveSessionPlace).toHaveBeenCalledWith({ sessionId: "c1", boxId: "box-1" })
    expect(places.current()).toEqual([at("here")])
  })
})

describe("FOLDERLINK-004: a chat's question about a folder", () => {
  it("is heard with the chat's place, and gone once it is answered", async () => {
    const folderAsk = { askId: "a1", path: "/figures", why: "to compare" }
    const answer = { items: [{ ...at("there"), folderAsk }] as SessionPlace[] }
    const { places } = setUp(answer)
    const heard = vi.fn()
    places.subscribe(heard)
    await places.read()
    expect(heard).toHaveBeenLastCalledWith([{ ...at("there"), folderAsk }])
    answer.items = [at("there")]
    await places.read()
    expect(heard).toHaveBeenLastCalledWith([at("there")])
  })
})
