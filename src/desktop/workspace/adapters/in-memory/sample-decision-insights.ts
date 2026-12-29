import type { DecisionInsightsSource } from "../../application/ports"
import {
  allProjectsRules,
  applyHelperSettingsChange,
  helperDefault,
  proposalStale,
  type DecisionDay,
  type DecisionInsights,
  type DecisionTotals,
  type HelperNote,
  type HelperQueue,
  type HelperScopeState,
  type HelperSettings,
  type ProjectRule,
  type RecentDecision,
  type RuleProposal,
  type RuleQuestion,
  type AgentGuess,
} from "../../model/decision-insights"

export const sampleRuleQuestionAskId = "c".repeat(32)

const day = 86_400_000

interface SampleProject {
  readonly name: string
  readonly totals: Omit<DecisionTotals, "rules" | "byYou">
  readonly vision: boolean
  rules: ProjectRule[]
  proposals: RuleProposal[]
  readonly guesses: readonly AgentGuess[]
  readonly nextQuestion?: RuleQuestion
  readonly recent: readonly RecentDecision[]
  own?: HelperSettings | undefined
}

const perDay: readonly (readonly [number, number])[] = [
  [3, 1],
  [2, 0],
  [4, 1],
  [5, 0],
  [2, 1],
  [1, 0],
  [0, 0],
  [4, 1],
  [3, 1],
  [5, 1],
  [2, 0],
  [3, 1],
  [4, 0],
  [2, 1],
]

function seedProjects(): Map<string, SampleProject> {
  return new Map<string, SampleProject>([
    [
      "payments",
      {
        name: "payments",
        totals: {
          decided: 18,
          byHelper: 4,
          against: 5,
          sentBack: 2,
          guessed: 15,
          predicted: 17,
        },
        vision: true,
        rules: [
          {
            id: "pay-order",
            rev: 2,
            text: "Keep the order of money events, even when it costs a day.",
            source: "From 4 decisions · confirmed Dec 12",
          },
          {
            id: "pay-cards",
            rev: 1,
            text: "Never store card data, even briefly.",
            source: "From the payments vision doc",
          },
        ],
        proposals: [
          {
            id: "pay-retry",
            text: "Retry before you alert; page a person only after an hour.",
            source:
              "Proposed after you corrected “Alert on the first failed payout”, Dec 15",
          },
        ],
        guesses: [
          { text: "How long a refund may wait", count: 2 },
          { text: "How billing tables are named", count: 1 },
        ],
        recent: [
          {
            askId: "pay-ledger",
            question: "Move payouts to the new ledger?",
            answer: "Keep both for a month",
            by: "you",
            against: true,
            taught: "Keep the order of money events",
          },
          {
            askId: "pay-alert",
            question: "Alert on the first failed payout?",
            answer: "Retry first, alert after an hour",
            by: "you",
            against: true,
            taught: "Proposed a rule",
          },
          {
            askId: "pay-rename",
            question: "Rename invoice_v2 to invoices?",
            answer: "Yes",
            by: "helper",
            against: false,
          },
          {
            askId: "helper-lint",
            sessionId: "helper-sample-lint",
            question: "Fix the lint warning in billing.rs?",
            answer: "The agent can decide this itself",
            by: "sent-back",
            against: false,
            canShowAnyway: true,
          },
        ],
      },
    ],
    [
      "release",
      {
        name: "release",
        totals: {
          decided: 9,
          byHelper: 1,
          against: 2,
          sentBack: 1,
          guessed: 7,
          predicted: 8,
        },
        vision: true,
        rules: [
          {
            id: "rel-lead",
            rev: 1,
            text: "Lead with where most people read.",
            source: "From 3 decisions · confirmed Dec 2",
          },
        ],
        proposals: [],
        guesses: [],
        recent: [
          {
            askId: "rel-friday",
            question: "Ship 0.8.2 on Friday?",
            answer: "Monday instead",
            by: "you",
            against: true,
            taught: "Said “nobody watches Friday releases”",
          },
          {
            askId: "rel-tag",
            question: "Tag the release from main?",
            answer: "Yes",
            by: "helper",
            against: false,
          },
        ],
      },
    ],
    [
      "gateway",
      {
        name: "gateway",
        totals: {
          decided: 11,
          byHelper: 2,
          against: 3,
          sentBack: 3,
          guessed: 7,
          predicted: 9,
        },
        vision: false,
        rules: [],
        proposals: [],
        guesses: [
          { text: "Whether a fast but messy fix is fine", count: 2 },
          { text: "How long a socket may stay idle", count: 1 },
        ],
        nextQuestion: {
          sessionId: "gateway-rule",
          askId: sampleRuleQuestionAskId,
          question: "When a fix is fast but messy, should agents in #gateway take it?",
        },
        recent: [
          {
            askId: "gw-timeout",
            question: "Patch the socket timeout now or rework the reader?",
            answer: "Rework the reader",
            by: "you",
            against: true,
            taught: "Asked a rule question",
          },
          {
            askId: "gw-tokio",
            question: "Bump tokio to 1.48?",
            answer: "Yes",
            by: "helper",
            against: false,
          },
        ],
      },
    ],
    [
      "desktop-app",
      {
        name: "desktop-app",
        totals: {
          decided: 8,
          byHelper: 1,
          against: 2,
          sentBack: 1,
          guessed: 5,
          predicted: 6,
        },
        vision: true,
        rules: [
          {
            id: "desk-motion",
            rev: 1,
            text: "Motion stays under 300 ms.",
            source: "From the desktop vision doc",
          },
          {
            id: "desk-keys",
            rev: 1,
            text: "No key-hint strips; teach shortcuts in place.",
            source: "From 2 decisions",
          },
        ],
        proposals: [],
        guesses: [],
        recent: [
          {
            askId: "desk-legend",
            question: "Show a key-hint legend under the pill?",
            answer: "No",
            by: "you",
            against: true,
            taught: "No key-hint strips",
          },
        ],
      },
    ],
  ])
}

