import { describe, expect, it } from "vitest"
import type { Channel } from "../model/workspace-index"
import { defaultModel } from "../model/workspace-index"
import { qualifyEntityId } from "../model/gateway-id"
import { draftHome } from "./usecases/panes"
import {
  channelRuns,
  channelStartsOn,
  gatewayStartsOn,
  initialWorkspace,
  type WorkspaceState,
} from "./workspace-state"

const terra = { provider: "openai", modelId: "gpt-5.6-terra" }
const codexRuns = [{ agent: "codex", model: terra }]
const channel = (id: string, more: Partial<Channel> = {}): Channel => ({
  id,
  name: id,
  sectionId: "s",
  private: false,
  topic: "",
  ...more,
})
const holding = (...channels: Channel[]): WorkspaceState => ({
  ...initialWorkspace,
  channels,
})

describe("where a new session starts", () => {
  it("AGENTSEL-011: a channel a gateway describes starts on its own default, never the window's guess", () => {
    const state = holding(
      channel("listed", { defaults: { model: terra, access: "ask" }, agents: codexRuns }),
      channel("unlisted", { agents: [{ agent: "codex", model: terra }] }),
      channel("sample"),
    )
    expect(channelStartsOn(state, "listed")).toEqual(terra)
    expect(channelStartsOn(state, "unlisted")).toBeUndefined()
    expect(channelStartsOn(state, "sample")).toEqual(defaultModel())
    const elsewhere = holding(
      channel("moved", {
        defaults: { model: terra, access: "ask" },
        agents: [
          {
            agent: "claude",
            model: { provider: "anthropic", modelId: "claude-sonnet-5" },
          },
        ],
      }),
    )
    expect(channelStartsOn(elsewhere, "moved")).toBeUndefined()
  })

  it("AGENTSEL-011: a new project on a gateway starts on its default channel's model, and not before the window holds its channels", () => {
    const box = qualifyEntityId("box", "gateway-conversations")
    const state = holding(
      channel(box, { defaults: { model: terra, access: "ask" }, agents: codexRuns }),
    )
    expect(gatewayStartsOn(state, "box")).toEqual(terra)
    expect(gatewayStartsOn(state, "elsewhere")).toBeUndefined()
    expect(
      gatewayStartsOn(
        holding(channel(qualifyEntityId("box", "made"), { agents: [] })),
        "box",
      ),
    ).toBeUndefined()
  })

  it("AGENTSEL-011: a draft in place of a session keeps its model only where the gateway runs that model's agent", () => {
    const guess = { provider: "anthropic", modelId: "claude-opus-5" }
    const state = holding(
      channel("kiro-only", { agents: [] }),
      channel("codex", {
        defaults: { model: terra, access: "ask" },
        agents: [{ agent: "codex", model: terra }],
      }),
      channel("sample"),
    )
    expect(channelRuns(state, "kiro-only", guess)).toBe(false)
    expect(draftHome(state, { channelId: "kiro-only", model: guess })).toBeUndefined()
    expect(draftHome(state, { channelId: "codex", model: guess })).toEqual({
      channelId: "codex",
    })
    expect(draftHome(state, { channelId: "codex", model: terra })).toEqual({
      channelId: "codex",
      model: terra,
    })
    expect(draftHome(state, { channelId: "sample", model: guess })).toEqual({
      channelId: "sample",
      model: guess,
    })
  })
})
