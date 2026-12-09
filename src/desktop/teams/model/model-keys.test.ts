import { describe, expect, it } from "vitest"
import {
  initialModelKeys,
  keyHolder,
  keyReady,
  modelKeysReducer,
  type ModelKeysEvent,
  type ModelKeysState,
} from "./model-keys"

const run = (...events: ModelKeysEvent[]): ModelKeysState =>
  events.reduce(modelKeysReducer, initialModelKeys)

const keyTexts = ["", " sk-one ", "two words", "x".repeat(513), "sk-é"]

function alphabet(state: ModelKeysState): ModelKeysEvent[] {
  const seqs = [state.seq - 1, state.seq, state.seq + 1]
  return [
    { type: "add", provider: "anthropic" },
    { type: "add", provider: "openai" },
    ...keyTexts.map((key): ModelKeysEvent => ({ type: "key", key })),
    { type: "cancel" },
    { type: "save" },
    { type: "clear", provider: "anthropic" },
    { type: "clear", provider: "openai" },
    ...seqs.map((seq): ModelKeysEvent => ({ type: "settled", seq })),
    ...seqs.flatMap((seq): ModelKeysEvent[] => [
      { type: "refused", seq, code: "model_key_rejected" },
      { type: "refused", seq, code: undefined },
    ]),
  ]
}

function reachable(depth: number): Map<string, ModelKeysState> {
  const seen = new Map<string, ModelKeysState>([
    [JSON.stringify(initialModelKeys), initialModelKeys],
  ])
  let frontier = [initialModelKeys]
  for (let step = 0; step < depth; step++) {
    const next: ModelKeysState[] = []
    for (const state of frontier)
      for (const event of alphabet(state)) {
        const after = modelKeysReducer(state, event)
        const id = JSON.stringify(after)
        if (seen.has(id)) continue
        seen.set(id, after)
        next.push(after)
      }
    frontier = next
  }
  return seen
}

describe("model keys section", () => {
  it("says who pays for each provider: this team, the organization, or nobody", () => {
    const read = {
      revision: 3,
      keys: ["openai" as const],
      organizationKeys: ["anthropic" as const],
    }
    expect(keyHolder(read, "openai")).toBe("team")
    expect(keyHolder(read, "anthropic")).toBe("organization")
    expect(keyHolder({ revision: 3, keys: [] }, "anthropic")).toBe("none")
  })

  it("takes only a key the gateway would take: 1 to 512 visible ASCII characters", () => {
    expect(keyReady(" sk-one ")).toBe(true)
    expect(keyReady("")).toBe(false)
    expect(keyReady("two words")).toBe(false)
    expect(keyReady("x".repeat(513))).toBe(false)
    expect(keyReady("sk-é")).toBe(false)
  })

  it("sends a trimmed key once, and a refused key comes back to its sheet with its reason", () => {
    const sending = run(
      { type: "add", provider: "anthropic" },
      { type: "key", key: " sk-one " },
      { type: "save" },
    )
    expect(sending).toEqual({
      kind: "sending",
      change: { kind: "set", provider: "anthropic", key: "sk-one" },
      seq: 1,
    })
    expect(
      modelKeysReducer(sending, { type: "refused", seq: 1, code: "model_key_rejected" }),
    ).toEqual({
      kind: "adding",
      provider: "anthropic",
      key: "sk-one",
      refusal: { code: "model_key_rejected", change: "set", provider: "anthropic" },
      seq: 1,
    })
  })

  it("holds every transition's rules in every state reachable in six steps", () => {
    const states = reachable(6)
    expect(states.size).toBeGreaterThan(40)
    for (const state of states.values())
      for (const event of alphabet(state)) {
        const after = modelKeysReducer(state, event)
        if (state.kind === "sending") {
          const own = "seq" in event && event.seq === state.seq
          const answer = event.type === "settled" || event.type === "refused"
          if (!(own && answer)) expect(after).toBe(state)
          else if (event.type === "settled")
            expect(after).toEqual({ kind: "idle", seq: state.seq })
          else if (state.change.kind === "set")
            expect(after).toMatchObject({
              kind: "adding",
              provider: state.change.provider,
              key: state.change.key,
            })
          else expect(after.kind).toBe("idle")
        }
        if (after.kind === "sending" && state.kind !== "sending") {
          expect(after.seq).toBe(state.seq + 1)
          if (after.change.kind === "set") {
            expect(state.kind).toBe("adding")
            expect(keyReady(after.change.key)).toBe(true)
            expect(after.change.key).toBe(after.change.key.trim())
          } else expect(state.kind).toBe("idle")
        } else expect(after.seq).toBe(state.seq)
        if (after.kind === "idle") expect(JSON.stringify(after)).not.toContain("sk-one")
      }
  })
})
