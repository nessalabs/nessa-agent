import { describe, expect, it, vi } from "vitest"
import { SessionErrorCode } from "@nessa/client/internal"
import { losing, refusing } from "@nessa/client/testing"
import type { ScorecardSource } from "../../../scorecard/application/ports"
import { scorecardGateway, type ScorecardCalls } from "./scorecard-gateway"

const RAW_SESSION = "11111111-1111-4111-8111-111111111111"
const NEW_SESSION = "22222222-2222-4222-8222-222222222222"

function fakeChats() {
  return {
    runsOn: (id: string) => ({
      gatewayId: "gw-1",
      rawId: id.replace(/^gw-1:/, ""),
    }),
    knownAs: (gatewayId: string, rawId: string) => `${gatewayId}:${rawId}`,
  }
}

function makeCalls(overrides: Partial<ScorecardCalls["sessions"]> = {}): ScorecardCalls {
  return {
    sessions: {
      getScorecardOverview: vi.fn(async () => ({
        standing: {
          state: "ready" as const,
          isPushed: false,
          stillFailing: "cargo test",
        },
        tests: { state: "failing" as const, command: "cargo test" },
        changes: { additions: 42, deletions: 7 },
        steers: 3,
        toolCalls: 19,
        costMicros: 125_000,
        time: {
          totalMs: 48_000,
          waitedOnYouMs: 12_000,
          longestWait: { ms: 9_500, on: "bash" },
        },
      })),
      listScorecardTools: vi.fn(async () => ({
        items: [
          {
            id: "failing" as const,
            count: 1,
            groups: {
              items: [
                {
                  key: "command:cargo test",
                  kind: "command" as const,
                  target: "cargo test",
                  runs: 3,
                  failures: 2,
                  isFailing: true,
                  latest: {
                    id: "t2:c1",
                    turn: 2,
                    turnText: "Run tests",
                    spot: { turnId: "t2", toolCallId: "c1" },
                    end: { state: "failed" as const, why: "exit_code" as const },
                  },
                },
              ],
              next: "command:cargo test",
              left: 2,
            },
          },
        ],
      })),
      listScorecardMoreTools: vi.fn(async () => ({
        items: [],
      })),
      listScorecardRuns: vi.fn(async () => ({
        items: [
          {
            id: "t2:c1",
            turn: 2,
            turnText: "Run tests",
            spot: { turnId: "t2", toolCallId: "c1" },
            end: { state: "not_run" as const, by: "you" as const },
          },
        ],
      })),
      listScorecardMoreRuns: vi.fn(async () => ({
        items: [],
      })),
      listScorecardRules: vi.fn(async () => ({
        items: [
          {
            id: "r1",
            rev: 2,
            text: "No prose comments",
            state: "told" as const,
            uses: [],
          },
          {
            id: "r2",
            rev: 1,
            text: "Policy goes through Cedar",
            state: "followed" as const,
            uses: [
              {
                id: "u1",
                turn: 1,
                note: "Evaluated via CedarScorecardPolicy",
                spot: { turnId: "t1" },
              },
            ],
          },
        ],
      })),
      listScorecardSteers: vi.fn(async () => ({
        items: [
          {
            id: "st-human",
            kind: "steered" as const,
            origin: { kind: "person" as const, detail: "computer" },
            words: "Use the Cedar policy seam instead",
            atMs: 1_700_000_002_000,
            sessionTitle: "Build scorecard",
            before: "Writing access.rs",
            target:
              "crates/nessa-conversation/src/application/service/scorecard/access.rs",
            after: "Switched to ScorecardPolicyEvaluator",
          },
          {
            id: "st-agent",
            kind: "changed_plan" as const,
            origin: { kind: "agent" as const, detail: "coord-1:turn-4" },
            words: "Split tool extraction under 800 lines",
            atMs: 1_700_000_001_000,
            sentAtMs: 1_700_000_010_000,
            sessionTitle: "Build scorecard",
            before: "Asked: Keep single tools.rs?",
          },
        ],
        next: "st-agent",
        left: 1,
      })),
      listScorecardMoreSteers: vi.fn(async () => ({
        items: [],
      })),
      sendScorecardSteers: vi.fn(async () => ({
        sessionId: NEW_SESSION,
      })),
      ...overrides,
    },
    projects: {
      markSteersEvaluated: vi.fn(async () => ({ marked: 2 })),
    },
  }
}

