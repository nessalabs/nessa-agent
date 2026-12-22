import { describe, expect, it } from "vitest"
import { checkReachable, type Invariant } from "../../model/check-reachable"
import { CloudRefused } from "./refusal"
import { heldReducer, nothingHeld, type Held, type HeldEvent } from "./held"

interface Answer {
  readonly at: number
  readonly applied: readonly string[]
}

interface World {
  readonly held: Held<Answer, string>
  readonly presses: number
  readonly minted: number
  readonly sent: readonly string[]
  readonly applied: readonly string[]
  readonly performed: number
  readonly requests: readonly { readonly id: string; readonly heard: boolean }[]
  readonly replies: readonly {
    readonly id: string
    readonly done: boolean
    readonly said: "unanswered" | "unavailable"
  }[]
  readonly reads: readonly { readonly seq: number; readonly value: Answer | null }[]
  readonly confirmed: readonly string[]
}

type Step = "press" | "retry" | "dismiss" | "ask" | "close" | `${string}:${number}`
interface Most {
  readonly presses: number
  readonly sends: number
  readonly reads: number
}

const twoPresses: Most = { presses: 2, sends: 2, reads: 2 }
const onePressRetried: Most = { presses: 1, sends: 3, reads: 3 }
const asks = 2
const inFlight = 2

type Reduce = (
  state: Held<Answer, string>,
  event: HeldEvent<Answer, string>,
) => Held<Answer, string>

const start: World = {
  held: nothingHeld(),
  presses: 0,
  minted: 0,
  sent: [],
  applied: [],
  performed: 0,
  requests: [],
  replies: [],
  reads: [],
  confirmed: [],
}

const sorted = (list: readonly unknown[]) =>
  list.map((each) => JSON.stringify(each)).sort()

const sameWorld = (state: World) =>
  JSON.stringify([
    state.held,
    state.presses,
    state.minted,
    state.sent.length,
    sorted(state.applied),
    state.performed,
    sorted(state.requests),
    sorted(state.replies),
    sorted(state.reads),
    sorted(state.confirmed),
  ])

const without = <V>(list: readonly V[], at: number) =>
  list.filter((_, index) => index !== at)

