import { describe, expect, it } from "vitest"
import type { Channel } from "../model/workspace-index"
import { defaultModel } from "../model/workspace-index"
import { LOCAL_GATEWAY_ID, qualifyEntityId } from "../model/gateway-id"
import { fixtureCatalog } from "../adapters/in-memory/fixture-catalog"
import { listedModels } from "../../../test/listed-models"
import {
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
  catalogs: { [LOCAL_GATEWAY_ID]: fixtureCatalog },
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
    expect(channelStartsOn(state, "sample")).toEqual(defaultModel(listedModels()))
    expect(channelStartsOn({ ...state, catalogs: {} }, "sample")).toBeUndefined()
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
})
