import { describe, expect, it } from "vitest"
import { checkReachable, type Invariant } from "../../model/check-reachable"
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
  readonly replies: readonly { readonly id: string; readonly done: boolean }[]
  readonly reads: readonly { readonly seq: number; readonly value: Answer | null }[]
  readonly confirmed: readonly string[]
}

type Step = "press" | "retry" | "dismiss" | "ask" | "close" | `${string}:${number}`
const most = { presses: 2, sends: 3, asks: 2, reads: 3, inFlight: 2 }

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

const without = <V>(list: readonly V[], at: number) =>
  list.filter((_, index) => index !== at)

function world(reduce: Reduce, { serverRemembers = true, sameId = true } = {}) {
  const ask = (state: World): World => {
    const held = reduce(state.held, { type: "ask" })
    return {
      ...state,
      held,
      reads: [...state.reads, { seq: held.read.asked, value: null }],
    }
  }
  const actions = (state: World): readonly Step[] => [
    ...(state.presses < most.presses && state.requests.length < most.inFlight
      ? (["press"] as const)
      : []),
    ...(state.sent.length < most.sends && state.requests.length < most.inFlight
      ? (["retry"] as const)
      : []),
    "dismiss",
    ...(state.held.read.asked < most.asks ? (["ask", "close"] as const) : []),
    ...state.requests.flatMap((_, at): Step[] => [
      `perform:${at}`,
      `perform-unheard:${at}`,
      `lose:${at}`,
      `refuse:${at}`,
    ]),
    ...state.replies.map((_, at): Step => `reply:${at}`),
    ...state.reads.flatMap((read, at): Step[] =>
      read.value === null ? [`sample:${at}`, `read-fails:${at}`] : [`read:${at}`],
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
          replies: [...state.replies, { id: request.id, done: name === "perform" }],
        }
      }
      case "lose": {
        const request = state.requests[at]
        if (!request) return undefined
        return {
          ...state,
          requests: without(state.requests, at),
          replies: [...state.replies, { id: request.id, done: false }],
        }
      }
      case "refuse": {
        const request = state.requests[at]
        if (!request || state.applied.includes(request.id)) return undefined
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
            : { type: "refuse", id: reply.id, refusal: { kind: "unanswered" } },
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
      case "read-fails": {
        const read = state.reads[at]
        if (!read) return undefined
        return {
          ...state,
          held: reduce(state.held, { type: "fail", seq: read.seq, error: "offline" }),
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

const neverBefore: Invariant<World, Step> = {
  name: "once a done change settles, what is shown holds it",
  check: ({ held, confirmed }) =>
    held.change.kind !== "none" ||
    held.read.value === undefined ||
    held.read.shown < held.read.from ||
    confirmed.every((id) => held.read.value?.applied.includes(id)),
}

const invariants = [oncePerPress, doneMeansDone, neverBefore]

const check = (reduce: Reduce, options?: Parameters<typeof world>[1]) =>
  checkReachable<World, Step>({
    initial: start,
    ...world(reduce, options),
    invariants,
    maxStates: 1_500_000,
  })

describe("what a screen holds from Nessa Cloud", () => {
  it("[CLOUDUI-001|test|every-order-of-answers] holds its rules in every order of presses, answers and losses", () => {
    const result = check(heldReducer)
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
    expect(result.visited).toBeGreaterThan(200_000)
  }, 30_000)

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
