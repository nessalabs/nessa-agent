import { describe, expect, it } from "vitest"
import { NessaRpcError, type EnterpriseStatusResult } from "@nessa/client"
import {
  noRead,
  shownRead,
  teamReadReducer,
  type TeamRead,
  type TeamReadEvent,
} from "../../../teams"
import { enterpriseFailure } from "../adapters/enterprise-gateway"
import { enterprisePage, type EnterprisePage } from "./enterprise-page"

const org = (
  organizationId: string,
  yours: boolean,
  state: "joined" | "leaving" | "left" = "joined",
) => ({ organizationId, name: organizationId, state, yours })

function status(
  name: string,
  shape: "ofOne" | "fresh" | "old" | "partial",
): EnterpriseStatusResult {
  const ageMs = shape === "old" ? 12 * 60_000 + 5 : 3 * 60_000 + 59_999
  return {
    enterpriseId: `ent-${name}`,
    name,
    ofOne: shape === "ofOne",
    role: shape === "ofOne" ? "admin" : null,
    organizations:
      shape === "ofOne"
        ? [org("own", true)]
        : [org("own", true), org("other", false, "leaving")],
    complete: shape !== "partial",
    view: {
      revision: 4,
      issuedAtMs: 1_000,
      ageMs,
      maxAgeMs: 600_000,
      fresh: shape !== "old",
    },
  }
}

const answers = [
  status("a1", "ofOne"),
  status("a2", "fresh"),
  status("a3", "old"),
  status("a4", "partial"),
] as const

const errors = [
  new NessaRpcError("enterprise_not_configured", "no link"),
  new NessaRpcError("enterprise_unavailable", "no view yet"),
  new Error("socket closed"),
] as const

type Step =
  | { readonly kind: "ask"; readonly key: string }
  | { readonly kind: "answer"; readonly seq: number; readonly value: number }
  | { readonly kind: "fail"; readonly seq: number; readonly error: number }

const keys = ["a", "b"] as const

function* programs(length: number): Generator<readonly Step[]> {
  function* walk(
    steps: readonly Step[],
    asked: readonly string[],
    open: readonly number[],
  ): Generator<readonly Step[]> {
    yield steps
    if (steps.length === length) return
    for (const key of keys)
      yield* walk(
        [...steps, { kind: "ask", key }],
        [...asked, key],
        [...open, asked.length + 1],
      )
    for (const seq of open) {
      const rest = open.filter((each) => each !== seq)
      for (let value = 0; value < answers.length; value += 1)
        yield* walk([...steps, { kind: "answer", seq, value }], asked, rest)
      for (let error = 0; error < errors.length; error += 1)
        yield* walk([...steps, { kind: "fail", seq, error }], asked, rest)
    }
  }
  yield* walk([], [], [])
}

const retry = () => {}

function event(step: Step): TeamReadEvent<EnterpriseStatusResult> {
  if (step.kind === "ask") return { type: "ask", key: step.key }
  if (step.kind === "answer")
    return { type: "answer", seq: step.seq, value: answers[step.value]! }
  return { type: "fail", seq: step.seq, error: errors[step.error] }
}

function expected(steps: readonly Step[]): EnterprisePage {
  const askedKey: string[] = []
  let key: string | undefined
  let from = 0
  let newest = 0
  let value: EnterpriseStatusResult | undefined
  let failed: unknown
  for (const step of steps) {
    if (step.kind === "ask") {
      askedKey.push(step.key)
      if (step.key !== key) {
        key = step.key
        from = askedKey.length
        value = undefined
        failed = undefined
      }
      continue
    }
    if (step.seq < from || step.seq <= newest) continue
    newest = step.seq
    if (step.kind === "answer") {
      value = answers[step.value]
      failed = undefined
    } else failed = errors[step.error]
  }
  if (value === undefined) {
    if (failed === undefined) return { kind: "reading" }
    if (failed instanceof NessaRpcError && failed.code === "enterprise_not_configured")
      return { kind: "notConfigured" }
    if (failed instanceof NessaRpcError) return { kind: "noView", retry }
    return { kind: "failed", retry }
  }
  const stale = failed === undefined ? {} : { stale: retry }
  if (value.ofOne) return { kind: "ofOne", name: value.name, role: value.role, ...stale }
  const minutes = Math.floor(value.view.ageMs / 60_000)
  return {
    kind: "enterprise",
    name: value.name,
    role: value.role,
    revision: value.view.revision,
    view: value.view.fresh ? { kind: "fresh", minutes } : { kind: "old", minutes },
    organizations: value.organizations,
    complete: value.complete,
    ...stale,
  }
}

describe("Settings › Enterprise", () => {
  it("[ENTORG-015|property|newest-read-shown] shows the newest answer of the gateway it asks now, for every order of asks, answers and refusals up to six steps", () => {
    let checked = 0
    for (const steps of programs(6)) {
      let state: TeamRead<EnterpriseStatusResult> = noRead()
      for (const step of steps) state = teamReadReducer(state, event(step))
      expect(enterprisePage(shownRead(state, retry), enterpriseFailure)).toEqual(
        expected(steps),
      )
      checked += 1
    }
    expect(checked).toBeGreaterThan(10_000)
  })

  it("[ENTORG-015|property|other-gateway-never-shown] after every step, an enterprise on the page is the answer to an ask about the gateway it asks about now", () => {
    for (const steps of programs(6)) {
      let state: TeamRead<EnterpriseStatusResult> = noRead()
      const askedFor: string[] = []
      for (const step of steps) {
        if (step.kind === "ask") askedFor.push(step.key)
        state = teamReadReducer(state, event(step))
        const page = enterprisePage(shownRead(state, retry), enterpriseFailure)
        if (page.kind === "ofOne" || page.kind === "enterprise")
          expect(askedFor[state.shown - 1]).toBe(askedFor.at(-1))
      }
    }
  })

  it("[ENTORG-015|test|view-age] says how old the view is in whole minutes, and that sharing is paused once the gateway says it is too old", () => {
    const page = (shape: "fresh" | "old") =>
      enterprisePage({ kind: "read", value: status("x", shape) }, enterpriseFailure)
    expect(page("fresh")).toMatchObject({ view: { kind: "fresh", minutes: 3 } })
    expect(page("old")).toMatchObject({ view: { kind: "old", minutes: 12 } })
  })
})
