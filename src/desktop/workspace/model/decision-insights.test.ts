import { expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import {
  agreementCopy,
  agreementCount,
  applyHelperSettingsChange,
  canRetryShowAnyway,
  chartTop,
  emptyHelperQueue,
  joinHelperQueues,
  findProjects,
  fitRuleText,
  hasStaleRuleBasis,
  helperDefault,
  helperFor,
  helperOff,
  inherits,
  suggestsHelperAnswers,
  maxRuleTextBytes,
  percent,
  proposalStale,
  ruleState,
  showAnywayWords,
  type HelperChange,
  type HelperScopeState,
  type ProjectRow,
  type ProjectRule,
  type ShowAnywayAnswer,
} from "./decision-insights"
import {
  acceptedByDefault,
  queueGroups,
  stakesOf,
  waitingDecisions,
  type WaitingDecision,
} from "./waiting-decisions"

const row = (name: string): ProjectRow => ({
  projectId: name,
  name,
  totals: {
    decided: 1,
    byYou: 1,
    byHelper: 0,
    against: 0,
    sentBack: 0,
    guessed: 0,
    predicted: 0,
    rules: 0,
  },
  vision: false,
})

it("[DSCR-007|test|project-filter-search] finds projects by any part of the name, with or without #", () => {
  const projects = ["payments", "release", "gateway", "desktop-app"].map(row)
  expect(findProjects(projects, "").map((each) => each.name)).toHaveLength(4)
  expect(findProjects(projects, "#pay").map((each) => each.name)).toEqual(["payments"])
  expect(findProjects(projects, "  APP ").map((each) => each.name)).toEqual([
    "desktop-app",
  ])
  expect(findProjects(projects, "zzz")).toEqual([])
})

it("[DSCR-008|test|inherited-settings] a project with no settings of its own shows the defaults as inherited", () => {
  const defaults = { ...helperOff, screen: true }
  expect(inherits({ helper: { defaults, rev: 1 } })).toBe(true)
  expect(helperFor({ helper: { defaults, rev: 1 } })).toBe(defaults)
  const own = { ...helperOff, sendBack: true }
  expect(inherits({ helper: { defaults, own, rev: 1 } })).toBe(false)
  expect(helperFor({ helper: { defaults, own, rev: 1 } })).toBe(own)
})

it("[DSCR-006|test|rule-basis-read-live] a rule-based assumption is current only at the revision it names", () => {
  const rules = [{ id: "r", rev: 2, text: "Keep order.", source: "" }]
  expect(ruleState(rules, { id: "r", rev: 2 })).toBe("current")
  expect(ruleState(rules, { id: "r", rev: 1 })).toBe("changed")
  expect(ruleState(rules, { id: "gone", rev: 1 })).toBe("retired")
  expect(
    hasStaleRuleBasis(
      { assumptions: [{ text: "Order", basis: "rule", rule: { id: "r", rev: 2 } }] },
      rules,
    ),
  ).toBe(false)
  expect(
    hasStaleRuleBasis(
      { assumptions: [{ text: "Order", basis: "rule", rule: { id: "r", rev: 1 } }] },
      rules,
    ),
  ).toBe(true)
  expect(
    hasStaleRuleBasis(
      { assumptions: [{ text: "Order", basis: "rule", rule: { id: "gone", rev: 1 } }] },
      rules,
    ),
  ).toBe(true)
  expect(proposalStale({ ruleId: "r", baseRev: 2 }, rules)).toBe(false)
  expect(proposalStale({ ruleId: "r", baseRev: 1 }, rules)).toBe(true)
  expect(proposalStale({ stale: true }, rules)).toBe(true)
})

it("does not infer retirement or staleness from absence when the rule list is truncated", () => {
  const rules = [{ id: "r", rev: 2, text: "Keep order.", source: "" }]
  expect(ruleState(rules, { id: "r", rev: 2 }, true)).toBe("current")
  expect(ruleState(rules, { id: "r", rev: 1 }, true)).toBe("changed")
  expect(ruleState(rules, { id: "omitted", rev: 1 }, false)).toBe("retired")
  expect(ruleState(rules, { id: "omitted", rev: 1 }, true)).toBe("unknown")

  expect(
    hasStaleRuleBasis(
      {
        assumptions: [
          { text: "Omitted", basis: "rule", rule: { id: "omitted", rev: 1 } },
        ],
      },
      rules,
      false,
    ),
  ).toBe(true)
  expect(
    hasStaleRuleBasis(
      {
        assumptions: [
          { text: "Omitted", basis: "rule", rule: { id: "omitted", rev: 1 } },
        ],
      },
      rules,
      true,
    ),
  ).toBe(false)
  expect(
    hasStaleRuleBasis(
      {
        assumptions: [
          { text: "Omitted", basis: "rule", rule: { id: "omitted", rev: 1 } },
          { text: "Changed", basis: "rule", rule: { id: "r", rev: 1 } },
        ],
      },
      rules,
      true,
    ),
  ).toBe(true)

  expect(proposalStale({ ruleId: "omitted", baseRev: 1 }, rules, false)).toBe(true)
  expect(proposalStale({ ruleId: "omitted", baseRev: 1 }, rules, true)).toBe(false)
  expect(proposalStale({ ruleId: "r", baseRev: 1 }, rules, true)).toBe(true)
  expect(proposalStale({ ruleId: "r", baseRev: 2 }, rules, true)).toBe(false)
  expect(proposalStale({ ruleId: "omitted", baseRev: 1, stale: true }, rules, true)).toBe(
    true,
  )
})

it("says how often the helper guessed right in plain counts", () => {
  expect(agreementCopy(0, 0)).toBe("No predictions yet")
  expect(agreementCopy(1, 1)).toBe("Guessed your choice in 1 of 1 decision")
  expect(agreementCopy(1, 2)).toBe("Guessed your choice in 1 of 2 decisions")
  expect(agreementCount(0, 0)).toBe("No predictions yet")
  expect(agreementCount(1, 1)).toBe("1 of 1 decision")
  expect(agreementCount(34, 40)).toBe("34 of 40 decisions")
})

it("offers Show me anyway again only when another try could work", () => {
  expect(
    (Object.keys(showAnywayWords) as ShowAnywayAnswer[]).filter(canRetryShowAnyway),
  ).toEqual(["another-open", "unavailable"])
  expect(canRetryShowAnyway(undefined)).toBe(true)
})

it("scales the chart to a round top and gives no percent of nothing", () => {
  expect(chartTop([])).toBe(4)
  expect(chartTop([{ dayMs: 0, byYou: 3, byHelper: 3 }])).toBe(10)
  expect(chartTop([{ dayMs: 0, byYou: 21, byHelper: 0 }])).toBe(30)
  expect(percent(1, 0)).toBeUndefined()
  expect(percent(1, 3)).toBe(33)
})

it("trims long rule text to valid UTF-8 within 240 bytes", () => {
  const ascii = "a".repeat(280)
  expect(new TextEncoder().encode(fitRuleText(ascii)).length).toBe(maxRuleTextBytes)
  const cjk = "語".repeat(90)
  const fittedCjk = fitRuleText(cjk)
  expect(fittedCjk).toBe("語".repeat(80))
  expect(new TextEncoder().encode(fittedCjk).length).toBe(240)
  const emoji = "🚀".repeat(70)
  const fittedEmoji = fitRuleText(emoji)
  expect(fittedEmoji).toBe("🚀".repeat(60))
  expect(new TextEncoder().encode(fittedEmoji).length).toBe(240)
})

interface UiModelState {
  readonly ruleState: "absent" | "confirmed" | "retired" | "declined"
  readonly ruleRev: number
  readonly proposal:
    | { readonly open: false }
    | { readonly open: true; readonly targetsRule: boolean; readonly baseRev: number }
  readonly ask:
    { readonly open: false } | { readonly open: true; readonly citedRev: number }
  readonly ruleQuestion: "none" | "open"
}

type UiModelEvent =
  | { readonly kind: "confirm" }
  | { readonly kind: "edit"; readonly baseRev: number }
  | { readonly kind: "retire"; readonly baseRev: number }
  | { readonly kind: "decline" }
  | { readonly kind: "propose"; readonly targetsRule: boolean; readonly baseRev: number }
  | { readonly kind: "acceptProposal" }
  | { readonly kind: "rejectProposal" }
  | { readonly kind: "openAsk" }
  | { readonly kind: "closeAsk" }
  | { readonly kind: "openRuleQuestion" }
  | { readonly kind: "confirmRuleQuestion" }
  | { readonly kind: "declineRuleQuestion" }

function confirmedRules(state: UiModelState): readonly ProjectRule[] {
  if (state.ruleState !== "confirmed" || state.ruleRev < 1) return []
  return [{ id: "r1", rev: state.ruleRev, text: "Rule", source: "" }]
}

function stepUiModel(state: UiModelState, event: UiModelEvent, maxRev = 2): UiModelState {
  switch (event.kind) {
    case "confirm":
      if (state.ruleState !== "absent" || state.ruleRev >= maxRev) return state
      return {
        ...state,
        ruleState: "confirmed",
        ruleRev: state.ruleRev + 1,
        ruleQuestion: "none",
      }
    case "edit":
      if (
        state.ruleState !== "confirmed" ||
        event.baseRev !== state.ruleRev ||
        state.ruleRev >= maxRev
      ) {
        return state
      }
      return { ...state, ruleRev: state.ruleRev + 1 }
    case "retire":
      if (
        state.ruleState !== "confirmed" ||
        event.baseRev !== state.ruleRev ||
        state.ruleRev >= maxRev
      ) {
        return state
      }
      return { ...state, ruleState: "retired", ruleRev: state.ruleRev + 1 }
    case "decline":
      if (state.ruleState === "declined" || state.ruleRev >= maxRev) return state
      return {
        ...state,
        ruleState: "declined",
        ruleRev: state.ruleRev + 1,
        ruleQuestion: "none",
      }
    case "propose":
      if (state.proposal.open) return state
      if (event.targetsRule && state.ruleState !== "confirmed") return state
      if (!event.targetsRule && event.baseRev !== 0) return state
      if (event.targetsRule && event.baseRev !== state.ruleRev) return state
      return {
        ...state,
        proposal: {
          open: true,
          targetsRule: event.targetsRule,
          baseRev: event.baseRev,
        },
      }
    case "acceptProposal": {
      if (!state.proposal.open || state.ruleRev >= maxRev) return state
      const rules = confirmedRules(state)
      const isStale = proposalStale(
        {
          ...(state.proposal.targetsRule
            ? { ruleId: "r1", baseRev: state.proposal.baseRev }
            : {}),
        },
        rules,
      )
      if (isStale) return state
      if (!state.proposal.targetsRule && state.ruleState !== "absent") return state
      return {
        ...state,
        ruleState: "confirmed",
        ruleRev: state.ruleRev + 1,
        proposal: { open: false },
        ruleQuestion: "none",
      }
    }
    case "rejectProposal":
      if (!state.proposal.open) return state
      return { ...state, proposal: { open: false } }
    case "openAsk":
      if (state.ask.open || state.ruleState !== "confirmed") return state
      return { ...state, ask: { open: true, citedRev: state.ruleRev } }
    case "closeAsk":
      if (!state.ask.open) return state
      return { ...state, ask: { open: false } }
    case "openRuleQuestion":
      if (state.ruleQuestion === "open" || state.ruleState !== "absent") return state
      return { ...state, ruleQuestion: "open" }
    case "confirmRuleQuestion":
      if (state.ruleQuestion !== "open" || state.ruleRev >= maxRev) return state
      return {
        ...state,
        ruleState: "confirmed",
        ruleRev: state.ruleRev + 1,
        ruleQuestion: "none",
      }
    case "declineRuleQuestion":
      if (state.ruleQuestion !== "open" || state.ruleRev >= maxRev) return state
      return {
        ...state,
        ruleState: "declined",
        ruleRev: state.ruleRev + 1,
        ruleQuestion: "none",
      }
  }
}

it("[PRUL-009|test|ui-basis-and-rule-offer] checks every reachable project-rule UI state via exhaustive BFS", () => {
  const initial: UiModelState = {
    ruleState: "absent",
    ruleRev: 0,
    proposal: { open: false },
    ask: { open: false },
    ruleQuestion: "none",
  }
  const actions: readonly UiModelEvent[] = [
    { kind: "confirm" },
    { kind: "edit", baseRev: 0 },
    { kind: "edit", baseRev: 1 },
    { kind: "edit", baseRev: 2 },
    { kind: "retire", baseRev: 0 },
    { kind: "retire", baseRev: 1 },
    { kind: "retire", baseRev: 2 },
    { kind: "decline" },
    { kind: "propose", targetsRule: false, baseRev: 0 },
    { kind: "propose", targetsRule: true, baseRev: 1 },
    { kind: "propose", targetsRule: true, baseRev: 2 },
    { kind: "acceptProposal" },
    { kind: "rejectProposal" },
    { kind: "openAsk" },
    { kind: "closeAsk" },
    { kind: "openRuleQuestion" },
    { kind: "confirmRuleQuestion" },
    { kind: "declineRuleQuestion" },
  ]
  const result = checkReachable({
    initial,
    actions,
    step: (state, action) => stepUiModel(state, action, 2),
    maxStates: 2_000,
    invariants: [
      {
        name: "NoRuleQuestionAfterDecline",
        check: (state) => state.ruleState !== "declined" || state.ruleQuestion === "none",
      },
      {
        name: "StaleBasisDetected",
        check: (state) => {
          if (!state.ask.open) return true
          const rules = confirmedRules(state)
          const detected = hasStaleRuleBasis(
            {
              assumptions: [
                {
                  text: "Cited rule",
                  basis: "rule",
                  rule: { id: "r1", rev: state.ask.citedRev },
                },
              ],
            },
            rules,
          )
          const expectedStale =
            state.ruleState !== "confirmed" || state.ruleRev !== state.ask.citedRev
          return detected === expectedStale
        },
      },
      {
        name: "StaleProposalNeverApplied",
        check: (state) => {
          if (!state.proposal.open || !state.proposal.targetsRule) return true
          const rules = confirmedRules(state)
          const expectedStale =
            state.ruleState !== "confirmed" || state.ruleRev !== state.proposal.baseRev
          const detected = proposalStale(
            { ruleId: "r1", baseRev: state.proposal.baseRev },
            rules,
          )
          if (detected !== expectedStale) return false
          if (!expectedStale) return true
          const next = stepUiModel(state, { kind: "acceptProposal" }, 2)
          return next.ruleRev === state.ruleRev && next.ruleState === state.ruleState
        },
      },
      {
        name: "NoLostEdit",
        check: (state) => {
          if (state.ruleState !== "confirmed") return true
          const wrongRev = state.ruleRev === 1 ? 2 : 1
          const afterEdit = stepUiModel(state, { kind: "edit", baseRev: wrongRev }, 2)
          const afterRetire = stepUiModel(state, { kind: "retire", baseRev: wrongRev }, 2)
          return (
            afterEdit.ruleRev === state.ruleRev &&
            afterRetire.ruleRev === state.ruleRev &&
            afterRetire.ruleState === "confirmed"
          )
        },
      },
      {
        name: "TruncatedAbsenceNeverInfersRetirement",
        check: (state) => {
          if (state.ask.open) {
            const stale = hasStaleRuleBasis(
              {
                assumptions: [
                  {
                    text: "Cited rule",
                    basis: "rule",
                    rule: { id: "r1", rev: state.ask.citedRev },
                  },
                ],
              },
              [],
              true,
            )
            if (stale) return false
          }
          if (state.proposal.open && state.proposal.targetsRule) {
            const clientStale = proposalStale(
              { ruleId: "r1", baseRev: state.proposal.baseRev },
              [],
              true,
            )
            const serverStale = proposalStale(
              { ruleId: "r1", baseRev: state.proposal.baseRev, stale: true },
              [],
              true,
            )
            if (clientStale || !serverStale) return false
          }
          return true
        },
      },
    ],
  })
  expect(result.truncated).toBe(false)
  expect(result.ok).toBe(true)
  expect(result.visited).toBeGreaterThan(20)

  const sampleDecision = (
    id: string,
    blocking: boolean,
    kind?: "rule",
  ): WaitingDecision => ({
    sessionId: id,
    item: id,
    title: id,
    channelId: "payments",
    agent: "Claude",
    blocking,
    askedAtMs: 1,
    ask: {
      askId: id,
      question: `Q ${id}?`,
      choices: [
        { label: "A", consequence: "A", undo: "easy" },
        { label: "B", consequence: "B", undo: "costly" },
      ],
      recommended: 0,
      reason: "R",
      ...(kind ? { kind } : {}),
    },
  })
  const all = [
    sampleDecision("u", true),
    sampleDecision("r1", true, "rule"),
    sampleDecision("r2", false, "rule"),
    sampleDecision("c", false),
  ]
  const grouped = queueGroups(all)
  expect(grouped.urgent.map((d) => d.item)).toEqual(["u"])
  expect(grouped.ruleQuestions.map((d) => d.item)).toEqual(["r1", "r2"])
  expect(grouped.calm.map((d) => d.item)).toEqual(["c"])
  for (const rq of grouped.ruleQuestions) {
    expect(stakesOf(rq)).toBe(2)
    expect(acceptedByDefault(rq)).toBe(false)
  }
})

it("[DHLP-002|test|screening-hides-from-queue] hides unshown screening asks from Decisions queue until surfaced and orders stakes", () => {
  const screeningSession = {
    id: "s-screen",
    channelId: "payments",
    title: "Screening ask",
    model: { provider: "anthropic", modelId: "claude-sonnet-4" },
    status: "idle" as const,
    startedAt: 1,
    updatedAt: 100,
    preview: "Waiting",
    pinned: false,
    unread: false,
    revision: 1,
    ask: {
      askId: "a".repeat(32),
      question: "Screening now?",
      choices: [
        { label: "A", consequence: "A" },
        { label: "B", consequence: "B" },
      ],
      recommended: 0,
      reason: "R",
      screeningDeadlineMs: 20_100,
    },
  }
  const surfacedSession = {
    ...screeningSession,
    id: "s-shown",
    title: "Surfaced ask",
    status: "needs-you" as const,
    ask: {
      ...screeningSession.ask,
      askId: "b".repeat(32),
      shownAtMs: 5_000,
      screeningDeadlineMs: undefined,
      stakes: "high" as const,
      whyYou: "Irreversible billing schema change.",
    },
  }
  const listed = waitingDecisions([screeningSession, surfacedSession])
  expect(listed.map((d) => d.sessionId)).toEqual(["s-shown"])
  expect(listed[0]?.ask.whyYou).toBe("Irreversible billing schema change.")
  expect(stakesOf(listed[0]!)).toBe(0)
})

it("[DHLP-009|model|helper-settings-bfs] checkReachable proves helper settings, model selection, and the easy-choice level", () => {
  interface HelperBfsState {
    readonly scope: HelperScopeState
    readonly scopedProject: boolean
  }

  const events: readonly { readonly change: HelperChange; readonly stale?: boolean }[] = [
    { change: { kind: "set", key: "screen", on: false } },
    { change: { kind: "set", key: "screen", on: true } },
    { change: { kind: "set", key: "sendBack", on: true } },
    { change: { kind: "set", key: "sendBack", on: false } },
    { change: { kind: "setEasyChoices", easyChoices: "helper", easyAfterSeconds: 300 } },
    { change: { kind: "setEasyChoices", easyChoices: "you", easyAfterSeconds: 60 } },
    { change: { kind: "setModel", agent: "claude", model: "claude-sonnet-4" } },
    { change: { kind: "clearModel" } },
    { change: { kind: "own" } },
    { change: { kind: "inherit" } },
    { change: { kind: "set", key: "sendBack", on: true }, stale: true },
  ]

  for (const scopedProject of [false, true]) {
    const start: HelperBfsState = {
      scope: { defaults: helperDefault, rev: 1 },
      scopedProject,
    }
    const result = checkReachable<HelperBfsState, (typeof events)[number]>({
      initial: start,
      actions: events,
      key: (s) =>
        JSON.stringify({
          d: s.scope.defaults,
          o: s.scope.own ?? null,
          r: Math.min(s.scope.rev, 4),
          p: s.scopedProject,
        }),
      step: (s, ev) => {
        if (s.scope.rev >= 4) return s
        const baseRev = ev.stale ? s.scope.rev - 1 : s.scope.rev
        const out = applyHelperSettingsChange(
          s.scope,
          s.scopedProject,
          ev.change,
          baseRev,
        )
        if (ev.stale) expect(out.status).toBe("stale")
        const written = s.scopedProject ? out.next.own : out.next.defaults
        if (ev.change.kind === "setEasyChoices" && !ev.stale)
          expect(written).toEqual({
            ...helperFor({ helper: s.scope }),
            easyChoices: ev.change.easyChoices,
            easyAfterSeconds: ev.change.easyAfterSeconds,
          })
        return { ...s, scope: out.next }
      },
      invariants: [
        {
          name: "ProjectChangesLeaveTheDefaults",
          check: (s) => !s.scopedProject || s.scope.defaults === helperDefault,
        },
        {
          name: "RevisionMonotonicPositive",
          check: (s) => s.scope.rev >= 1,
        },
        {
          name: "DefaultScopeHasNoOwnOverride",
          check: (s) => s.scopedProject || s.scope.own === undefined,
        },
      ],
    })
    expect(result.ok).toBe(true)
    expect(result.visited).toBeGreaterThan(15)
  }
})

it("[DHLP-014|model|suggests-answering] suggests the helper's answers only after enough right guesses, while it screens", () => {
  const often = { guessed: 16, predicted: 20 }
  expect(suggestsHelperAnswers(helperDefault, often)).toBe(true)
  expect(suggestsHelperAnswers({ ...helperDefault, easyChoices: "you" }, often)).toBe(
    true,
  )
  for (const totals of [
    { guessed: 15, predicted: 20 },
    { guessed: 19, predicted: 19 },
    { guessed: 0, predicted: 0 },
  ])
    expect(suggestsHelperAnswers(helperDefault, totals)).toBe(false)
  expect(suggestsHelperAnswers({ ...helperDefault, screen: false }, often)).toBe(false)
  expect(suggestsHelperAnswers({ ...helperDefault, easyChoices: "helper" }, often)).toBe(
    false,
  )
})

it("[DHLP-010|test|helper-list-says-what-it-knows] lists every gateway's rows together, newest first", () => {
  const row = (askId: string, atMs: number) => ({
    sessionId: "s",
    askId,
    question: "Q?",
    answer: "A",
    why: "W",
    atMs,
  })
  const joined = joinHelperQueues([
    { ...emptyHelperQueue, answered: [row("old", 1)], returned: [row("r2", 2)] },
    { ...emptyHelperQueue, answered: [row("new", 9)], returned: [row("r3", 3)] },
  ])
  expect(joined.answered.map((each) => each.askId)).toEqual(["new", "old"])
  expect(joined.returned.map((each) => each.askId)).toEqual(["r3", "r2"])
})
