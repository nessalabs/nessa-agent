import { describe, expect, it } from "vitest"
import { checkReachable, type Invariant } from "../../desktop/model/check-reachable"
import {
  codeReducer,
  makingCode,
  type CodeEvent as Event,
  type CodeState as State,
  type Refused,
} from "./recovery-code"

type CodeEvent = Event<string>
type CodeState = State<string>

type Reduce = (state: CodeState, event: CodeEvent) => CodeState
interface Call {
  readonly attempt: number
  readonly kind: "make" | "confirm"
  readonly code: string
}
interface World {
  readonly window: CodeState
  readonly calls: readonly Call[]
  readonly made: number
  readonly kept: readonly string[]
  readonly resent: boolean
  readonly saved: readonly string[]
}
type Step = "saved" | "show_again" | "typed_back" | "make_again" | `${string}:${number}`

const refusals: Readonly<Record<string, Refused>> = {
  typo: "mistyped",
  gone: "gone",
  lost: "unsure",
}
const start: World = {
  window: makingCode(),
  calls: [{ attempt: 1, kind: "make", code: "" }],
  made: 0,
  kept: [],
  resent: false,
  saved: [],
}
const onScreen = ({ step }: CodeState) => ("code" in step ? step.code : undefined)

function world(reduce: Reduce) {
  const press = (state: World, event: CodeEvent): World => {
    const window = reduce(state.window, event)
    const shown = onScreen(state.window)
    const saved =
      event.kind === "saved" && window !== state.window && shown !== undefined
        ? [...state.saved, shown]
        : state.saved
    const { attempt, step } = window
    const calls =
      step === state.window.step
        ? state.calls
        : step.kind === "making"
          ? [...state.calls, { attempt, kind: "make" as const, code: "" }]
          : step.kind === "confirming"
            ? [...state.calls, { attempt, kind: "confirm" as const, code: step.code }]
            : state.calls
    return {
      ...state,
      window,
      saved,
      calls,
      resent:
        state.resent ||
        (calls !== state.calls &&
          step.kind === "confirming" &&
          state.kept.includes(step.code)),
    }
  }
  const step = (state: World, action: Step): World | undefined => {
    const [what = "", at] = action.split(":")
    if (at === undefined) {
      const next = press(state, { kind: action } as CodeEvent)
      return next.window === state.window ? undefined : next
    }
    const call = state.calls[Number(at)]
    if (!call) return undefined
    const calls = state.calls.filter((_, index) => index !== Number(at))
    const { attempt } = call
    if (what === "yes" || what === "lost-after") {
      const code = `code-${state.made + 1}`
      const next =
        call.kind === "make"
          ? { ...state, calls, made: state.made + 1 }
          : { ...state, calls, kept: [...state.kept, call.code] }
      const answer: CodeEvent =
        what === "lost-after"
          ? {
              kind: "refused",
              attempt,
              means: call.kind === "make" ? "gone" : "unsure",
              failure: "lost",
            }
          : call.kind === "make"
            ? { kind: "made", attempt, code }
            : { kind: "taken", attempt }
      return { ...next, window: reduce(state.window, answer) }
    }
    const means = refusals[what]
    return means === undefined
      ? undefined
      : {
          ...state,
          calls,
          window: reduce(state.window, {
            kind: "refused",
            attempt,
            means,
            failure: what,
          }),
        }
  }
  const actions = (state: World): readonly Step[] => [
    "saved",
    "show_again",
    "typed_back",
    ...(state.window.attempt < 3 ? (["make_again"] as const) : []),
    ...state.calls.flatMap((_, at) =>
      ["yes", "typo", "gone", "lost", "lost-after"].map((how): Step => `${how}:${at}`),
    ),
  ]
  const invariants: readonly Invariant<World, Step>[] = [
    {
      name: "confirmed only when the gateway took a code the person saved",
      check: ({ window, kept, saved }) =>
        window.step.kind !== "confirmed" ||
        (kept.length > 0 && kept.every((code) => saved.includes(code))),
    },
    {
      name: "a code whose confirmation may have been taken is not sent again",
      check: ({ resent }) => !resent,
    },
    {
      name: "one call at a time",
      check: ({ calls }) => calls.length <= 1,
    },
    {
      name: "a finished step holds no code",
      check: ({ window }) =>
        !["confirmed", "unsure", "failed", "making"].includes(window.step.kind) ||
        onScreen(window) === undefined,
    },
  ]
  return checkReachable<World, Step>({
    initial: start,
    actions,
    step,
    invariants,
    key: ({ saved, ...state }) => JSON.stringify([state, [...new Set(saved)].sort()]),
  })
}

describe("keeping a recovery code", () => {
  it("[VAULTSCREEN-001|test|every-order] holds its rules in every order of answers and presses", () => {
    const result = world(codeReducer)
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
  })

  it("[VAULTSCREEN-001|test|skips-typing-is-caught] fails when saving alone is enough", () => {
    const skips: Reduce = (state, event) =>
      event.kind === "saved" && state.step.kind === "shown"
        ? { ...state, step: { kind: "confirmed" } }
        : codeReducer(state, event)
    expect(world(skips).violation).toBeDefined()
  })

  it("[VAULTSCREEN-002|test|resend-is-caught] fails when a lost confirmation goes back to typing", () => {
    const resends: Reduce = (state, event) =>
      event.kind === "refused" && state.step.kind === "confirming"
        ? { ...state, step: { kind: "typing", code: state.step.code } }
        : codeReducer(state, event)
    expect(world(resends).violation).toBeDefined()
  })

  it("[VAULTSCREEN-001|test|old-answer-is-caught] an answer to an earlier attempt changes nothing", () => {
    const failed = codeReducer(makingCode(), {
      kind: "refused",
      attempt: 1,
      means: "gone",
      failure: "busy",
    })
    const again = codeReducer(failed, { kind: "make_again" })
    expect(codeReducer(again, { kind: "made", attempt: 1, code: "old" })).toBe(again)
    expect(again).toEqual(makingCode(2))
  })

  it("[VAULTSCREEN-002|test|confirms-once] ignores a second press while the first is answered", () => {
    let state = codeReducer(makingCode(), { kind: "made", attempt: 1, code: "one" })
    state = codeReducer(state, { kind: "saved" })
    const confirming = codeReducer(state, { kind: "typed_back" })
    expect(codeReducer(confirming, { kind: "typed_back" })).toBe(confirming)
  })
})
