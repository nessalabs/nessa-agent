import { describe, expect, it } from "vitest"
import type { Channel, SessionSummary } from "../../workspace/model/workspace-index"
import { agentRows, currentRow, showsChat, type AgentRow } from "./agents-place"
import { selectAgentRows } from "../adapters/store/agents-rows"

const channel = (id: string, more: Partial<Channel> = {}): Channel => ({
  id,
  name: id,
  sectionId: "s",
  private: false,
  topic: "",
  coordinatorConversationId: `coord-${id}`,
  ...more,
})

const session = (
  id: string,
  channelId: string,
  more: Partial<SessionSummary> = {},
): SessionSummary => ({
  id,
  channelId,
  title: id,
  model: { provider: "anthropic", modelId: "m" },
  status: "idle",
  startedAt: 1,
  updatedAt: 1,
  preview: `${id} said`,
  pinned: false,
  unread: false,
  revision: 1,
  ...more,
})

function mulberry32(seed: number) {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

const byId = (...sessions: SessionSummary[]) =>
  Object.fromEntries(sessions.map((each) => [each.id, each]))

describe("the Agents place's rows", () => {
  const channels = [
    channel("gateway"),
    channel("desktop"),
    channel("release"),
    channel("sdk"),
    channel("cloud", { coordinatorOn: false }),
    channel("docs"),
    channel("default", { coordinatorConversationId: undefined }),
  ]
  const sessions = byId(
    session("coord-gateway", "gateway", { status: "running", updatedAt: 50 }),
    session("coord-desktop", "desktop", { status: "needs-you", updatedAt: 10 }),
    session("coord-release", "release", { unread: true, updatedAt: 30 }),
    session("coord-sdk", "sdk", { updatedAt: 90 }),
    session("coord-cloud", "cloud", { status: "needs-you", updatedAt: 99 }),
    session("thread-1", "gateway", { status: "needs-you", updatedAt: 100 }),
  )

  it("has one row per project coordinator, read in the overview's order", () => {
    const rows = agentRows(channels, sessions, "all")
    expect(rows.map((row) => [row.project, row.group])).toEqual([
      ["desktop", "needsYou"],
      ["gateway", "working"],
      ["release", "finished"],
      ["sdk", "earlier"],
      ["docs", "earlier"],
    ])
  })

  it("leaves out projects whose coordinator is off or not set up, and threads", () => {
    const rows = agentRows(channels, sessions, "all")
    expect(rows.some((row) => row.project === "cloud")).toBe(false)
    expect(rows.some((row) => row.project === "default")).toBe(false)
    expect(rows.some((row) => row.coordinatorId === "thread-1")).toBe(false)
  })

  it("shows a project whose coordinator has not begun, last, with nothing said", () => {
    const docs = agentRows(channels, sessions, "all").find(
      (row) => row.project === "docs",
    )
    expect(docs).toMatchObject({
      begun: false,
      coordinatorId: "coord-docs",
      preview: "",
      status: null,
    })
  })

  it("narrowed to needs you, lists only coordinators that wait on the person", () => {
    expect(agentRows(channels, sessions, "needsYou").map((row) => row.project)).toEqual([
      "desktop",
    ])
  })

  it("makes current the row whose coordinator has focus, and none for a thread", () => {
    const rows = agentRows(channels, sessions, "all")
    expect(currentRow(rows, "coord-release")).toBe("release")
    expect(currentRow(rows, "coord-docs")).toBe("docs")
    expect(currentRow(rows, "thread-1")).toBeNull()
    expect(currentRow(rows, null)).toBeNull()
  })

  it("shows the chat in a narrow window only once a row was chosen and a chat has focus", () => {
    expect(showsChat(false, false, null)).toBe(true)
    expect(showsChat(true, false, "coord-sdk")).toBe(false)
    expect(showsChat(true, true, null)).toBe(false)
    expect(showsChat(true, true, "coord-sdk")).toBe(true)
  })

  it("keeps every rule for any projects, sessions and filter", () => {
    const random = mulberry32(1574)
    const pick = <T>(items: readonly T[]) =>
      items[Math.floor(random() * items.length)] as T
    const statuses: SessionSummary["status"][] = ["idle", "running", "needs-you"]
    for (let run = 0; run < 500; run++) {
      const projects = Array.from({ length: Math.floor(random() * 12) }, () => ({
        on: random() < 0.8,
        begun: random() < 0.7,
        status: pick(statuses),
        unread: random() < 0.5,
        at: Math.floor(random() * 1000),
      }))
      const filter = pick(["all", "needsYou"] as const)
      const focusAt = random() < 0.2 ? null : Math.floor(random() * 12)
      const listed = projects.map((each, index) =>
        channel(`p${index}`, each.on ? {} : { coordinatorOn: false }),
      )
      const held = byId(
        ...projects.flatMap((each, index) =>
          each.begun
            ? [
                session(`coord-p${index}`, `p${index}`, {
                  status: each.status,
                  unread: each.unread,
                  updatedAt: each.at,
                }),
              ]
            : [],
        ),
      )
      const rows = agentRows(listed, held, filter)
      if (filter === "all")
        expect(rows).toHaveLength(projects.filter((each) => each.on).length)
      else for (const row of rows) expect(row.status).toBe("needs-you")
      expect(new Set(rows.map((row) => row.project)).size).toBe(rows.length)
      const rank = { needsYou: 0, working: 1, finished: 2, earlier: 3 }
      for (let index = 1; index < rows.length; index++) {
        const before = rows[index - 1] as AgentRow
        const after = rows[index] as AgentRow
        expect(rank[before.group] <= rank[after.group]).toBe(true)
        if (before.group === after.group)
          expect(before.updatedAt >= after.updatedAt).toBe(true)
      }
      const focused = focusAt === null ? null : `coord-p${focusAt}`
      const current = currentRow(rows, focused)
      if (current !== null) expect(`coord-${current}`).toBe(focused)
      else if (focused !== null)
        expect(rows.some((row) => row.coordinatorId === focused)).toBe(false)
    }
  })
})

describe("the Agents place's selector", () => {
  it("answers the same rows while nothing a row shows changed", () => {
    const channels = [channel("a"), channel("b")]
    const first = {
      workspace: {
        channels,
        sessions: byId(session("coord-a", "a"), session("t", "a")),
      },
    }
    const rows = selectAgentRows(first, "all")
    const streamed = {
      workspace: {
        channels,
        sessions: {
          ...first.workspace.sessions,
          t: session("t", "a", { preview: "more" }),
        },
      },
    }
    expect(selectAgentRows(streamed, "all")).toBe(rows)
    const moved = {
      workspace: {
        channels,
        sessions: {
          ...first.workspace.sessions,
          "coord-a": session("coord-a", "a", { status: "running" }),
        },
      },
    }
    expect(selectAgentRows(moved, "all")).not.toBe(rows)
  })

  it("draws rows for 10,000 sessions by reading only the coordinators", () => {
    const channels = Array.from({ length: 200 }, (_, index) => channel(`p${index}`))
    const sessions: Record<string, SessionSummary> = {}
    for (let index = 0; index < 10_000; index++) {
      const project = `p${index % 200}`
      const id = index < 200 ? `coord-${project}` : `t${index}`
      sessions[id] = session(id, project, { updatedAt: index })
    }
    const started = performance.now()
    const rows = selectAgentRows({ workspace: { channels, sessions } }, "all")
    expect(rows).toHaveLength(200)
    expect(performance.now() - started).toBeLessThan(200)
  })
})