function world(
  most: Most,
  reduce: Reduce,
  { serverRemembers = true, sameId = true } = {},
) {
  const ask = (state: World): World => {
    const held = reduce(state.held, { type: "ask" })
    return {
      ...state,
      held,
      reads: [...state.reads, { seq: held.read.asked, value: null }],
    }
  }
  const actions = (state: World): readonly Step[] => [
    ...(state.presses < most.presses && state.requests.length < inFlight
      ? (["press"] as const)
      : []),
    ...(state.sent.length < most.sends && state.requests.length < inFlight
      ? (["retry"] as const)
      : []),
    "dismiss",
    ...(state.held.read.asked < asks ? (["ask", "close"] as const) : []),
    ...state.requests.flatMap((_, at): Step[] => [
      `perform:${at}`,
      `perform-unheard:${at}`,
      `lose:${at}`,
      `give-up:${at}`,
      `refuse:${at}`,
    ]),
    ...state.replies.map((_, at): Step => `reply:${at}`),
    ...state.reads.flatMap((read, at): Step[] =>
      read.value === null
        ? [`sample:${at}`, `read-fails:${at}`, `read-gone:${at}`]
        : [`read:${at}`],
    ),
  ]
  const step = (state: World, action: Step): World | undefined => {
    const [name, index] = action.split(":")
    const at = Number(index)
    switch (name) {
      case "press": {
        const id = `c${state.minted + 1}`
        const held = reduce(state.held, { type: "send", id, change: id })
        if (held === state.held) return undefined
        return {
          ...state,
          held,
          presses: state.presses + 1,
          minted: state.minted + 1,
          sent: [...state.sent, id],
          requests: [...state.requests, { id, heard: true }],
        }
      }
      case "retry": {
        const held = reduce(state.held, { type: "retry" })
        if (held === state.held || held.change.kind !== "sending") return undefined
        const id = sameId ? held.change.id : `c${state.minted + 1}`
        return {
          ...state,
          held: sameId ? held : { ...held, change: { ...held.change, id } },
          minted: sameId ? state.minted : state.minted + 1,
          sent: [...state.sent, id],
          requests: [...state.requests, { id, heard: true }],
        }
      }
      case "dismiss": {
        const held = reduce(state.held, { type: "dismiss" })
        return held === state.held ? undefined : ask({ ...state, held })
      }
      case "ask":
        return ask(state)
      case "close":
        return ask({ ...state, held: reduce(state.held, { type: "close" }) })
      case "perform":
      case "perform-unheard": {
        const request = state.requests[at]
        if (!request) return undefined
        const repeat = serverRemembers && state.applied.includes(request.id)
        return {
          ...state,
          requests: without(state.requests, at),
          applied: repeat ? state.applied : [...state.applied, request.id],
          performed: state.performed + (repeat ? 0 : 1),
          replies: request.heard
            ? [
                ...state.replies,
                { id: request.id, done: name === "perform", said: "unavailable" },
              ]
            : state.replies,
        }
      }
      case "lose": {
        const request = state.requests[at]
        if (!request) return undefined
        return {
          ...state,
          requests: without(state.requests, at),
          replies: [
            ...state.replies,
            { id: request.id, done: false, said: "unanswered" },
          ],
        }
      }
      case "give-up": {
        const request = state.requests[at]
        if (!request?.heard) return undefined
        return {
          ...state,
          requests: state.requests.map((each, index) =>
            index === at ? { ...each, heard: false } : each,
          ),
          replies: [
            ...state.replies,
            { id: request.id, done: false, said: "unanswered" },
          ],
        }
      }
      case "refuse": {
        const request = state.requests[at]
        if (!request?.heard) return undefined
        const held = reduce(state.held, {
          type: "refuse",
          id: request.id,
          refusal: { kind: "paused" },
        })
        return { ...state, held, requests: without(state.requests, at) }
      }
      case "reply": {
        const reply = state.replies[at]
        if (!reply) return undefined
        const held = reduce(
          state.held,
          reply.done
            ? { type: "done", id: reply.id }
            : { type: "refuse", id: reply.id, refusal: { kind: reply.said } },
        )
        const next = { ...state, held, replies: without(state.replies, at) }
        if (held === state.held) return next
        return held.read.asked < most.reads
          ? ask({
              ...next,
              confirmed: reply.done ? [...state.confirmed, reply.id] : state.confirmed,
            })
          : next
      }
      case "sample": {
        return {
          ...state,
          reads: state.reads.map((read, index) =>
            index === at
              ? { ...read, value: { at: state.performed, applied: state.applied } }
              : read,
          ),
        }
      }
      case "read": {
        const read = state.reads[at]
        if (!read?.value) return undefined
        return {
          ...state,
          held: reduce(state.held, { type: "answer", seq: read.seq, value: read.value }),
          reads: without(state.reads, at),
        }
      }
      case "read-fails":
      case "read-gone": {
        const read = state.reads[at]
        if (!read) return undefined
        return {
          ...state,
          held: reduce(state.held, {
            type: "fail",
            seq: read.seq,
            error: name === "read-gone" ? new CloudRefused({ kind: "gone" }) : "offline",
          }),
          reads: without(state.reads, at),
        }
      }
      default:
        return undefined
    }
  }
  return { actions, step }
}

const oncePerPress: Invariant<World, Step> = {
  name: "one press is done at most once",
  check: (state) => state.performed <= state.presses,
}

const doneMeansDone: Invariant<World, Step> = {
  name: "a change said to be done was done",
  check: ({ held, applied }) =>
    held.change.kind !== "confirming" || applied.includes(held.change.id),
}

const refusedMeansNotDone: Invariant<World, Step> = {
  name: "a change said to be refused was not done",
  check: ({ held, applied, requests }) => {
    const { change } = held
    return (
      change.kind !== "refused" ||
      (!applied.includes(change.id) && !requests.some(({ id }) => id === change.id))
    )
  },
}

const neverBefore: Invariant<World, Step> = {
  name: "once a done change settles, what is shown holds it",
  check: ({ held, confirmed }) =>
    held.change.kind !== "none" ||
    held.read.value === undefined ||
    held.read.shown < held.read.from ||
    confirmed.every((id) => held.read.value?.applied.includes(id)),
}

const invariants = [oncePerPress, doneMeansDone, refusedMeansNotDone, neverBefore]

const check = (
  reduce: Reduce,
  options?: Parameters<typeof world>[2],
  most = twoPresses,
) =>
  checkReachable<World, Step>({
    initial: start,
    ...world(most, reduce, options),
    invariants,
    key: sameWorld,
    maxStates: 1_500_000,
  })