const seededNotes: readonly HelperNote[] = [
  {
    id: "note-order",
    text: "Picks the slower option when money or data could arrive out of order.",
    source: "From 6 decisions",
  },
  {
    id: "note-friday",
    text: "Does not ship on Fridays.",
    source: "From 2 decisions and a reason you gave",
  },
  {
    id: "note-docs",
    text: "Wants docs written in plain words, examples first.",
    source: "From 3 decisions",
  },
]

const seededQueue: HelperQueue = {
  truncated: false,
  failed: false,
  screening: 1,
  answered: [
    {
      sessionId: "helper-sample-layout",
      askId: "helper-layout",
      question: "Keep the invoice layout or match the new receipts?",
      answer: "Match the new receipts",
      why: "Easy to undo, and you picked the newer layout 3 times this week",
      atMs: 2,
    },
  ],
  returned: [
    {
      sessionId: "helper-sample-lint",
      askId: "helper-lint",
      question: "Fix the lint warning in billing.rs?",
      why: "The agent can decide this itself: the rule says to fix warnings it touches",
      atMs: 1,
    },
  ],
}

const seededDefaults: HelperSettings = { ...helperDefault, sendBack: true }

export function sampleDecisionInsights({
  now,
  answeredIn,
}: {
  now: () => number
  answeredIn?: {
    readonly sessionId: string
    readonly onFollowUp: (listener: (askId: string) => void) => void
  }
}): DecisionInsightsSource {
  const projects = seedProjects()
  let notes = [...seededNotes]
  let queue: HelperQueue = answeredIn
    ? {
        ...seededQueue,
        answered: seededQueue.answered.map((each) => ({
          ...each,
          sessionId: answeredIn.sessionId,
        })),
      }
    : seededQueue
  let defaults = seededDefaults
  const everywhere: Pick<SampleProject, "rules" | "proposals"> = {
    rules: [],
    proposals: [],
  }
  let helperRev = 1
  let revision = 0
  const listeners = new Set<() => void>()
  const changed = () => {
    revision += 1
    listeners.forEach((listener) => listener())
  }
  answeredIn?.onFollowUp((askId) => {
    queue = { ...queue, answered: queue.answered.filter((each) => each.askId !== askId) }
    changed()
  })
  const days = (): DecisionDay[] => {
    const today = Math.floor(now() / day) * day
    return perDay.map(([you, helper], at) => ({
      dayMs: today - (perDay.length - 1 - at) * day,
      byYou: you,
      byHelper: helper,
    }))
  }
  const totalsOf = (each: SampleProject): DecisionTotals => ({
    ...each.totals,
    byYou: each.totals.decided - each.totals.byHelper,
    rules: each.rules.length + everywhere.rules.length,
  })
  const rows = () =>
    [...projects.entries()].map(([projectId, each]) => ({
      projectId,
      name: each.name,
      totals: totalsOf(each),
      vision: each.vision,
    }))
  const sum = (list: readonly DecisionTotals[]): DecisionTotals =>
    list.reduce(
      (all, each) => ({
        decided: all.decided + each.decided,
        byYou: all.byYou + each.byYou,
        byHelper: all.byHelper + each.byHelper,
        against: all.against + each.against,
        sentBack: all.sentBack + each.sentBack,
        guessed: all.guessed + each.guessed,
        predicted: all.predicted + each.predicted,
        rules: all.rules + each.rules,
      }),
      {
        decided: 0,
        byYou: 0,
        byHelper: 0,
        against: 0,
        sentBack: 0,
        guessed: 0,
        predicted: 0,
        rules: 0,
      },
    )
  const helperOf = (one: SampleProject | undefined): HelperScopeState => ({
    defaults,
    rev: helperRev,
    ...(one?.own ? { own: one.own } : {}),
  })
  const read = (projectId: string | null): DecisionInsights => {
    const one = projectId === null ? undefined : projects.get(projectId)
    const listed = rows()
    return {
      projectId: one ? projectId : null,
      days: one
        ? days().map((each, at) => ({
            ...each,
            byYou: Math.max(0, each.byYou - (at % 3)),
            byHelper: at % 4 === 0 ? each.byHelper : 0,
          }))
        : days(),
      totals: one
        ? totalsOf(one)
        : {
            ...sum(listed.map((each) => each.totals)),
            rules: [everywhere, ...projects.values()].reduce(
              (all, each) => all + each.rules.length,
              0,
            ),
          },
      projects: listed,
      helper: helperOf(one),
      notes,
      proposals: one ? one.proposals : [],
      guesses: one ? one.guesses : [],
      ...(one?.nextQuestion ? { nextQuestion: one.nextQuestion } : {}),
      recent: one ? one.recent : [],
    }
  }
  return {
    read: (projectId) => Promise.resolve(read(projectId)),
    rules: (projectId) =>
      Promise.resolve({
        rules:
          projectId === null
            ? everywhere.rules
            : [...(projects.get(projectId)?.rules ?? []), ...everywhere.rules],
        truncated: false,
      }),
    queue: () => queue,
    readQueueAgain: () => {},
    explain: () => {
      changed()
      return Promise.resolve("saved")
    },
    changeRule: (projectId, change) => {
      const forAll = projectId === null || projectId === allProjectsRules
      const one = forAll ? everywhere : projects.get(projectId)
      if (!one) return Promise.resolve("refused")
      const at = revision
      switch (change.kind) {
        case "confirm":
          one.rules = [
            {
              id: `rule-${at}`,
              rev: 1,
              text: change.text,
              source: change.from
                ? "From your reason, just now"
                : forAll
                  ? "Your rule"
                  : "Project rule",
              ...(forAll ? { allProjectsId: allProjectsRules } : {}),
              ...(change.from ? { from: change.from } : {}),
            },
            ...one.rules,
          ]
          break
        case "accept": {
          const found = one.proposals.find((each) => each.id === change.proposalId)
          if (found && proposalStale(found, one.rules)) {
            changed()
            return Promise.resolve("stale")
          }
          if (
            change.ruleId !== undefined &&
            change.baseRev !== undefined &&
            proposalStale({ ruleId: change.ruleId, baseRev: change.baseRev }, one.rules)
          ) {
            changed()
            return Promise.resolve("stale")
          }
          one.proposals = one.proposals.filter((each) => each.id !== change.proposalId)
          if (change.ruleId !== undefined) {
            one.rules = one.rules.map((each) =>
              each.id === change.ruleId
                ? {
                    ...each,
                    rev: each.rev + 1,
                    text: change.text,
                    source: "From your corrections",
                  }
                : each,
            )
          } else {
            one.rules = [
              {
                id: `rule-${at}`,
                rev: 1,
                text: change.text,
                source: "From your corrections",
              },
              ...one.rules,
            ]
          }
          break
        }
        case "reject":
          one.proposals = one.proposals.filter((each) => each.id !== change.proposalId)
          break
        case "decline":
          if (change.ruleId !== undefined) {
            one.rules = one.rules.filter((each) => each.id !== change.ruleId)
          }
          break
        case "edit":
        case "retire": {
          const rule = one.rules.find((each) => each.id === change.ruleId)
          if (!rule || rule.rev !== change.baseRev) {
            changed()
            return Promise.resolve("stale")
          }
          one.rules =
            change.kind === "retire"
              ? one.rules.filter((each) => each.id !== change.ruleId)
              : one.rules.map((each) =>
                  each.id === change.ruleId
                    ? {
                        ...each,
                        rev: each.rev + 1,
                        text: change.text,
                        source: "Edited by you",
                      }
                    : each,
                )
          break
        }
      }
      changed()
      return Promise.resolve("done")
    },
    helper: (projectId) =>
      Promise.resolve(helperOf(projectId === null ? undefined : projects.get(projectId))),
    setHelper: (projectId, change, baseRev) => {
      const one = projectId === null ? undefined : projects.get(projectId)
      if (projectId !== null && !one) return Promise.resolve({ status: "refused" })
      const { status, next } = applyHelperSettingsChange(
        helperOf(one),
        one !== undefined,
        change,
        baseRev,
      )
      if (status === "done") {
        defaults = next.defaults
        helperRev = next.rev
        if (one) one.own = next.own
      }
      if (status !== "refused") changed()
      return Promise.resolve(status === "done" ? { status, helper: next } : { status })
    },
    forgetNote: (noteId) => {
      const found = notes.some((each) => each.id === noteId)
      notes = notes.filter((each) => each.id !== noteId)
      changed()
      return Promise.resolve(found ? "done" : "gone")
    },
    showAnyway: (_sessionId, askId) => {
      queue = {
        ...queue,
        returned: queue.returned.filter((each) => each.askId !== askId),
      }
      changed()
      return Promise.resolve({ answer: "shown", askId })
    },
    subscribe: (listener) => {
      listeners.add(listener)
      return () => {
        listeners.delete(listener)
      }
    },
  }
}
