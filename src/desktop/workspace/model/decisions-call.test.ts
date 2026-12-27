import { expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import {
  callClock,
  callIdle,
  callLinesKept,
  callLive,
  callNext,
  callOn,
  voiceFillable,
  voiceMaySend,
  type CallEvent,
  type CallPhase,
  type CallState,
} from "./decisions-call"
import type { OwnerAsk } from "./workspace-index"

const phases: readonly CallPhase[] = [
  "idle",
  "connecting",
  "listening",
  "speaking",
  "dropped",
]
const events: readonly CallEvent[] = [
  { kind: "connecting" },
  { kind: "live", atMs: 0 },
  { kind: "speaking" },
  { kind: "listening" },
  { kind: "line", line: { who: "voice", text: "Hello" } },
  { kind: "dropped", notice: "The call dropped." },
  { kind: "ended" },
]

const stateIn = (phase: CallPhase): CallState => ({
  phase,
  lines: [{ who: "you", text: "Earlier" }],
})

it("[DSCR-002|test|call-transitions] every phase answers every event with a phase the call can be in, and only a live call takes lines", () => {
  for (const phase of phases)
    for (const event of events) {
      const after = callNext(stateIn(phase), event)
      expect(phases).toContain(after.phase)
      if (event.kind === "line")
        expect(after.lines.length).toBe(callLive(stateIn(phase)) ? 2 : 1)
      if (event.kind === "ended") expect(after).toBe(callIdle)
      if (event.kind === "connecting")
        expect(after).toEqual({ phase: "connecting", lines: [] })
      if (event.kind === "live")
        expect(after.phase).toBe(phase === "connecting" ? "listening" : phase)
      if (event.kind === "speaking" || event.kind === "listening")
        expect(after.phase).toBe(
          phase === "listening" || phase === "speaking" ? event.kind : phase,
        )
      if (event.kind === "dropped")
        expect(after.phase).toBe(phase === "idle" ? "idle" : "dropped")
    }
})

it("[DSCR-002|test|call-transitions] keeps only the newest lines", () => {
  let state = callNext(callNext(callIdle, { kind: "connecting" }), {
    kind: "live",
    atMs: 0,
  })
  for (let at = 0; at < callLinesKept + 5; at += 1)
    state = callNext(state, { kind: "line", line: { who: "voice", text: `${at}` } })
  expect(state.lines).toHaveLength(callLinesKept)
  expect(state.lines[0]?.text).toBe("5")
  expect(callOn(state)).toBe(true)
  expect(callOn(callNext(state, { kind: "dropped", notice: "Gone" }))).toBe(false)
})

it("[DSCR-002|test|call-transitions] preserves all reachable call state invariants (BFS)", () => {
  const result = checkReachable<CallState, CallEvent>({
    initial: callIdle,
    actions: events,
    step: (state, event) => callNext(state, event),
    key: (state) =>
      `${state.phase}|${state.startedAtMs ?? ""}|${state.notice ?? ""}|${state.lines.length}`,
    maxStates: 2_000,
    invariants: [
      {
        name: "lines bounded by callLinesKept",
        check: (state) => state.lines.length <= callLinesKept,
      },
      {
        name: "startedAtMs only set while live",
        check: (state) => (state.startedAtMs !== undefined) === callLive(state),
      },
      {
        name: "notice only set when dropped",
        check: (state) => (state.notice !== undefined) === (state.phase === "dropped"),
      },
      {
        name: "idle has no lines",
        check: (state) => state.phase !== "idle" || state.lines.length === 0,
      },
      {
        name: "callLive implies callOn",
        check: (state) => !callLive(state) || callOn(state),
      },
    ],
  })
  expect(result.violation).toBeUndefined()
  expect(result.ok).toBe(true)
  expect(result.truncated).toBe(false)
  expect(result.visited).toBeGreaterThan(10)
})

const ask = (undo: ("easy" | "costly" | "no" | undefined)[]): OwnerAsk => ({
  askId: "a",
  question: "Which?",
  choices: undo.map((each, at) => ({
    label: `Choice ${at}`,
    consequence: "It happens.",
    ...(each ? { undo: each } : {}),
  })),
  recommended: 0,
  reason: "Because.",
})

it("[DSCR-003|test|voice-sends-easy-only] the voice may send only an easy-to-undo choice, never an access ask or a question page, and fills any choice", () => {
  const decision = { page: undefined, ask: ask(["easy", "costly", "no", undefined]) }
  expect([0, 1, 2, 3].map((at) => voiceMaySend(decision, at))).toEqual([
    true,
    false,
    false,
    false,
  ])
  expect([0, 1, 2, 3].map((at) => voiceFillable(decision, at))).toEqual([
    undefined,
    undefined,
    undefined,
    undefined,
  ])
  expect(voiceFillable(decision, 9)).toBe("no-such-choice")
  const access = {
    page: undefined,
    ask: { ...ask(["easy"]), access: { mode: "auto" as const, grants: [] } },
  }
  expect(voiceMaySend(access, 0)).toBe(false)
  expect(voiceFillable(access, 0)).toBe("not-by-voice")
})

it("[REVIEW-010|unit|only-the-person-sends-it] the voice may not send a choice that picks a folder", () => {
  const plain = ask(["easy", "easy"])
  const decision = {
    page: undefined,
    ask: {
      ...plain,
      choices: plain.choices.map((choice, at) =>
        at === 0 ? { ...choice, picks: "folder" as const } : choice,
      ),
    },
  }
  expect([0, 1].map((at) => voiceMaySend(decision, at))).toEqual([false, true])
})

it("shows the call's length in minutes and seconds", () => {
  expect(callClock(undefined, 5_000)).toBe("0:00")
  expect(callClock(1_000, 66_000)).toBe("1:05")
})
