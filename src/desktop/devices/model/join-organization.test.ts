import { describe, expect, it } from "vitest"
import {
  joinCanGoBack,
  joinStart,
  joinStep,
  type JoinEvent,
  type JoinState,
} from "./join-organization"

type State = JoinState<string>
type Event = JoinEvent<string>

const events: readonly Event[] = [
  { type: "edited" },
  { type: "invalid" },
  { type: "check" },
  {
    type: "found",
    signIn: "s",
    organization: "team.example.com",
    provider: "idp.example.com",
  },
  { type: "notOrganization" },
  { type: "unreachable" },
  { type: "signIn" },
  { type: "opened", url: "https://idp.example.com/authorize" },
  { type: "signedIn" },
  { type: "failed", reason: "denied" },
  { type: "failed" },
  { type: "back" },
]

const moves: Readonly<Record<string, Readonly<Record<string, string>>>> = {
  address: { edited: "address", invalid: "address", check: "checking" },
  checking: {
    found: "ready",
    notOrganization: "address",
    unreachable: "address",
    back: "address",
  },
  ready: { signIn: "waiting", back: "address" },
  waiting: { opened: "waiting", signedIn: "adding", failed: "ready", back: "ready" },
  adding: { failed: "ready" },
}

function movesWhen(state: State, event: Event): boolean {
  const { step } = state
  if (event.type === "edited") return state.notice !== undefined
  if (event.type === "opened") return step.kind === "waiting" && step.url === undefined
  if (event.type === "signedIn") return step.kind === "waiting" && step.url !== undefined
  return true
}

function key(state: State): string {
  return JSON.stringify(state)
}

function reachable(): State[] {
  const seen = new Map<string, State>([[key(joinStart()), joinStart()]])
  const queue: State[] = [joinStart()]
  for (let state = queue.shift(); state !== undefined; state = queue.shift()) {
    for (const event of events) {
      const next = joinStep(state, event)
      if (!seen.has(key(next))) {
        seen.set(key(next), next)
        queue.push(next)
      }
    }
  }
  return [...seen.values()]
}

function holds(state: State) {
  const { step, notice } = state
  if (notice === undefined) return true
  if (notice.kind === "failed") return step.kind === "ready"
  return step.kind === "address"
}

describe("Join an organization steps", () => {
  const states = reachable()

  it("reaches every step from the start", () => {
    expect(new Set(states.map((state) => state.step.kind))).toEqual(
      new Set(["address", "checking", "ready", "waiting", "adding"]),
    )
  })

  it("[ORGCARD-002|property|only-the-drawn-moves] moves only along the drawn transitions and leaves every other pair untouched", () => {
    for (const state of states) {
      for (const event of events) {
        const next = joinStep(state, event)
        const to = moves[state.step.kind]?.[event.type]
        const label = `${key(state)} --${event.type}-->`
        if (to === undefined || !movesWhen(state, event)) {
          expect(next, label).toBe(state)
          continue
        }
        expect(next, label).not.toBe(state)
        expect(next.step.kind, label).toBe(to)
      }
    }
  })

  it("[ORGCARD-003|property|notices-belong-to-their-step] keeps a notice only where it belongs: address problems on the address step, a failed sign-in on ready", () => {
    for (const state of states) {
      expect(holds(state), key(state)).toBe(true)
      for (const event of events) expect(holds(joinStep(state, event))).toBe(true)
    }
  })

  it("[ORGCARD-002|property|carries-the-organization] carries the organization and its sign-in from ready through waiting and adding and back", () => {
    for (const state of states) {
      for (const event of events) {
        const next = joinStep(state, event)
        if (state.step.kind === "address" || state.step.kind === "checking") continue
        if (next.step.kind === "address" || next.step.kind === "checking") continue
        expect(next.step.signIn).toBe(state.step.signIn)
        expect(next.step.organization).toBe(state.step.organization)
        expect(next.step.provider).toBe(state.step.provider)
      }
    }
  })

  it("[ORGCARD-002|property|a-late-answer-changes-nothing] drops an answer for a step the person already left", () => {
    const ready = joinStep(joinStep(joinStart<string>(), { type: "check" }), events[3]!)
    const back = joinStep(ready, { type: "back" })
    expect(joinStep(back, events[3]!)).toBe(back)
    expect(joinStep(back, { type: "unreachable" })).toBe(back)
    const waiting = joinStep(ready, { type: "signIn" })
    const backToReady = joinStep(waiting, { type: "back" })
    expect(joinStep(backToReady, { type: "signedIn" })).toBe(backToReady)
    expect(joinStep(backToReady, { type: "failed" })).toBe(backToReady)
  })

  it("adds only after the provider page was opened", () => {
    for (const state of states) {
      const next = joinStep(state, { type: "signedIn" })
      if (next.step.kind === "adding" && state.step.kind === "waiting")
        expect(state.step.url).toBeDefined()
    }
  })

  it("offers the back chevron on exactly the steps that have one", () => {
    for (const state of states) {
      const back = joinStep(state, { type: "back" })
      expect(joinCanGoBack(state.step)).toBe(back !== state)
    }
  })
})
