import { describe, expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import {
  defaultsReducer,
  idleDefaults,
  shownModel,
  type DefaultsEvent,
  type DefaultsState,
} from "./project-defaults"

const opus = { provider: "anthropic", modelId: "opus" }
const gpt = { provider: "openai", modelId: "gpt" }

const events = (state: DefaultsState): readonly DefaultsEvent[] => [
  { type: "pick", model: opus },
  { type: "pick", model: gpt },
  ...[state.seq - 1, state.seq].flatMap((seq) => [
    { type: "saved" as const, seq },
    { type: "refused" as const, seq, failure: "invalid" as const },
  ]),
]

describe("project defaults", () => {
  it("[PROJDEF-004|property|older-answer-dropped] only the newest pick's answer settles it", () => {
    const result = checkReachable<DefaultsState, DefaultsEvent>({
      initial: idleDefaults,
      actions: events,
      step: defaultsReducer,
      maxDepth: 6,
      invariants: [
        {
          name: "an answer to an older pick changes nothing",
          check: (state, path) => {
            const last = path.at(-1)
            if (!last || last.type === "pick") return true
            const before = path.slice(0, -1).reduce(defaultsReducer, idleDefaults)
            return last.seq === before.seq || state === before
          },
        },
        {
          name: "saving shows the pick, otherwise what is stored",
          check: (state) =>
            state.kind === "saving"
              ? shownModel(state, gpt) === state.model
              : shownModel(state, gpt) === gpt,
        },
      ],
    })
    expect(result.ok).toBe(true)
  })

  it("[PROJDEF-004|unit|newest-pick-wins] a slow answer to the first pick leaves the second saving", () => {
    const first = defaultsReducer(idleDefaults, { type: "pick", model: opus })
    const second = defaultsReducer(first, { type: "pick", model: gpt })
    const late = defaultsReducer(second, { type: "saved", seq: first.seq })
    expect(late).toEqual({ kind: "saving", seq: 2, model: gpt })
    expect(defaultsReducer(late, { type: "saved", seq: 2 })).toEqual({
      kind: "idle",
      seq: 2,
    })
  })
})