describe("scorecardGateway", () => {
  it("maps overview fields including null rules and time waits", async () => {
    const calls = makeCalls()
    const source = scorecardGateway({
      connected: async () => calls,
      chats: fakeChats(),
    })

    const res = await source.overview(`gw-1:${RAW_SESSION}`)
    expect(res).toEqual({
      ok: true,
      value: {
        standing: {
          state: "ready",
          isPushed: false,
          stillFailing: "cargo test",
        },
        tests: { state: "failing", command: "cargo test" },
        changes: { additions: 42, deletions: 7 },
        rules: null,
        steers: 3,
        toolCalls: 19,
        costMicros: 125_000,
        time: {
          totalMs: 48_000,
          waitedOnYouMs: 12_000,
          longestWait: { ms: 9_500, on: "bash" },
        },
      },
    })
    expect(calls.sessions.getScorecardOverview).toHaveBeenCalledWith({
      sessionId: RAW_SESSION,
    })
  })

  it("maps tool sections, pagination cursors, not_run runs, and rules", async () => {
    const calls = makeCalls()
    const source = scorecardGateway({
      connected: async () => calls,
      chats: fakeChats(),
    })

    const toolsRes = await source.tools(
      `gw-1:${RAW_SESSION}`,
      { find: "cargo", show: "everything" },
      10,
    )
    expect(toolsRes.ok).toBe(true)
    if (toolsRes.ok) {
      expect(toolsRes.value[0]?.id).toBe("failing")
      expect(toolsRes.value[0]?.count).toBe(1)
      expect(toolsRes.value[0]?.groups.more).toEqual({
        left: 2,
        cursor: "command:cargo test",
      })
    }

    const runsRes = await source.runs(`gw-1:${RAW_SESSION}`, "command:cargo test", 10)
    expect(runsRes).toEqual({
      ok: true,
      value: {
        items: [
          {
            id: "t2:c1",
            turn: 2,
            turnText: "Run tests",
            spot: { turnId: "t2", toolCallId: "c1" },
            end: { state: "not_run", by: "you" },
          },
        ],
        more: null,
      },
    })

    const rulesRes = await source.rules(`gw-1:${RAW_SESSION}`)
    expect(rulesRes.ok).toBe(true)
    if (rulesRes.ok) {
      expect(rulesRes.value.map((r) => [r.id, r.state])).toEqual([
        ["r1", "told"],
        ["r2", "followed"],
      ])
    }
  })

  it("preserves steer origin attribution, filters by origin, omits days for chat scope, and qualifies sent sessionId", async () => {
    const calls = makeCalls()
    const source = scorecardGateway({
      connected: async () => calls,
      chats: fakeChats(),
    })

    const steersRes = await source.steers(
      `gw-1:${RAW_SESSION}`,
      {
        place: "chat",
        kind: "any",
        days: 7,
        isUnsentOnly: false,
        origin: "human",
      },
      20,
    )
    expect(calls.sessions.listScorecardSteers).toHaveBeenCalledWith({
      sessionId: RAW_SESSION,
      ask: {
        place: "session",
        kind: "any",
        isUnsentOnly: false,
        origin: "human",
      },
      limit: 20,
    })
    expect(steersRes.ok).toBe(true)
    if (steersRes.ok) {
      expect(steersRes.value.items[0]?.origin).toEqual({
        kind: "person",
        detail: "computer",
      })
      expect(steersRes.value.items[1]?.origin).toEqual({
        kind: "agent",
        detail: "coord-1:turn-4",
      })
      expect(steersRes.value.items[0]?.chatTitle).toBe("Build scorecard")
      expect(steersRes.value.more).toEqual({ left: 1, cursor: "st-agent" })
    }

    const sendRes = await source.send(`gw-1:${RAW_SESSION}`, {
      requestId: "req-1",
      steerIds: ["st-human"],
      prompt: "Turn these steers into CLAUDE.md rules",
      agentId: "claude",
      place: "chat",
    })
    expect(sendRes).toEqual({
      ok: true,
      value: { sessionId: `gw-1:${NEW_SESSION}` },
    })
    expect(calls.sessions.sendScorecardSteers).toHaveBeenCalledWith(
      {
        sessionId: RAW_SESSION,
        steerIds: ["st-human"],
        prompt: "Turn these steers into CLAUDE.md rules",
        agentId: "claude",
        place: "session",
      },
      { requestId: "req-1" },
    )
  })

  it("translates moved cursor errors to { ok: false, why: 'moved' } and access/method refusals accurately", async () => {
    const calls = makeCalls({
      listScorecardMoreTools: vi.fn(async () => {
        throw refusing(SessionErrorCode.Moved)
      }),
      listScorecardMoreRuns: vi.fn(async () => {
        throw refusing("not_allowed")
      }),
      listScorecardMoreSteers: vi.fn(async () => {
        throw refusing(SessionErrorCode.NotSupported)
      }),
      getScorecardOverview: vi.fn(async () => {
        throw losing()
      }),
    })
    const source = scorecardGateway({
      connected: async () => calls,
      chats: fakeChats(),
    })

    await expect(
      source.moreTools(
        `gw-1:${RAW_SESSION}`,
        { find: "", show: "everything" },
        "command",
        { cursor: "stale-cursor", limit: 20 },
      ),
    ).resolves.toEqual({ ok: false, why: "moved" })
    expect(calls.sessions.listScorecardMoreTools).toHaveBeenCalledWith({
      sessionId: RAW_SESSION,
      ask: { find: "", show: "everything" },
      section: "command",
      after: "stale-cursor",
      limit: 20,
    })

    await expect(
      source.moreRuns(`gw-1:${RAW_SESSION}`, "command:cargo test", {
        cursor: "r1",
        limit: 15,
      }),
    ).resolves.toEqual({ ok: false, why: "denied" })
    expect(calls.sessions.listScorecardMoreRuns).toHaveBeenCalledWith({
      sessionId: RAW_SESSION,
      groupKey: "command:cargo test",
      after: "r1",
      limit: 15,
    })

    await expect(
      source.moreSteers(
        `gw-1:${RAW_SESSION}`,
        { place: "project", kind: "any", days: 30, isUnsentOnly: true },
        { cursor: "s1", limit: 25 },
      ),
    ).resolves.toEqual({ ok: false, why: "not_offered" })
    expect(calls.sessions.listScorecardMoreSteers).toHaveBeenCalledWith({
      sessionId: RAW_SESSION,
      ask: { place: "project", kind: "any", days: 30, isUnsentOnly: true },
      after: "s1",
      limit: 25,
    })

    await expect(source.overview(`gw-1:${RAW_SESSION}`)).resolves.toEqual({
      ok: false,
      why: "unanswered",
    })
  })

  it("[ATRACE-006|test|scorecard-gateway-client-source] satisfies ScorecardSource directly and routes markSteersEvaluated across project and workspace scopes", async () => {
    const calls = makeCalls()
    const source = scorecardGateway({
      connected: async () => calls,
      chats: fakeChats(),
      activeWorkspaceId: () => "gw-1",
      newId: () => "eval-req-1",
    })
    const port: ScorecardSource = source
    const portSteers = await port.steers(
      `gw-1:${RAW_SESSION}`,
      { place: "chat", kind: "any", days: null, isUnsentOnly: false },
      10,
    )
    expect(portSteers.ok).toBe(true)

    await expect(source.markSteersEvaluated(null, ["st-human"])).resolves.toEqual({
      ok: true,
      value: { marked: 2 },
    })
    expect(calls.projects?.markSteersEvaluated).toHaveBeenCalledWith(
      { steerIds: ["st-human"] },
      { requestId: "eval-req-1" },
    )
  })
})
