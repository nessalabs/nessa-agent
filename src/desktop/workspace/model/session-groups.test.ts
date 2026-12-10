import { describe, expect, it } from "vitest"
import { listedModels } from "../../../test/listed-models"
import type { SessionStatus, SessionSummary } from "./workspace-index"
import {
  branchCap,
  branchSessions,
  channelActivity,
  groupByStatus,
  inView,
  matchesSearch,
  statusCounts,
} from "./session-groups"

function session(
  id: string,
  updatedAt: number,
  status: SessionStatus = "idle",
  extra: Partial<SessionSummary> = {},
): SessionSummary {
  return {
    id,
    channelId: "desktop-app",
    title: `Session ${id}`,
    model: { provider: "anthropic", modelId: "claude-opus-5" },
    status,
    startedAt: updatedAt,
    updatedAt,
    preview: "",
    pinned: false,
    unread: false,
    revision: 1,
    ...extra,
  }
}

describe("grouping by status", () => {
  it("orders the groups Needs you, Running, Earlier, newest first in each, and leaves empty ones out", () => {
    const groups = groupByStatus([
      session("old", 1),
      session("new", 5),
      session("run", 3, "running"),
      session("wait", 2, "needs-you"),
    ])
    expect(groups.map((group) => [group.label, group.sessions.map((s) => s.id)])).toEqual(
      [
        ["Needs you", ["wait"]],
        ["Running", ["run"]],
        ["Earlier", ["new", "old"]],
      ],
    )
    expect(groupByStatus([session("a", 1)]).map((group) => group.id)).toEqual(["idle"])
  })

  it("lists pinned sessions first, under Pinned, and each there only", () => {
    const groups = groupByStatus([
      session("old", 1),
      session("pin-wait", 4, "needs-you", { pinned: true }),
      session("pin-old", 2, "idle", { pinned: true }),
      session("wait", 3, "needs-you"),
    ])
    expect(groups.map((group) => [group.label, group.sessions.map((s) => s.id)])).toEqual(
      [
        ["Pinned", ["pin-wait", "pin-old"]],
        ["Needs you", ["wait"]],
        ["Earlier", ["old"]],
      ],
    )
  })

  it("keeps the channel's coordinator alone at the top, whatever its status, pin or age", () => {
    const sessions = [
      session("new", 5),
      session("coord", 1, "idle", { pinned: true }),
      session("pin", 2, "idle", { pinned: true }),
      session("run", 3, "running"),
    ]
    const groups = groupByStatus(sessions, { coordinatorId: "coord" })
    expect(groups.map((group) => [group.label, group.sessions.map((s) => s.id)])).toEqual(
      [
        ["Coordinator", ["coord"]],
        ["Pinned", ["pin"]],
        ["Running", ["run"]],
        ["Earlier", ["new"]],
      ],
    )
    expect(
      groupByStatus(sessions, { coordinatorId: "coord", runningFirst: false })[0].id,
    ).toBe("coordinator")
    // A coordinator the search left out, or none: no group for it.
    expect(groupByStatus([session("a", 1)], { coordinatorId: "coord" })).toHaveLength(1)
  })

  it("lists running sessions with the rest, newest first, when they are not kept at the top", () => {
    const groups = groupByStatus(
      [session("old", 1), session("run", 3, "running"), session("wait", 2, "needs-you")],
      { runningFirst: false },
    )
    expect(groups.map((group) => [group.label, group.sessions.map((s) => s.id)])).toEqual(
      [
        ["Needs you", ["wait"]],
        ["Sessions", ["run", "old"]],
      ],
    )
  })
})

describe("views and search", () => {
  it("shows a channel's sessions", () => {
    const a = session("a", 1, "running")
    const b = session("b", 1, "idle", { channelId: "sdk" })
    expect(inView(a, { channelId: "desktop-app" })).toBe(true)
    expect(inView(b, { channelId: "desktop-app" })).toBe(false)
  })

  it("searches title, preview, model and agent, ignoring case and spacing", () => {
    const a = session("a", 1, "idle", {
      title: "Rain density",
      preview: "Tuned the far layer",
    })
    const models = listedModels()
    expect(matchesSearch(a, "  ", models)).toBe(true)
    expect(matchesSearch(a, "RAIN", models)).toBe(true)
    expect(matchesSearch(a, "far layer", models)).toBe(true)
    expect(matchesSearch(a, "opus", models)).toBe(true)
    expect(matchesSearch(a, "claude", models)).toBe(true)
    expect(matchesSearch(a, "codex", models)).toBe(false)
  })
})

describe("a channel's branch", () => {
  const many = [1, 2, 3, 4, 5, 6].map((at) => session(`s${at}`, at))

  it("discloses the newest few", () => {
    const { visible, hidden } = branchSessions(many, { showAll: false, shown: new Set() })
    expect(visible.map((s) => s.id)).toEqual(["s6", "s5", "s4"])
    expect(visible).toHaveLength(branchCap)
    expect(hidden).toBe(3)
  })

  it("never hides a session on screen or one waiting on the person", () => {
    const waiting = [...many, session("wait", 0, "needs-you")]
    const { visible, hidden } = branchSessions(waiting, {
      showAll: false,
      shown: new Set(["s1"]),
    })
    expect(visible.map((s) => s.id)).toEqual(["s6", "s5", "s4", "s1", "wait"])
    expect(hidden).toBe(2)
  })

  it("shows every session when asked", () => {
    const { visible, hidden } = branchSessions(many, { showAll: true, shown: new Set() })
    expect(visible).toHaveLength(6)
    expect(hidden).toBe(0)
  })

  it("summarises what waits, runs and is unread", () => {
    expect(
      channelActivity([
        session("a", 1, "needs-you"),
        session("b", 1, "needs-you", { unread: true }),
        session("c", 1, "running"),
      ]),
    ).toEqual({ waiting: 2, running: true, unread: true })
    expect(channelActivity([])).toEqual({ waiting: 0, running: false, unread: false })
  })

  it("counts every session waiting", () => {
    expect(
      statusCounts([
        session("a", 1, "needs-you"),
        session("b", 1, "running"),
        session("c", 1),
      ]),
    ).toEqual({ needsYou: 1 })
  })
})
