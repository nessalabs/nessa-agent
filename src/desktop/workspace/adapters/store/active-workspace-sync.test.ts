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
import { fakeSource, summary, silentChatActs } from "../../testing"
import { fixtureCatalog } from "../in-memory/fixture-catalog"
import { memoryActiveWorkspaceStore } from "../storage/active-workspace-store"
import {
  followWorkspace,
  loadWorkspace,
  newSession,
  openChannelCreation,
  openSession,
  terminalsListed,
} from "./commands"
import {
  selectActiveGatewayId,
  selectChannels,
  selectFocusedSessionId,
  selectGlance,
  selectListedSessions,
  selectPanes,
  selectSections,
  selectStatusCounts,
  selectView,
} from "./selectors"
import { rememberedFilter } from "../storage/remembered-filter"
import { terminalsById, type TerminalEntry } from "../../model/terminal"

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

function makeTerminalAgent(
  id: string,
  channelId: string,
  gatewayId: string,
): TerminalEntry {
  return {
    id,
    title: `agent-${id}`,
    kind: "shell",
    channelId,
    requestId: `req-${id}`,
    folder: "/tmp",
    shell: "zsh",
    runsOn: gatewayId === LOCAL_GATEWAY_ID ? "here" : gatewayId,
    startedAtMs: 1_000,
    state: "running",
    gatewayId,
    programStatus: {
      state: "blocked",
      kind: "permission",
      app: "claude",
      updatedAtMs: 1_000,
    },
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
      reconnect: () => {},
      async remove() {},
    }
    const activeWorkspace = createActiveWorkspaceController({
      registry,
      store: memoryActiveWorkspaceStore(),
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
      chatActs: silentChatActs,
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

    activeWorkspace.switchWorkspace("org-acme")
    expect(selectActiveGatewayId(store.getState())).toBe("org-acme")
    expect(selectSections(store.getState()).map((s) => s.gatewayId)).toEqual(["org-acme"])
    expect(selectChannels(store.getState()).map((c) => c.name)).toEqual(["acme-proj"])
    expect(selectListedSessions(store.getState()).map((s) => s.gatewayId)).toEqual([
      "org-acme",
    ])

    const draftId = store.dispatch(newSession({ fresh: true }))
    expect(draftId).toBeDefined()
    expect(store.getState().workspace.drafts[draftId!]?.channelId).toBe(
      qualifyEntityId("org-acme", "proj-acme"),
    )

    store.dispatch(openChannelCreation())
    expect(store.getState().workspace.channelCreation?.draft.gatewayId).toBe("org-acme")

    activeWorkspace.switchWorkspace(LOCAL_GATEWAY_ID)
    expect(selectActiveGatewayId(store.getState())).toBe(LOCAL_GATEWAY_ID)
    expect(selectSections(store.getState()).map((s) => s.gatewayId)).toEqual([
      LOCAL_GATEWAY_ID,
      "ssh-box",
    ])

    activeWorkspace.dispose()
  })

  it("switches visible panes away from local conversations on workspace change and restores them on return", async () => {
    const local = gateway(LOCAL_GATEWAY_ID)
    const org = gateway("org-acme", { label: "Acme", isOrganization: true })
    const gateways = [local, org]
    const registry: ActiveWorkspaceRegistry = {
      list: () => gateways,
      organizations: () => [org],
      subscribe(listener) {
        listener(gateways)
        return () => {}
      },
      reconnect: () => {},
      async remove() {},
    }
    const activeWorkspace = createActiveWorkspaceController({
      registry,
      store: memoryActiveWorkspaceStore(),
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
      chatActs: silentChatActs,
      activeWorkspace,
    })

    store.dispatch(followWorkspace())
    await store.dispatch(loadWorkspace())
    await store.dispatch(openSession({ sessionId: "chat-local" }))

    expect(selectFocusedSessionId(store.getState())).toBe("chat-local")
    expect(selectView(store.getState())).toEqual({ channelId: "proj-local" })

    activeWorkspace.switchWorkspace("org-acme")
    expect(selectFocusedSessionId(store.getState())).toBeNull()
    expect(selectPanes(store.getState())).toBeNull()
    expect(selectView(store.getState())).toEqual({ channelId: "" })
    expect(store.getState().workspace.sessions["chat-local"]).toBeDefined()

    const orgSessionId = qualifyEntityId("org-acme", "chat-acme")
    await store.dispatch(openSession({ sessionId: orgSessionId }))
    expect(selectFocusedSessionId(store.getState())).toBe(orgSessionId)

    activeWorkspace.switchWorkspace(LOCAL_GATEWAY_ID)
    expect(selectFocusedSessionId(store.getState())).toBe("chat-local")
    expect(selectView(store.getState())).toEqual({ channelId: "proj-local" })

    activeWorkspace.switchWorkspace("org-acme")
    expect(selectFocusedSessionId(store.getState())).toBe(orgSessionId)

    activeWorkspace.dispose()
  })

  it("excludes terminal agents from another workspace in selectGlance and selectStatusCounts", async () => {
    const local = gateway(LOCAL_GATEWAY_ID)
    const org = gateway("org-acme", { label: "Acme", isOrganization: true })
    const gateways = [local, org]
    const registry: ActiveWorkspaceRegistry = {
      list: () => gateways,
      organizations: () => [org],
      subscribe(listener) {
        listener(gateways)
        return () => {}
      },
      reconnect: () => {},
      async remove() {},
    }
    const activeWorkspace = createActiveWorkspaceController({
      registry,
      store: memoryActiveWorkspaceStore(),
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
      chatActs: silentChatActs,
      activeWorkspace,
    })

    store.dispatch(followWorkspace())
    await store.dispatch(loadWorkspace())

    const localTerminalId = "t_11111111111111111111111111111111"
    const orgTerminalId = qualifyEntityId(
      "org-acme",
      "t_22222222222222222222222222222222",
    )
    store.dispatch(
      terminalsListed({
        terminals: terminalsById([
          makeTerminalAgent(localTerminalId, "proj-local", LOCAL_GATEWAY_ID),
          makeTerminalAgent(
            orgTerminalId,
            qualifyEntityId("org-acme", "proj-acme"),
            "org-acme",
          ),
        ]),
      }),
    )

    expect(selectStatusCounts(store.getState()).needsYou).toBe(1)
    expect(selectGlance(store.getState(), [], 1_000).needsYou).toEqual([localTerminalId])

    activeWorkspace.switchWorkspace("org-acme")
    expect(selectStatusCounts(store.getState()).needsYou).toBe(1)
    expect(selectGlance(store.getState(), [], 1_000).needsYou).toEqual([orgTerminalId])

    activeWorkspace.dispose()
  })

  it("keeps panes empty when indexLoaded runs on an unvisited organization with no org channels", async () => {
    const local = gateway(LOCAL_GATEWAY_ID)
    const org = gateway("org-acme", { label: "Acme", isOrganization: true })
    const gateways = [local, org]
    const registry: ActiveWorkspaceRegistry = {
      list: () => gateways,
      organizations: () => [org],
      subscribe(listener) {
        listener(gateways)
        return () => {}
      },
      reconnect: () => {},
      async remove() {},
    }
    const activeWorkspace = createActiveWorkspaceController({
      registry,
      store: memoryActiveWorkspaceStore({ activeWorkspaceId: "org-acme" }),
    })

    const localOnlyIndex: WorkspaceIndex = {
      sections: [{ id: "gateway", name: "This Mac", gatewayId: LOCAL_GATEWAY_ID }],
      channels: [
        {
          id: "proj-local",
          name: "local-proj",
          sectionId: "gateway",
          gatewayId: LOCAL_GATEWAY_ID,
          private: false,
          topic: "",
        },
      ],
      sessions: [
        { ...summary("chat-local", "proj-local", 1_000), gatewayId: LOCAL_GATEWAY_ID },
      ],
    }

    const source = fakeSource(localOnlyIndex)
    let ids = 0
    const store = makeDesktopStore({
      workspace: source,
      now: () => 1_000,
      newId: () => `id-${++ids}`,
      measure: () => undefined,
      overviewFilter: rememberedFilter(),
      questionFlights: createQuestionFlights(),
      chatActs: silentChatActs,
      activeWorkspace,
    })

    store.dispatch(followWorkspace())
    await store.dispatch(loadWorkspace())

    expect(selectActiveGatewayId(store.getState())).toBe("org-acme")
    expect(selectPanes(store.getState())).toBeNull()
    expect(selectFocusedSessionId(store.getState())).toBeNull()
    expect(selectView(store.getState())).toEqual({ channelId: "" })

    activeWorkspace.dispose()
  })

  it("clears hidden transcript failures when switching active workspace", async () => {
    const local = gateway(LOCAL_GATEWAY_ID)
    const org = gateway("org-acme", { label: "Acme", isOrganization: true })
    const gateways = [local, org]
    const registry: ActiveWorkspaceRegistry = {
      list: () => gateways,
      organizations: () => [org],
      subscribe(listener) {
        listener(gateways)
        return () => {}
      },
      reconnect: () => {},
      async remove() {},
    }
    const activeWorkspace = createActiveWorkspaceController({
      registry,
      store: memoryActiveWorkspaceStore(),
    })

    const source = fakeSource(multiWorkspaceIndex())
    source.refuse("transcript", "unavailable")
    let ids = 0
    const store = makeDesktopStore({
      workspace: source,
      now: () => 1_000,
      newId: () => `id-${++ids}`,
      measure: () => undefined,
      overviewFilter: rememberedFilter(),
      questionFlights: createQuestionFlights(),
      chatActs: silentChatActs,
      activeWorkspace,
    })

    store.dispatch(followWorkspace())
    await store.dispatch(loadWorkspace())
    await store.dispatch(openSession({ sessionId: "chat-local" }))
    await new Promise((resolve) => setTimeout(resolve, 0))
    expect(store.getState().workspace.transcriptFailures["chat-local"]).toBe(
      "unavailable",
    )

    activeWorkspace.switchWorkspace("org-acme")
    expect(store.getState().workspace.transcriptFailures["chat-local"]).toBeUndefined()

    activeWorkspace.dispose()
  })
})
