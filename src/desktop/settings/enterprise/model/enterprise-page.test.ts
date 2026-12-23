import { describe, expect, it } from "vitest"
import { NessaRpcError, type EnterpriseStatusResult } from "@nessa/client/internal"
import { reachableStates } from "../../../model/check-reachable"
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

interface OracleState {
  readonly asked: readonly string[]
  readonly open: readonly number[]
  readonly key: string | undefined
  readonly from: number
  readonly newest: number
  readonly value: number | undefined
  readonly error: number | undefined
}

interface ProductState {
  readonly read: TeamRead<EnterpriseStatusResult>
  readonly oracle: OracleState
}

const initialOracle: OracleState = {
  asked: [],
  open: [],
  key: undefined,
  from: 0,
  newest: 0,
  value: undefined,
  error: undefined,
}

const retry = () => {}

function event(step: Step): TeamReadEvent<EnterpriseStatusResult> {
  if (step.kind === "ask") return { type: "ask", key: step.key }
  if (step.kind === "answer")
    return { type: "answer", seq: step.seq, value: answers[step.value]! }
  return { type: "fail", seq: step.seq, error: errors[step.error] }
}

function stepOracle(oracle: OracleState, step: Step): OracleState {
  if (step.kind === "ask") {
    const asked = [...oracle.asked, step.key]
    const open = [...oracle.open, asked.length]
    if (step.key !== oracle.key) {
      return {
        asked,
        open,
        key: step.key,
        from: asked.length,
        newest: oracle.newest,
        value: undefined,
        error: undefined,
      }
    }
    return { ...oracle, asked, open }
  }
  const open = oracle.open.filter((each) => each !== step.seq)
  if (step.seq < oracle.from || step.seq <= oracle.newest) return { ...oracle, open }
  if (step.kind === "answer") {
    return { ...oracle, open, newest: step.seq, value: step.value, error: undefined }
  }
  return { ...oracle, open, newest: step.seq, error: step.error }
}

function expectedPage(oracle: OracleState): EnterprisePage {
  const value = oracle.value === undefined ? undefined : answers[oracle.value]
  const failed = oracle.error === undefined ? undefined : errors[oracle.error]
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

const explored = reachableStates<ProductState, Step>({
  initial: { read: noRead(), oracle: initialOracle },
  maxDepth: 6,
  maxStates: 50_000,
  key: ({ read, oracle }) =>
    JSON.stringify([
      read.key,
      read.from,
      read.asked,
      read.shown,
      read.value === undefined ? -1 : answers.indexOf(read.value),
      read.failed === undefined
        ? -1
        : errors.indexOf(read.failed as (typeof errors)[number]),
      oracle,
    ]),
  actions: ({ oracle }) => {
    const next: Step[] = keys.map((key) => ({ kind: "ask", key }))
    for (const seq of oracle.open) {
      for (let value = 0; value < answers.length; value += 1)
        next.push({ kind: "answer", seq, value })
      for (let error = 0; error < errors.length; error += 1)
        next.push({ kind: "fail", seq, error })
    }
    return next
  },
  step: ({ read, oracle }, step) => ({
    read: teamReadReducer(read, event(step)),
    oracle: stepOracle(oracle, step),
  }),
})

describe("Settings › Enterprise", () => {
  it("[ENTORG-015|property|newest-read-shown] shows the newest answer of the gateway it asks now, for every order of asks, answers and refusals up to six steps", () => {
    for (const { state } of explored.states) {
      expect(enterprisePage(shownRead(state.read, retry), enterpriseFailure)).toEqual(
        expectedPage(state.oracle),
      )
    }
    expect(explored.visited).toBeGreaterThan(1_000)
  })

  it("[ENTORG-015|property|other-gateway-never-shown] after every step, an enterprise on the page is the answer to an ask about the gateway it asks about now", () => {
    for (const { state } of explored.states) {
      const page = enterprisePage(shownRead(state.read, retry), enterpriseFailure)
      if (page.kind === "ofOne" || page.kind === "enterprise")
        expect(state.oracle.asked[state.read.shown - 1]).toBe(state.oracle.asked.at(-1))
    }
  })

  it("[ENTORG-015|test|view-age] says how old the view is in whole minutes, and that sharing is paused once the gateway says it is too old", () => {
    const page = (shape: "fresh" | "old") =>
      enterprisePage({ kind: "read", value: status("x", shape) }, enterpriseFailure)
    expect(page("fresh")).toMatchObject({ view: { kind: "fresh", minutes: 3 } })
    expect(page("old")).toMatchObject({ view: { kind: "old", minutes: 12 } })
  })
})
