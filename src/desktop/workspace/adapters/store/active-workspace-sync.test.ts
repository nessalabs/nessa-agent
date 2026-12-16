import { describe, expect, it } from "vitest"
import { makeDesktopStore } from "../../../store"
import {
  createActiveWorkspaceController,
  type ActiveWorkspaceRegistry,
} from "../../application/active-workspace"
import { createQuestionFlights } from "../../application/question-flights"
import {
  LOCAL_GATEWAY_ID,
  qualifyEntityId,
  type GatewaySnapshot,
} from "../../model/gateway-id"
import type { WorkspaceIndex } from "../../model/workspace-index"
import { fakeSource, summary } from "../../testing"
import { fixtureCatalog } from "../in-memory/fixture-catalog"
import { memoryActiveWorkspaceStore } from "../storage/active-workspace-store"
import {
  followWorkspace,
  loadWorkspace,
  newSession,
  openChannelCreation,
} from "./commands"
import {
  selectActiveGatewayId,
  selectChannels,
  selectListedSessions,
  selectSections,
} from "./selectors"
import { rememberedFilter } from "../storage/remembered-filter"

function gateway(
  gatewayId: string,
  overrides: Partial<GatewaySnapshot> = {},
): GatewaySnapshot {
  return {
    gatewayId,
    label: gatewayId === LOCAL_GATEWAY_ID ? "This Mac" : gatewayId,
    url: gatewayId === LOCAL_GATEWAY_ID ? "local" : `wss://${gatewayId}.example.com`,
    isLocal: gatewayId === LOCAL_GATEWAY_ID,
    status: "connected",
    updatedAtMs: 1,
    ...overrides,
  }
}

function multiWorkspaceIndex(): WorkspaceIndex {
  const orgSectionId = qualifyEntityId("org-acme", "gateway")
  const orgChannelId = qualifyEntityId("org-acme", "proj-acme")
  const orgSessionId = qualifyEntityId("org-acme", "chat-acme")
  const sshSectionId = qualifyEntityId("ssh-box", "gateway")
  const sshChannelId = qualifyEntityId("ssh-box", "proj-ssh")
  const sshSessionId = qualifyEntityId("ssh-box", "chat-ssh")

  return {
    sections: [
      { id: "gateway", name: "This Mac", gatewayId: LOCAL_GATEWAY_ID },
      { id: sshSectionId, name: "devbox", gatewayId: "ssh-box" },
      { id: orgSectionId, name: "Acme", gatewayId: "org-acme" },
    ],
    channels: [
      {
        id: "proj-local",
        name: "local-proj",
        sectionId: "gateway",
        gatewayId: LOCAL_GATEWAY_ID,
        private: false,
        topic: "",
      },
      {
        id: sshChannelId,
        name: "ssh-proj",
        sectionId: sshSectionId,
        gatewayId: "ssh-box",
        private: false,
        topic: "",
      },
      {
        id: orgChannelId,
        name: "acme-proj",
        sectionId: orgSectionId,
        gatewayId: "org-acme",
        private: false,
        topic: "",
      },
    ],
    sessions: [
      { ...summary("chat-local", "proj-local", 1_000), gatewayId: LOCAL_GATEWAY_ID },
      { ...summary(sshSessionId, sshChannelId, 1_000), gatewayId: "ssh-box" },
      { ...summary(orgSessionId, orgChannelId, 1_000), gatewayId: "org-acme" },
    ],
  }
}

describe("active workspace Redux sync and selector scoping", () => {
  it("scopes sections, channels, sessions, new chats, and channel creation to the active workspace", async () => {
    const local = gateway(LOCAL_GATEWAY_ID)
    const ssh = gateway("ssh-box", {
      label: "devbox",
      sshHost: { alias: "devbox", registrationId: "r1" },
    })
    const org = gateway("org-acme", { label: "Acme" })
    const gateways = [local, ssh, org]
    const listeners = new Set<(g: readonly GatewaySnapshot[]) => void>()
    const registry: ActiveWorkspaceRegistry = {
      list: () => gateways,
      organizations: () => [org],
      subscribe(listener) {
        listeners.add(listener)
        listener(gateways)
        return () => listeners.delete(listener)
      },
      async remove() {},
    }
    const activeWorkspace = createActiveWorkspaceController({
      registry,
      store: memoryActiveWorkspaceStore({ chosen: true }),
    })

    const source = fakeSource(multiWorkspaceIndex())
    let ids = 0
    const store = makeDesktopStore({
      workspace: source,
      now: () => 1_000,
      newId: () => `id-${++ids}`,
      measure: () => undefined,
      overviewFilter: rememberedFilter(),
      questionFlights: createQuestionFlights(),
      channels: {
        create: async () => {
          throw new Error("not called")
        },
      },
      activeWorkspace,
    })

    store.dispatch(followWorkspace())
    await store.dispatch(loadWorkspace())
    source.emit({ kind: "catalog", gatewayId: "org-acme", catalog: fixtureCatalog })

    // On This Mac: local + SSH host visible; joined org Acme hidden
    expect(selectActiveGatewayId(store.getState())).toBe(LOCAL_GATEWAY_ID)
    expect(selectSections(store.getState()).map((s) => s.gatewayId)).toEqual([
      LOCAL_GATEWAY_ID,
      "ssh-box",
    ])
    expect(selectChannels(store.getState()).map((c) => c.name)).toEqual([
      "local-proj",
      "ssh-proj",
    ])
    expect(selectListedSessions(store.getState()).map((s) => s.gatewayId)).toEqual([
      LOCAL_GATEWAY_ID,
      "ssh-box",
    ])

    // Switch to Acme: only Acme sections, channels, and sessions visible
    activeWorkspace.switchWorkspace("org-acme")
    expect(selectActiveGatewayId(store.getState())).toBe("org-acme")
    expect(selectSections(store.getState()).map((s) => s.gatewayId)).toEqual(["org-acme"])
    expect(selectChannels(store.getState()).map((c) => c.name)).toEqual(["acme-proj"])
    expect(selectListedSessions(store.getState()).map((s) => s.gatewayId)).toEqual([
      "org-acme",
    ])

    // New chat defaults to a channel in the active workspace (Acme)
    const draftId = store.dispatch(newSession({ fresh: true }))
    expect(draftId).toBeDefined()
    expect(store.getState().workspace.drafts[draftId!]?.channelId).toBe(
      qualifyEntityId("org-acme", "proj-acme"),
    )

    // Channel creation defaults to the active workspace gateway
    store.dispatch(openChannelCreation())
    expect(store.getState().workspace.channelCreation?.draft.gatewayId).toBe("org-acme")

    // Switch back to This Mac
    activeWorkspace.switchWorkspace(LOCAL_GATEWAY_ID)
    expect(selectActiveGatewayId(store.getState())).toBe(LOCAL_GATEWAY_ID)
    expect(selectSections(store.getState()).map((s) => s.gatewayId)).toEqual([
      LOCAL_GATEWAY_ID,
      "ssh-box",
    ])

    activeWorkspace.dispose()
  })
})