describe("what a screen holds from Nessa Cloud", () => {
  it.each([
    ["two presses", twoPresses],
    ["one press sent three times", onePressRetried],
  ])(
    "[CLOUDUI-001|test|every-order-of-answers] holds its rules in every order of answers and losses for %s",
    (_, most) => {
      const result = check(heldReducer, {}, most)
      expect(result.violation).toBeUndefined()
      expect(result.truncated).toBe(false)
    },
    30_000,
  )

  it("[CLOUDUI-001|test|retry-with-a-new-id-is-caught] fails when a retry mints a new id", () => {
    expect(check(heldReducer, { sameId: false }).violation?.invariant).toBe(
      oncePerPress.name,
    )
  })

  it("[CLOUDUI-001|test|a-server-that-forgets-is-caught] fails when the server forgets request ids", () => {
    expect(check(heldReducer, { serverRemembers: false }).violation?.invariant).toBe(
      oncePerPress.name,
    )
  })

  it("[CLOUDUI-004|test|a-refused-retry-is-caught] fails when a refused retry is taken as never done", () => {
    const forgetsTheFirst: Reduce = (state, event) =>
      event.type === "refuse" && state.change.kind === "sending"
        ? heldReducer({ ...state, change: { ...state.change, again: false } }, event)
        : heldReducer(state, event)
    expect(check(forgetsTheFirst).violation?.invariant).toBe(refusedMeansNotDone.name)
  })

  it("[CLOUDUI-004|test|an-outage-is-caught] fails when an outage is taken as never done", () => {
    const trustsAnOutage: Reduce = (state, event) =>
      event.type === "refuse" && event.refusal.kind === "unavailable"
        ? heldReducer(state, { ...event, refusal: { kind: "paused" } })
        : heldReducer(state, event)
    expect(check(trustsAnOutage).violation?.invariant).toBe(refusedMeansNotDone.name)
  })

  it("[CLOUDUI-001|test|every-way-out] a person can leave every state a press can stop in", () => {
    const from = (kind: "paused" | "unanswered") =>
      [
        { type: "send", id: "c1", change: "one" },
        { type: "refuse", id: "c1", refusal: { kind } },
      ].reduce<Held<Answer, string>>(
        (state, event) => heldReducer(state, event as HeldEvent<Answer, string>),
        nothingHeld(),
      )
    const next = { type: "send", id: "c2", change: "two" } as const
    expect(heldReducer(from("paused"), next).change).toMatchObject({
      kind: "sending",
      id: "c2",
    })
    expect(heldReducer(from("unanswered"), next)).toEqual(from("unanswered"))
    for (const kind of ["paused", "unanswered"] as const) {
      const left = heldReducer(from(kind), { type: "dismiss" })
      expect(left.change.kind).toBe("none")
      expect(heldReducer(left, next).change).toMatchObject({ kind: "sending", id: "c2" })
    }
  })

  it("[CLOUDUI-002|test|deleted] a change is settled by reading that its page is gone", () => {
    const at = (...events: HeldEvent<Answer, string>[]) =>
      events.reduce<Held<Answer, string>>(heldReducer, nothingHeld())
    const deleted = at(
      { type: "ask" },
      { type: "answer", seq: 1, value: { at: 0, applied: [] } },
      { type: "send", id: "c1", change: "delete" },
      { type: "done", id: "c1" },
      { type: "ask" },
    )
    const offline = heldReducer(deleted, {
      type: "fail",
      seq: 2,
      error: new CloudRefused({ kind: "offline" }),
    })
    expect(offline.change.kind).toBe("confirming")
    const gone = new CloudRefused({ kind: "gone" })
    const settled = heldReducer(deleted, { type: "fail", seq: 2, error: gone })
    expect(settled.change.kind).toBe("none")
    expect(settled.read).toMatchObject({ value: undefined, failed: gone })
  })

  it("[CLOUDUI-002|test|an-early-read-is-caught] fails when a read asked before the change may settle it", () => {
    const keepsEarlyReads: Reduce = (state, event) => {
      const next = heldReducer(state, event)
      return event.type === "done" && next !== state
        ? { ...next, read: state.read }
        : next
    }
    expect(check(keepsEarlyReads).violation?.invariant).toBe(neverBefore.name)
  })

  it("[CLOUDUI-003|test|another-changes-answer-is-caught] fails when an answer to another change is taken", () => {
    const takesAnyAnswer: Reduce = (state, event) =>
      event.type === "done" && state.change.kind === "sending"
        ? heldReducer(state, { type: "done", id: state.change.id })
        : heldReducer(state, event)
    expect(check(takesAnyAnswer).violation?.invariant).toBe(doneMeansDone.name)
  })
})
