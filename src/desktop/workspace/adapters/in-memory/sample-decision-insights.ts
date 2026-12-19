import type { DecisionInsightsSource } from "../../application/ports"
import {
  helperOff,
  type DecisionDay,
  type DecisionInsights,
  type DecisionTotals,
  type HelperNote,
  type HelperQueue,
  type HelperSettings,
  type ProjectRule,
  type RecentDecision,
  type RuleProposal,
  type RuleQuestion,
  type AgentGuess,
} from "../../model/decision-insights"

const day = 86_400_000

interface SampleProject {
  readonly name: string
  readonly totals: Omit<DecisionTotals, "rules">
  readonly waiting: number
  readonly vision: boolean
  rules: ProjectRule[]
  proposals: RuleProposal[]
  readonly guesses: readonly AgentGuess[]
  readonly nextQuestion?: RuleQuestion
  readonly recent: readonly RecentDecision[]
  own?: HelperSettings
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
        waiting: 2,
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
        waiting: 1,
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
        waiting: 1,
        vision: false,
        rules: [],
        proposals: [],
        guesses: [
          { text: "Whether a fast but messy fix is fine", count: 2 },
          { text: "How long a socket may stay idle", count: 1 },
        ],
        nextQuestion: {
          sessionId: "gateway-rule",
          askId: "gateway-rule-messy",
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
        waiting: 0,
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
  screening: 1,
  answered: [
    {
      sessionId: "helper-sample-layout",
      askId: "helper-layout",
      question: "Keep the invoice layout or match the new receipts?",
      answer: "Match the new receipts",
      why: "Easy to undo, and you picked the newer layout 3 times this week",
      projectName: "payments",
    },
  ],
  returned: [
    {
      sessionId: "helper-sample-lint",
      askId: "helper-lint",
      question: "Fix the lint warning in billing.rs?",
      why: "The agent can decide this itself: the rule says to fix warnings it touches",
    },
  ],
}

const seededDefaults: HelperSettings = {
  screen: true,
  sendBack: true,
  answer: false,
  askWhy: true,
  ruleQuestions: true,
}

export function sampleDecisionInsights({
  now,
}: {
  now: () => number
}): DecisionInsightsSource {
  const projects = seedProjects()
  let notes = [...seededNotes]
  let queue = seededQueue
  let defaults = seededDefaults
  let revision = 0
  const listeners = new Set<() => void>()
  const changed = () => {
    revision += 1
    listeners.forEach((listener) => listener())
  }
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
    rules: each.rules.length,
  })
  const rows = () =>
    [...projects.entries()].map(([projectId, each]) => ({
      projectId,
      name: each.name,
      totals: totalsOf(each),
      waiting: each.waiting,
      vision: each.vision,
    }))
  const sum = (list: readonly DecisionTotals[]): DecisionTotals =>
    list.reduce(
      (all, each) => ({
        decided: all.decided + each.decided,
        byHelper: all.byHelper + each.byHelper,
        against: all.against + each.against,
        sentBack: all.sentBack + each.sentBack,
        guessed: all.guessed + each.guessed,
        predicted: all.predicted + each.predicted,
        rules: all.rules + each.rules,
      }),
      {
        decided: 0,
        byHelper: 0,
        against: 0,
        sentBack: 0,
        guessed: 0,
        predicted: 0,
        rules: 0,
      },
    )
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
      totals: one ? totalsOf(one) : sum(listed.map((each) => each.totals)),
      projects: listed,
      helper: { defaults, ...(one?.own ? { own: one.own } : {}) },
      notes,
      rules: one ? one.rules : [],
      proposals: one ? one.proposals : [],
      guesses: one ? one.guesses : [],
      ...(one?.nextQuestion ? { nextQuestion: one.nextQuestion } : {}),
      recent: one ? one.recent : [],
    }
  }
  return {
    read: (projectId) => Promise.resolve(read(projectId)),
    rules: (projectId) => Promise.resolve(projects.get(projectId)?.rules ?? []),
    queue: () => queue,
    explain: () => {
      changed()
      return Promise.resolve("saved")
    },
    changeRule: (projectId, change) => {
      const one = projects.get(projectId)
      if (!one) return Promise.resolve("refused")
      const at = revision
      switch (change.kind) {
        case "confirm":
          one.rules = [
            {
              id: `rule-${at}`,
              rev: 1,
              text: change.text,
              source: "From your reason, just now",
            },
            ...one.rules,
          ]
          break
        case "accept":
          one.proposals = one.proposals.filter((each) => each.id !== change.proposalId)
          one.rules = [
            {
              id: `rule-${at}`,
              rev: 1,
              text: change.text,
              source: "From your corrections",
            },
            ...one.rules,
          ]
          break
        case "reject":
          one.proposals = one.proposals.filter((each) => each.id !== change.proposalId)
          break
        case "edit":
        case "retire": {
          const rule = one.rules.find((each) => each.id === change.ruleId)
          if (!rule) return Promise.resolve("stale")
          if (rule.rev !== change.baseRev) return Promise.resolve("stale")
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
    setHelper: (projectId, settings) => {
      if (projectId === null) defaults = settings ?? helperOff
      else {
        const one = projects.get(projectId)
        if (!one) return Promise.resolve("refused")
        if (settings) one.own = settings
        else delete one.own
      }
      changed()
      return Promise.resolve("done")
    },
    forgetNote: (noteId) => {
      notes = notes.filter((each) => each.id !== noteId)
      changed()
      return Promise.resolve("done")
    },
    changeAnswer: (_sessionId, askId) => {
      queue = {
        ...queue,
        answered: queue.answered.filter((each) => each.askId !== askId),
      }
      changed()
      return Promise.resolve("sent")
    },
    showAnyway: (_sessionId, askId) => {
      queue = {
        ...queue,
        returned: queue.returned.filter((each) => each.askId !== askId),
      }
      changed()
      return Promise.resolve("sent")
    },
    subscribe: (listener) => {
      listeners.add(listener)
      return () => {
        listeners.delete(listener)
      }
    },
  }
}
