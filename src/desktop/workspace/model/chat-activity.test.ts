import { describe, expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import {
  buildChatActivityScorecard,
  buildOutcomeSummary,
  buildRuleUsageSummary,
  buildSteerSummary,
  buildTimelineBreakdown,
  buildToolSummary,
  createChatActivityState,
  formatActivityDuration,
  formatContextUsage,
  formatTokenCount,
  formatUsageCost,
  isHumanSteerOrigin,
  largestRemainderShares,
  scorecardOfState,
  steerOriginKinds,
  steerSignalKinds,
  stepChatActivity,
  type ChatActivityEvent,
  type ChatActivityState,
} from "./chat-activity"

describe("chat-activity pure scorecard model", () => {
  it("[ATRACE-005|test|context-usage-live-and-fallback] formatContextUsage formats live context fill, clamps over-limit ratios, and falls back honestly when live usage is unknown", () => {
    const unknownLive = formatContextUsage({
      contextWindowTokens: 200_000,
    })
    expect(unknownLive.trail).toBe("200K context")
    expect(unknownLive.usedTokens).toBeNull()
    expect(unknownLive.limitTokens).toBe(200_000)
    expect(unknownLive.fillPercent).toBeNull()
    expect(unknownLive.fillRatio).toBeNull()
    expect(unknownLive.meterTone).toBe("neutral")
    expect(unknownLive.tokenSummary).toBeNull()
    expect(unknownLive.costText).toBeNull()

    const live = formatContextUsage({
      contextWindowTokens: 200_000,
      usedTokens: 42_000,
      inputTokens: 12_400,
      outputTokens: 1_800,
      reasoningTokens: 600,
      cacheReadTokens: 8_000,
      cost: { amount: 0.049, currency: "USD" },
    })
    expect(live.trail).toBe("42K / 200K context")
    expect(live.usedTokens).toBe(42_000)
    expect(live.limitTokens).toBe(200_000)
    expect(live.fillPercent).toBe(21)
    expect(live.fillRatio).toBeCloseTo(0.21, 5)
    expect(live.meterTone).toBe("neutral")
    expect(live.tokenSummary).toBe("12K in · 1.8K out · 600 reasoning · 8K cached")
    expect(live.tokens.totalTokens).toBe(22_800)
    expect(live.costText).toBe("$0.049")

    const dynamicWindow = formatContextUsage({
      contextWindowTokens: 200_000,
      usedTokens: 920_000,
      sizeTokens: 1_000_000,
      cost: { amount: 1.25, currency: "usd" },
    })
    expect(dynamicWindow.trail).toBe("920K / 1M context")
    expect(dynamicWindow.fillPercent).toBe(92)
    expect(dynamicWindow.meterTone).toBe("bad")
    expect(dynamicWindow.costText).toBe("$1.25")

    const overLimit = formatContextUsage({
      contextWindowTokens: 200_000,
      usedTokens: 245_000,
    })
    expect(overLimit.trail).toBe("245K / 200K context")
    expect(overLimit.fillPercent).toBe(100)
    expect(overLimit.fillRatio).toBe(1)
    expect(overLimit.meterTone).toBe("bad")

    const noWindow = formatContextUsage({
      contextWindowTokens: 0,
      usedTokens: Number.NaN,
    })
    expect(noWindow.trail).toBe("Context unavailable")
    expect(noWindow.fillPercent).toBeNull()

    expect(formatTokenCount(0)).toBe("0")
    expect(formatTokenCount(850)).toBe("850")
    expect(formatTokenCount(1_500)).toBe("1.5K")
    expect(formatTokenCount(999_600)).toBe("1M")
    expect(formatTokenCount(2_000_000)).toBe("2M")
    expect(formatUsageCost({ amount: 0.00004, currency: "USD" })).toBe("<$0.0001")
    expect(formatUsageCost({ amount: 0.0042, currency: "USD" })).toBe("$0.0042")
    expect(formatUsageCost({ amount: 3.5, currency: "credits" })).toBe("3.50 credits")
    expect(formatUsageCost({ amount: -1, currency: "USD" })).toBeNull()
  })

  it("[ATRACE-005|test|timeline-breakdown-conserved] buildTimelineBreakdown and largestRemainderShares group the 6 buckets into 4 ProportionBar segments summing to 100%", () => {
    expect(largestRemainderShares([1, 1, 1, 0], 100)).toEqual([34, 33, 33, 0])
    expect(largestRemainderShares([1, 1, 1, 0], 10_000)).toEqual([3334, 3333, 3333, 0])
    expect(largestRemainderShares([1, 9_999, 0, 0], 100)).toEqual([0, 100, 0, 0])
    expect(largestRemainderShares([1, 9_999, 0, 0], 10_000)).toEqual([1, 9999, 0, 0])
    expect(largestRemainderShares([0, 0, 0, 0], 100)).toEqual([0, 0, 0, 0])

    const empty = buildTimelineBreakdown({
      queueWaitMs: 0,
      toolExecMs: 0,
      waitingOnUserPermissionMs: 0,
      waitingOnUserQuestionMs: 0,
      waitingOnHelperScreeningMs: 0,
      agentComputeMs: 0,
    })
    expect(empty.totalMs).toBe(0)
    expect(empty.totalDurationText).toBe("0s")
    expect(empty.summaryText).toBe("No active time recorded")
    expect(empty.segments.map((segment) => segment.percent)).toEqual([0, 0, 0, 0])
    expect(empty.segments.map((segment) => segment.basisPoints)).toEqual([0, 0, 0, 0])

    const active = buildTimelineBreakdown({
      agentComputeMs: 10_000,
      toolExecMs: 10_000,
      waitingOnUserPermissionMs: 6_000,
      waitingOnUserQuestionMs: 4_000,
      queueWaitMs: 1_500,
      waitingOnHelperScreeningMs: 1_500,
      grossPermissionWaitMs: 8_500,
      grossQuestionWaitMs: 4_000,
    })
    expect(active.totalMs).toBe(33_000)
    expect(active.totalDurationText).toBe("33s")
    expect(active.segments.map((segment) => segment.label)).toEqual([
      "Thinking",
      "Tools",
      "Waiting on you",
      "Queue & screening",
    ])
    const percentSum = active.segments.reduce((sum, segment) => sum + segment.percent, 0)
    const bpsSum = active.segments.reduce((sum, segment) => sum + segment.basisPoints, 0)
    expect(percentSum).toBe(100)
    expect(bpsSum).toBe(10_000)
    expect(active.humanWait).toEqual({
      totalMs: 10_000,
      permissionMs: 6_000,
      questionMs: 4_000,
      grossPermissionMs: 8_500,
      grossQuestionMs: 4_000,
      splitText: "Permissions 6.0s · Questions 4.0s",
    })
    expect(active.queueAndScreening).toEqual({
      totalMs: 3_000,
      queueMs: 1_500,
      helperScreeningMs: 1_500,
      splitText: "Queue 1.5s · Helper screening 1.5s",
    })
    expect(active.segments[2]?.detailText).toContain("Permissions 6.0s · Questions 4.0s")
    expect(active.segments[3]?.detailText).toContain("Queue 1.5s · Helper screening 1.5s")

    expect(formatActivityDuration(50)).toBe("<0.1s")
    expect(formatActivityDuration(4_200)).toBe("4.2s")
    expect(formatActivityDuration(9_960)).toBe("10s")
    expect(formatActivityDuration(185_000)).toBe("3m 5s")
    expect(formatActivityDuration(120_000)).toBe("2m")
    expect(formatActivityDuration(3_720_000)).toBe("1h 2m")
  })

  it("[ATRACE-005|test|tool-reliability-and-thrash] buildToolSummary separates genuine tool faults from user denials and flags thrash streaks", () => {
    const idle = buildToolSummary({
      totalCalls: 0,
      maxCallsInTurn: 0,
      executedCalls: 0,
      faultCalls: 0,
      blockedCalls: 0,
      cancelledCalls: 0,
      maxConsecutiveFailures: 0,
      editOscillations: 0,
    })
    expect(idle.headline).toBe("No tool calls")
    expect(idle.reliabilityPercent).toBeNull()
    expect(idle.badges).toEqual([])
    expect(idle.tone).toBe("neutral")

    const withFault = buildToolSummary({
      totalCalls: 12,
      maxCallsInTurn: 7,
      executedCalls: 12,
      faultCalls: 1,
      blockedCalls: 0,
      cancelledCalls: 0,
      maxConsecutiveFailures: 1,
      editOscillations: 0,
    })
    expect(withFault.headline).toBe("12 calls · max 7/turn · 11/12 ok")
    expect(withFault.faultLabel).toBe("1 failed")
    expect(withFault.blockedLabel).toBeNull()
    expect(withFault.thrashWarnings).toEqual([])
    expect(withFault.hasThrash).toBe(false)
    expect(withFault.tone).toBe("warning")

    const deniedOnly = buildToolSummary({
      totalCalls: 12,
      maxCallsInTurn: 6,
      executedCalls: 9,
      faultCalls: 0,
      blockedCalls: 2,
      cancelledCalls: 1,
      maxConsecutiveFailures: 0,
      editOscillations: 0,
    })
    expect(deniedOnly.headline).toBe("12 calls · max 6/turn · 9/9 ok")
    expect(deniedOnly.reliabilityPercent).toBe(100)
    expect(deniedOnly.faultLabel).toBeNull()
    expect(deniedOnly.blockedLabel).toBe("2 denied")
    expect(deniedOnly.cancelledLabel).toBe("1 stopped")
    expect(deniedOnly.tone).toBe("good")

    const thrashing = buildToolSummary({
      totalCalls: 8,
      maxCallsInTurn: 8,
      executedCalls: 8,
      faultCalls: 3,
      blockedCalls: 0,
      cancelledCalls: 0,
      maxConsecutiveFailures: 3,
      editOscillations: 1,
    })
    expect(thrashing.thrashWarnings).toEqual(["3x repeat failure", "edit loop"])
    expect(thrashing.hasThrash).toBe(true)
    expect(thrashing.tone).toBe("warning")

    const allFailed = buildToolSummary({
      totalCalls: 2,
      maxCallsInTurn: 2,
      executedCalls: 2,
      faultCalls: 2,
      blockedCalls: 0,
      cancelledCalls: 0,
      maxConsecutiveFailures: 2,
      editOscillations: 2,
    })
    expect(allFailed.thrashWarnings).toEqual(["2x repeat failure", "2 edit loops"])
    expect(allFailed.tone).toBe("bad")
  })

  it("[ATRACE-005|test|chat-details-scorecard-and-origin-steers] buildSteerSummary keeps human, agent, workflow, and automation steers separate and guards external keys with Object.hasOwn", () => {
    for (const kind of steerOriginKinds) {
      expect(isHumanSteerOrigin(kind)).toBe(kind === "person" || kind === "grant")
    }
    expect(steerOriginKinds).toHaveLength(11)
    expect(steerSignalKinds).toHaveLength(6)

    const mixed = buildSteerSummary([
      { origin: "person", signal: "mid_turn_steer" },
      { origin: "grant", signal: "stop_reprompt" },
      { origin: "person", signal: "ask_override" },
      { origin: "person", signal: "ask_override", ownWords: true },
      { origin: "agent", signal: "mid_turn_steer", count: 3 },
      { origin: "workflow", signal: "mid_turn_steer", count: 1 },
      { origin: "decision_helper", signal: "mid_turn_steer", count: 1 },
    ])

    expect(mixed.rows.map((row) => ({ group: row.group, label: row.label }))).toEqual([
      { group: "human", label: "You steered 2 · 1 override · 1 in own words" },
      { group: "agent", label: "Agent steered 3" },
      { group: "workflow", label: "Workflow steered 1" },
      { group: "automation", label: "Helper steered 1" },
    ])
    expect(mixed.humanTotal).toBe(4)
    expect(mixed.humanSteers).toBe(2)
    expect(mixed.humanDisagreements).toBe(3)
    expect(mixed.humanOwnWords).toBe(1)
    expect(mixed.agentTotal).toBe(3)
    expect(mixed.workflowTotal).toBe(1)
    expect(mixed.automationTotal).toBe(1)
    expect(mixed.totalSteersAndOverrides).toBe(9)

    const nonHumanOnly = buildSteerSummary([
      { origin: "agent", signal: "mid_turn_steer", count: 4 },
      { origin: "workflow", signal: "change_of_plan", count: 2 },
      { origin: "event", signal: "mid_turn_steer", count: 1 },
      { origin: "auto_pick", signal: "mid_turn_steer", count: 1 },
      { origin: "app", signal: "mid_turn_steer", count: 1 },
      { origin: "plugin", signal: "mid_turn_steer", count: 1 },
      { origin: "nudge", signal: "mid_turn_steer", count: 1 },
      { origin: "internal", signal: "mid_turn_steer", count: 1 },
    ])
    expect(nonHumanOnly.humanTotal).toBe(0)
    expect(nonHumanOnly.humanSteers).toBe(0)
    expect(nonHumanOnly.humanDisagreements).toBe(0)
    expect(nonHumanOnly.agentTotal).toBe(4)
    expect(nonHumanOnly.workflowTotal).toBe(3)
    expect(nonHumanOnly.automationTotal).toBe(5)
    expect(nonHumanOnly.rows.map((row) => row.label)).toEqual([
      "Agent steered 4",
      "Workflow & event steered 3",
      "Helper & automation steered 5",
    ])

    const externalByOrigin = JSON.parse(
      '{"__proto__":99,"constructor":7,"toString":5,"hasOwnProperty":3,"person":2,"agent":1}',
    ) as Readonly<Record<string, number>>
    const fromUntrusted = buildSteerSummary({
      events: [
        { origin: "constructor", signal: "mid_turn_steer", count: 10 },
        { origin: "person", signal: "toString", count: 10 },
        { origin: "person", signal: "ask_override", count: 1 },
      ],
      byOrigin: externalByOrigin,
    })
    expect(fromUntrusted.humanSteers).toBe(2)
    expect(fromUntrusted.humanDisagreements).toBe(3)
    expect(fromUntrusted.agentTotal).toBe(1)
    expect(fromUntrusted.totalSteersAndOverrides).toBe(4)
    expect(fromUntrusted.ignoredEntries).toBeGreaterThanOrEqual(5)
    expect(fromUntrusted.rows.map((row) => row.label)).toEqual([
      "You steered 2 · 1 override",
      "Agent steered 1",
    ])
  })

  it("[ATRACE-005|test|cited-rules-and-outcome] buildRuleUsageSummary deduplicates cited rules and buildOutcomeSummary formats verification, work disposition, and PR status", () => {
    const rulesView = buildRuleUsageSummary(
      [
        { id: "r-order", rev: 2, source: "turn" },
        {
          id: "r-order",
          rev: 2,
          text: "Keep chronological order.",
          count: 2,
          sources: ["helper", "constructor"],
        },
        { id: "r-old", rev: 1, text: "Old migration rule.", source: "ask_owner" },
        { id: "r-retired", rev: 1, text: "Gone rule.", source: "turn" },
      ],
      {
        activeRules: [
          { id: "r-order", rev: 2, text: "Keep chronological order." },
          { id: "r-old", rev: 3, text: "Updated migration rule." },
        ],
        rulesTruncated: false,
      },
    )

    expect(rulesView.uniqueRuleCount).toBe(3)
    expect(rulesView.totalUses).toBe(5)
    expect(rulesView.headline).toBe("3 rules cited · 5 uses")
    expect(rulesView.rules[0]).toEqual({
      id: "r-order",
      rev: 2,
      text: "Keep chronological order.",
      count: 3,
      sources: ["turn", "helper"],
      sourcesLabel: "Replies & Helper",
      trailText: "v2 · 3x",
      basisState: "current",
    })
    expect(rulesView.rules.find((each) => each.id === "r-old")?.basisState).toBe(
      "changed",
    )
    expect(rulesView.rules.find((each) => each.id === "r-old")?.trailText).toBe(
      "v1 · updated",
    )
    expect(rulesView.rules.find((each) => each.id === "r-retired")?.basisState).toBe(
      "retired",
    )

    const truncatedRulesView = buildRuleUsageSummary(
      [{ id: "r-unlisted", rev: 1, text: "Unlisted rule.", source: "turn" }],
      { activeRules: [], rulesTruncated: true },
    )
    expect(truncatedRulesView.rules[0]?.basisState).toBe("unknown")

    const mergedOutcome = buildOutcomeSummary({
      verificationExitCode: 0,
      verificationCommand: "pnpm test",
      workDisposition: "added",
      targetBranch: "main",
      changedFiles: 4,
      pullRequest: {
        number: 412,
        status: "merged",
        title: "Add scorecard",
      },
    })
    expect(mergedOutcome.overallTone).toBe("good")
    expect(mergedOutcome.headline).toBe(
      "Checks passed (exit 0) · Added to main · PR #412 · Merged",
    )

    const revertedAndFailed = buildOutcomeSummary({
      verificationExitCode: 1,
      workDisposition: "manual_revert",
      targetBranch: "main",
      pullRequest: {
        number: 413,
        status: "constructor",
      },
    })
    expect(revertedAndFailed.overallTone).toBe("bad")
    expect(revertedAndFailed.work?.label).toBe("Reverted in git on main")
    expect(revertedAndFailed.work?.tone).toBe("warning")
    expect(revertedAndFailed.pullRequest?.status).toBe("unknown")
    expect(revertedAndFailed.pullRequest?.label).toBe("PR #413")

    const undoneOutcome = buildOutcomeSummary({
      workDisposition: "undone",
    })
    expect(undoneOutcome.overallTone).toBe("warning")
    expect(undoneOutcome.headline).toBe("Undone")

    const composite = buildChatActivityScorecard({
      context: { contextWindowTokens: 200_000, usedTokens: 50_000 },
      timeline: {
        queueWaitMs: 500,
        toolExecMs: 2_500,
        waitingOnUserPermissionMs: 1_000,
        waitingOnUserQuestionMs: 0,
        waitingOnHelperScreeningMs: 0,
        agentComputeMs: 6_000,
      },
      tools: {
        totalCalls: 4,
        maxCallsInTurn: 4,
        executedCalls: 4,
        faultCalls: 0,
        blockedCalls: 0,
        cancelledCalls: 0,
        maxConsecutiveFailures: 0,
        editOscillations: 0,
      },
      steers: [],
      citedRules: [],
      outcome: {},
    })
    expect(composite.context.fillPercent).toBe(25)
    expect(composite.timeline.totalMs).toBe(10_000)
    expect(composite.tools.tone).toBe("good")
    expect(composite.steers.summaryText).toBe("No steers")
    expect(composite.citedRules.headline).toBe("No project rules cited")
    expect(composite.outcome.headline).toBe("No outcome recorded yet")
  })

  it("[ATRACE-005|test|scorecard-state-space-bfs] checkReachable verifies timeline conservation, tool denial isolation, and steer origin partition across reachable session transitions", () => {
    interface BfsNodeState {
      readonly stepCount: number
      readonly activity: ChatActivityState
    }

    const actions: readonly ChatActivityEvent[] = [
      {
        kind: "contextReported",
        usedTokens: 64_000,
        addInputTokens: 20_000,
        addOutputTokens: 4_000,
        cost: { amount: 0.08, currency: "USD" },
      },
      {
        kind: "contextReported",
        usedTokens: 240_000,
        addInputTokens: 90_000,
        addReasoningTokens: 5_000,
      },
      {
        kind: "timelineAdded",
        delta: {
          agentComputeMs: 333,
          toolExecMs: 333,
          waitingOnUserPermissionMs: 334,
        },
      },
      {
        kind: "timelineAdded",
        delta: {
          queueWaitMs: 17,
          waitingOnUserQuestionMs: 29,
          waitingOnHelperScreeningMs: 11,
        },
      },
      {
        kind: "turnToolsSettled",
        dispositions: ["ok", "ok", "blocked", "cancelled"],
      },
      {
        kind: "turnToolsSettled",
        dispositions: ["ok", "fault"],
        consecutiveFailures: 3,
        editOscillations: 1,
      },
      {
        kind: "steerRecorded",
        event: { origin: "person", signal: "mid_turn_steer" },
      },
      {
        kind: "steerRecorded",
        event: { origin: "person", signal: "ask_override", ownWords: true },
      },
      {
        kind: "steerRecorded",
        event: { origin: "agent", signal: "mid_turn_steer" },
      },
      {
        kind: "steerRecorded",
        event: { origin: "workflow", signal: "change_of_plan" },
      },
      {
        kind: "steerRecorded",
        event: { origin: "decision_helper", signal: "mid_turn_steer" },
      },
      {
        kind: "ruleCited",
        citation: { id: "r1", rev: 1, text: "Pin clocks.", source: "turn" },
      },
      {
        kind: "activeRulesUpdated",
        rules: [{ id: "r1", rev: 2, text: "Pin all clocks." }],
      },
      {
        kind: "outcomeUpdated",
        patch: {
          verificationExitCode: 0,
          workDisposition: "added",
          targetBranch: "main",
        },
      },
      {
        kind: "outcomeUpdated",
        patch: {
          verificationExitCode: 1,
          workDisposition: "manual_revert",
        },
      },
    ]

    const maxDepth = 3
    const result = checkReachable<BfsNodeState, ChatActivityEvent>({
      initial: {
        stepCount: 0,
        activity: createChatActivityState(200_000),
      },
      actions: (node) => (node.stepCount >= maxDepth ? [] : actions),
      step: (node, action) => ({
        stepCount: node.stepCount + 1,
        activity: stepChatActivity(node.activity, action),
      }),
      maxStates: 6_000,
      invariants: [
        {
          name: "TimelineConservationAndLargestRemainder",
          check: (node) => {
            const view = scorecardOfState(node.activity).timeline
            const expectedTotal =
              node.activity.timeline.queueWaitMs +
              node.activity.timeline.toolExecMs +
              node.activity.timeline.waitingOnUserPermissionMs +
              node.activity.timeline.waitingOnUserQuestionMs +
              node.activity.timeline.waitingOnHelperScreeningMs +
              node.activity.timeline.agentComputeMs
            if (view.totalMs !== expectedTotal) return false
            const percentSum = view.segments.reduce((s, seg) => s + seg.percent, 0)
            const bpsSum = view.segments.reduce((s, seg) => s + seg.basisPoints, 0)
            if (view.totalMs === 0) return percentSum === 0 && bpsSum === 0
            const zeroSegmentsHaveZeroShare = view.segments.every(
              (seg) =>
                seg.percent >= 0 &&
                seg.basisPoints >= 0 &&
                (seg.ms > 0 || (seg.percent === 0 && seg.basisPoints === 0)),
            )
            return percentSum === 100 && bpsSum === 10_000 && zeroSegmentsHaveZeroShare
          },
        },
        {
          name: "ContextFillClampedOrHonestNull",
          check: (node) => {
            const ctx = scorecardOfState(node.activity).context
            if (node.activity.context.usedTokens === undefined) {
              return (
                ctx.fillPercent === null &&
                ctx.fillRatio === null &&
                ctx.trail === "200K context"
              )
            }
            return (
              ctx.fillPercent !== null &&
              ctx.fillPercent >= 0 &&
              ctx.fillPercent <= 100 &&
              ctx.fillRatio !== null &&
              ctx.fillRatio >= 0 &&
              ctx.fillRatio <= 1
            )
          },
        },
        {
          name: "ToolBlocksExcludedFromFaults",
          check: (node) => {
            const tools = scorecardOfState(node.activity).tools
            if (tools.faultCalls !== node.activity.tools.faultCalls) return false
            if (tools.okCalls + tools.faultCalls !== tools.executedCalls) return false
            if (
              tools.executedCalls + tools.blockedCalls + tools.cancelledCalls !==
              tools.totalCalls
            ) {
              return false
            }
            if (tools.faultCalls === 0 && tools.executedCalls > 0) {
              return tools.reliabilityPercent === 100 && tools.faultLabel === null
            }
            return true
          },
        },
        {
          name: "SteerOriginsPartitionedAndHumanIsolated",
          check: (node) => {
            const steers = scorecardOfState(node.activity).steers
            const sumGroups =
              steers.humanTotal +
              steers.agentTotal +
              steers.workflowTotal +
              steers.automationTotal
            if (sumGroups !== steers.totalSteersAndOverrides) return false
            const expectedHumanSteers = node.activity.steers.filter(
              (ev) =>
                (ev.origin === "person" || ev.origin === "grant") &&
                ev.signal === "mid_turn_steer",
            ).length
            const expectedHumanOwnWords = node.activity.steers.filter(
              (ev) =>
                (ev.origin === "person" || ev.origin === "grant") &&
                ev.signal === "ask_override" &&
                ev.ownWords === true,
            ).length
            return (
              steers.humanSteers === expectedHumanSteers &&
              steers.humanOwnWords === expectedHumanOwnWords &&
              steers.humanDisagreements === expectedHumanSteers &&
              steers.humanTotal === expectedHumanSteers + expectedHumanOwnWords
            )
          },
        },
        {
          name: "CitedRulesDeduplicatedAndOutcomeConsistent",
          check: (node) => {
            const card = scorecardOfState(node.activity)
            const citationCount = node.activity.citedRules.length
            if (citationCount === 0) {
              if (card.citedRules.rules.length !== 0) return false
            } else {
              if (
                card.citedRules.rules.length !== 1 ||
                card.citedRules.totalUses !== citationCount
              ) {
                return false
              }
            }
            if (node.activity.outcome.verificationExitCode === 1) {
              return card.outcome.overallTone === "bad"
            }
            return true
          },
        },
      ],
    })

    expect(result.truncated).toBe(false)
    expect(result.ok).toBe(true)
    expect(result.visited).toBeGreaterThan(500)
  })
})
