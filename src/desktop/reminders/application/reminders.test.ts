import { describe, expect, it } from "vitest"
import type { ReminderAsk } from "../model/reminders"
import { createReminders, type ReminderAnswer, type ReminderFollower } from "./reminders"

const settle = () => new Promise<void>((done) => setTimeout(done))

function desk() {
  const sent: { ask: ReminderAsk; answer: (answer: ReminderAnswer) => void }[] = []
  const notKept: (string | null)[] = []
  const waits: number[] = []
  let follower: ReminderFollower | undefined
  let ids = 0
  let runsOn = "home"
  const store = createReminders({
    port: {
      follow: (each) => {
        follower = each
      },
      change: (ask) =>
        new Promise((answer) => {
          sent.push({ ask, answer })
        }),
    },
    places: {
      runsOn: (rawId) => ({ gatewayId: runsOn, rawId }),
      knownAs: (_, rawId) => rawId,
      onMoved: () => () => {},
    },
    newId: () => String(++ids),
    after: (ms, run) => {
      waits.push(ms)
      queueMicrotask(run)
      return () => {}
    },
    retryMs: 100,
    notKept: (code) => notKept.push(code),
  })
  store.subscribe(() => {})
  return {
    store,
    sent,
    notKept,
    waits,
    told: (gatewayId: string, revision: number, items: [string, number | null][] = []) =>
      follower?.told(gatewayId, { revision, items: new Map(items) }),
    refusesToBeFollowed: (gatewayId: string) => follower?.told(gatewayId, null),
    move: (gatewayId: string) => {
      runsOn = gatewayId
    },
  }
}

describe("reminders asked for in the window", () => {
  it("[CHATREMIND-002|test|one-at-a-time-in-order] sends one change at a time and shows the newest at once", async () => {
    const { store, sent, told } = desk()
    told("home", 0)
    store.set("a", 10)
    store.set("a", 20)
    expect(store.view().get("a")).toBe(20)
    expect(sent.map(({ ask }) => ask.change)).toEqual([{ kind: "set", until: 10 }])
    sent[0]?.answer({ kind: "changed", revision: 1 })
    await settle()
    expect(sent[1]?.ask.change).toEqual({ kind: "set", until: 20 })
    told("home", 1, [["a", 10]])
    expect(store.view().get("a")).toBe(20)
    sent[1]?.answer({ kind: "changed", revision: 2 })
    told("home", 2, [["a", 20]])
    await settle()
    told("home", 3)
    expect(store.view().size).toBe(0)
  })

  it("[CHATREMIND-002|test|no-answer-is-asked-again] sends the same request again, then gives up and says so", async () => {
    const { store, sent, told, notKept, waits } = desk()
    told("home", 0)
    store.set("a", 10)
    for (let tried = 0; tried < 4; tried++) {
      sent[tried]?.answer({ kind: "unknown" })
      await settle()
    }
    expect(sent.map(({ ask }) => ask.requestId)).toEqual(["1", "1", "1", "1"])
    expect(waits).toEqual([100, 200, 300])
    expect(notKept).toEqual([null])
    expect(store.view().size).toBe(0)
  })

  it("[CHATREMIND-002|test|refused-is-taken-back] shows what is kept again after a refusal", async () => {
    const { store, sent, told, notKept } = desk()
    told("home", 3, [["a", 5]])
    store.set("a", 10)
    sent[0]?.answer({ kind: "refused", code: "reminders_full" })
    await settle()
    expect(store.view().get("a")).toBe(5)
    expect(notKept).toEqual(["reminders_full"])
  })

  it("[CHATREMIND-003|test|set-where-it-runs-cleared-where-kept] sets on the chat's gateway and clears wherever one is kept", async () => {
    const { store, sent, told, move, refusesToBeFollowed } = desk()
    expect(store.offers("a")).toBe(false)
    store.set("a", 10)
    expect(sent).toEqual([])
    told("home", 1, [["a", 5]])
    expect(store.offers("a")).toBe(true)
    move("box")
    expect(store.offers("a")).toBe(false)
    told("box", 0)
    const refused = store.set("a", 10)
    sent[0]?.answer({ kind: "refused", code: "reminders_full" })
    expect(await refused).toBe(false)
    expect(store.view().get("a")).toBe(5)
    const taken = store.set("a", 10)
    expect(store.view().get("a")).toBe(10)
    expect(sent).toHaveLength(2)
    sent[1]?.answer({ kind: "changed", revision: 1 })
    expect(await taken).toBe(true)
    expect(store.view().get("a")).toBe(10)
    expect(sent.map(({ ask }) => [ask.gatewayId, ask.change.kind])).toEqual([
      ["box", "set"],
      ["box", "set"],
      ["home", "clear"],
    ])
    for (let tried = 2; tried < 6; tried++) {
      sent[tried]?.answer({ kind: "unknown" })
      await settle()
    }
    told("box", 1, [["a", 10]])
    told("home", 2, [["a", 5]])
    expect(store.view().get("a")).toBe(10)
    store.clear("a")
    expect(store.view().size).toBe(0)
    refusesToBeFollowed("box")
    expect(store.offers("a")).toBe(false)
  })

  it("[CHATREMIND-003|test|a-late-answer-leaves-the-newer-one] keeps the newer reminder of a chat that moved while an older one was on its way", async () => {
    const { store, sent, told, move } = desk()
    told("home", 0)
    told("box", 0)
    const older = store.set("a", 10)
    move("box")
    const newer = store.set("a", 20)
    sent[1]?.answer({ kind: "changed", revision: 1 })
    expect(await newer).toBe(true)
    told("box", 1, [["a", 20]])
    sent[0]?.answer({ kind: "changed", revision: 1 })
    expect(await older).toBe(false)
    await settle()
    expect(sent.map(({ ask }) => [ask.gatewayId, ask.change.kind])).toEqual([
      ["home", "set"],
      ["box", "set"],
      ["home", "clear"],
    ])
    expect(store.view().get("a")).toBe(20)
  })

  it("[CHATREMIND-006|test|cleared-elsewhere-first-is-not-set] does not say a reminder is set when another window cleared it before the answer came", async () => {
    const { store, sent, told } = desk()
    told("home", 0)
    const set = store.set("a", 10)
    told("home", 2)
    sent[0]?.answer({ kind: "changed", revision: 1 })
    expect(await set).toBe(false)
    expect(store.view().has("a")).toBe(false)
  })

  it("[CHATREMIND-003|test|a-newer-one-from-elsewhere-is-left] leaves a newer reminder that another window set where the chat has moved", async () => {
    const { store, sent, told, move } = desk()
    told("home", 0)
    told("box", 0)
    const older = store.set("a", 10)
    move("box")
    told("box", 1, [["a", 20]])
    told("home", 2)
    sent[0]?.answer({ kind: "changed", revision: 1 })
    expect(await older).toBe(false)
    expect(sent).toHaveLength(1)
    expect(store.view().get("a")).toBe(20)
  })
})
