import { describe, expect, it } from "vitest"
import type { Channel, SessionSummary } from "../../../workspace/model/workspace-index"
import { selectAgentRows } from "./agents-rows"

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

const byId = (...sessions: SessionSummary[]) =>
  Object.fromEntries(sessions.map((each) => [each.id, each]))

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
