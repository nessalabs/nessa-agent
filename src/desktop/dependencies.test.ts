// @vitest-environment jsdom
import { LOCAL_GATEWAY_ID } from "./workspace/model/gateway-id"
import type { ClientFiles, ClientGroups } from "@nessa/client/internal"
import { answeringClient, losing } from "@nessa/client/testing"
import { describe, expect, it, vi } from "vitest"
import type { AgentsListDetailsResult } from "@nessa/client/internal"
import described from "../../protocol/defaults/agents-described.json"
import { agentChoices, learnAgents } from "../onboarding/model/onboarding"
import { sampleWorkspace } from "./sample-workspace"
import { createDesktopDependencies } from "./dependencies"
import { subagentsPluginId } from "./subagents"
import { appPluginId, WidgetRegistryError } from "./widgets"
import { fixtureServer, samplePlugin, samplePluginId } from "./widgets/sample"
import { deferred, fakeGateway, view } from "./workspace/adapters/gateway/fake-gateway"
import { defaultGatewayTiming, qualifyEntityId } from "./workspace"
import { sampleAppSession } from "./workspace/sample"
import { fakeSource } from "./workspace/testing"

const undescribed = {
  "sessionPlaces.list": () => ({ items: [], complete: true }),
  "handovers.list": () => ({ items: [], complete: true }),
  "agents.listDetails": () => {
    throw losing()
  },
}
const describedCalls = answeringClient(undescribed).calls
const noWorkflows = () => {
  throw new Error("No workflow is followed here")
}
const settingsParts = {
  ...describedCalls,
  files: {} as ClientFiles,
  live: {} as import("@nessa/client/internal").LiveFeeds,
  docs: {} as import("@nessa/client/internal").DocEvents,
  records: {
    ...describedCalls.records,
    follow: () => {
      throw new Error("No record is followed here")
    },
  },
  artifacts: {
    ...describedCalls.artifacts,
    follow: () => {
      throw new Error("No artifact is followed here")
    },
    followKeptPages: () => {
      throw new Error("No kept page is followed here")
    },
  },
  window: {
    ...describedCalls.window,
    followAgentTabs: () => {
      throw new Error("No agent tabs are followed here")
    },
    followBookmarks: () => {
      throw new Error("No bookmarks are followed here")
    },
    followReminders: () => {
      throw new Error("No reminders are followed here")
    },
  },
  issues: {
    ...describedCalls.issues,
    follow: () => {
      throw new Error("No issue is followed here")
    },
  },
  agents: {
    ...describedCalls.agents,
    ...fakeGateway().client.agents,
  },
  workflows: {
    ...describedCalls.workflows,
    followList: noWorkflows,
    followRunList: noWorkflows,
    followRunView: noWorkflows,
  },
}

describe("the window's widget plugins", () => {
  it("are the sample plugin's while the sample workspace is in use", () => {
    const { widgets, subagents } = createDesktopDependencies({ sample: sampleWorkspace })
    expect(widgets.natives().map((plugin) => plugin.id)).toEqual([
      samplePluginId,
      subagentsPluginId,
    ])
    expect(subagents.forSession("other")).toEqual({
      kind: "ready",
      subagents: [],
      unreadable: [],
    })
  })

  it("refuse a window with no workspace, gateway or sample", () => {
    expect(() => createDesktopDependencies()).toThrow(/sample workspace/)
  })

  it("are none of the samples' on another source", () => {
    const { widgets, subagents } = createDesktopDependencies({ workspace: fakeSource() })
    expect(widgets.natives()).toEqual([])
    expect(widgets.plugin(samplePluginId)).toBeUndefined()
    expect(widgets.plugin(subagentsPluginId)).toBeUndefined()
    expect(subagents.forSession("a")).toEqual({ kind: "unread" })
  })

  it("are the ones composition names, and two under one id stop the window", () => {
    const named = samplePlugin("a")
    const { widgets } = createDesktopDependencies({
      workspace: fakeSource(),
      widgets: [named],
    })
    expect(widgets.natives()).toEqual([named])
    expect(() =>
      createDesktopDependencies({ workspace: fakeSource(), widgets: [named, named] }),
    ).toThrow(WidgetRegistryError)
  })

  it("register the fixture MCP App beside the sample workspace, only where apps are drawn", () => {
    const fixtureApp = appPluginId(fixtureServer)
    expect(
      createDesktopDependencies({ sample: sampleWorkspace }).widgets.plugin(fixtureApp),
    ).toBeUndefined()
    const { widgets } = createDesktopDependencies({
      sample: sampleWorkspace,
      apps: { sandbox: undefined, platform: "web" },
    })
    expect(widgets.plugin(fixtureApp)).toMatchObject({
      kind: "app",
      server: fixtureServer,
    })
    expect(
      createDesktopDependencies({
        workspace: fakeSource(),
        apps: { sandbox: undefined, platform: "web" },
      }).widgets.plugin(fixtureApp),
    ).toBeUndefined()
  })

  it("register a real server's app as the gateway's source reads it, only given apps (#384)", async () => {
    const apps = { sandbox: undefined, platform: "web" } as const
    const drawn = gatewayWithApp()
    const { workspace, widgets } = createDesktopDependencies({
      gateway: drawn.connect,
      apps,
    })
    expect(widgets.plugin(appPluginId("mcptest"))).toBeUndefined()
    await workspace.transcript(conversation)
    expect(widgets.plugin(appPluginId("mcptest"))).toMatchObject({
      kind: "app",
      server: "mcptest",
    })

    const undrawn = gatewayWithApp()
    const plain = createDesktopDependencies({ gateway: undrawn.connect })
    await plain.workspace.transcript(conversation)
    expect(plain.widgets.plugin(appPluginId("mcptest"))).toBeUndefined()

    const ignored = gatewayWithApp()
    const named = createDesktopDependencies({
      workspace: fakeSource(),
      gateway: ignored.connect,
      apps,
    })
    await named.workspace.index()
    expect(ignored.connects()).toBe(0)
    expect(named.widgets.plugin(appPluginId("mcptest"))).toBeUndefined()
  })

  it("give a real server's app mount ids of the protocol's form, whatever ids the workspace is given", async () => {
    const drawn = gatewayWithApp()
    const { workspace, widgets } = createDesktopDependencies({
      newId: () => "id-1",
      gateway: drawn.connect,
      apps: { sandbox: undefined, platform: "web" },
    })
    await workspace.transcript(conversation)
    const plugin = widgets.plugin(appPluginId("mcptest"))
    expect(plugin?.kind).toBe("app")
    if (plugin?.kind !== "app") return
    expect(plugin.ports.newId()).toMatch(
      /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/,
    )
  })

  it("make a real server's app's calls on the client the source holds", async () => {
    const drawn = gatewayWithApp()
    const { workspace, widgets } = createDesktopDependencies({
      gateway: drawn.connect,
      apps: { sandbox: undefined, platform: "web" },
    })
    await workspace.transcript(conversation)
    const plugin = widgets.plugin(appPluginId("mcptest"))
    if (plugin?.kind !== "app") throw new Error("no app plugin")
    const app = { turnId: "run", toolId: "call-1", instanceId: "mount" }
    await plugin.ports.server.release({ sessionId: conversation, server: "mcptest", app })
    expect(drawn.released).toEqual([
      [
        { sessionId: conversation, mountId: app },
        {
          requestId: expect.stringMatching(
            /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/,
          ),
        },
      ],
    ])
    expect(drawn.connects()).toBe(1)
  })

  it("make an app's tool call through the source, which follows its conversation again for the call (#436)", async () => {
    const drawn = gatewayWithApp()
    const { workspace, widgets } = createDesktopDependencies({
      gateway: drawn.connect,
      apps: { sandbox: undefined, platform: "web" },
    })
    await workspace.transcript(conversation)
    const stop = workspace.subscribe(() => {})
    const plugin = widgets.plugin(appPluginId("mcptest"))
    if (plugin?.kind !== "app") throw new Error("no app plugin")
    const app = { turnId: "run", toolId: "call-1", instanceId: "mount" }
    drawn.letGo()
    expect(drawn.subscribes()).toBe(1)
    const call = plugin.ports.server.callTool(
      { sessionId: conversation, server: "mcptest", app },
      "app_delete_row",
      {},
    )
    await settled()
    expect(drawn.subscribes()).toBe(2)
    drawn.called.resolve({ resultJson: '{"content":[]}' })
    await call
    stop()
  })

  it("D18 (#390): send an app's message through the source, which follows its conversation; a context follows nothing", async () => {
    const drawn = gatewayWithApp()
    const { workspace, widgets } = createDesktopDependencies({
      gateway: drawn.connect,
      apps: { sandbox: undefined, platform: "web" },
    })
    await workspace.transcript(conversation)
    const stop = workspace.subscribe(() => {})
    const plugin = widgets.plugin(appPluginId("mcptest"))
    if (plugin?.kind !== "app") throw new Error("no app plugin")
    const port = plugin.ports.conversation
    if (!port) throw new Error("no conversation port")
    const address = {
      sessionId: conversation,
      server: "mcptest",
      app: { turnId: "run", toolId: "call-1", instanceId: "mount" },
    }
    drawn.letGo()
    const given = port.updateModelContext(
      address,
      { content: [{ type: "text", text: "Showing April" }] },
      new AbortController().signal,
    )
    await settled()
    expect(drawn.contexts).toEqual([
      [
        {
          sessionId: conversation,
          mountId: address.app,
          server: "mcptest",
          text: "Showing April",
        },
        undefined,
      ],
    ])
    drawn.contexted.resolve({ requestId: "request", applied: true })
    expect(await given).toEqual({ kind: "ok", result: {} })
    expect(drawn.subscribes()).toBe(1)
    const sent = port.sendMessage(address, [{ type: "text", text: "Plot May" }])
    await settled()
    expect(drawn.subscribes()).toBe(2)
    drawn.messaged.resolve({ executionId: "turn" })
    expect(await sent).toEqual({ kind: "ok", result: {} })
    stop()
  })

  it("D-J (#390): give the fixture app a conversation beside the sample workspace, where its message lands written by it", async () => {
    const { workspace, widgets } = createDesktopDependencies({
      sample: sampleWorkspace,
      apps: { sandbox: undefined, platform: "web" },
    })
    const plugin = widgets.plugin(appPluginId(fixtureServer))
    if (plugin?.kind !== "app") throw new Error("no fixture app plugin")
    const port = plugin.ports.conversation
    if (!port) throw new Error("no conversation port")
    const address = {
      sessionId: sampleAppSession,
      server: fixtureServer,
      app: { turnId: "e", toolId: "t", instanceId: "mount" },
    }
    expect(
      await port.sendMessage(address, [{ type: "text", text: "Plot May next to April" }]),
    ).toEqual({ kind: "ok", result: {} })
    const transcript = await workspace.transcript(sampleAppSession)
    expect(transcript.messages.at(-1)).toMatchObject({
      role: "user",
      parts: [{ kind: "text", text: "Plot May next to April" }],
      app: { server: fixtureServer, tool: "show_fixture" },
    })
    expect(
      (await port.sendMessage(address, [{ type: "text", text: "Again" }])).kind,
    ).toBe("refused")
    expect((await workspace.transcript(sampleAppSession)).messages).toHaveLength(
      transcript.messages.length,
    )
    expect(
      await port.updateModelContext(address, {}, new AbortController().signal),
    ).toEqual({
      kind: "refused",
      reason: "The sample has no model to give context to",
    })
  })

  it("leave the fixture app out beside a gateway, whose servers' apps it could stand in for", () => {
    const { widgets } = createDesktopDependencies({
      gateway: gatewayWithApp().connect,
      apps: { sandbox: undefined, platform: "web" },
    })
    expect(widgets.plugin(appPluginId(fixtureServer))).toBeUndefined()
  })
})

const conversation = "0b9a3c1e-5d2f-4a7b-8c6d-1e2f3a4b5c6d"

const settled = async () => {
  for (let i = 0; i < 20; i++) await Promise.resolve()
}

function gatewayWithApp() {
  const gateway = fakeGateway()
  gateway.views.set(
    conversation,
    view(conversation, {
      tools: [
        {
          turnId: "run",
          toolId: "call-1",
          title: "show_chart",
          kind: "other",
          status: "running",
          details: "",
          input: "",
          nativeHooks: "off",
          mcp: {
            server: "mcptest",
            tool: "show_chart",
            resourceUri: "ui://t/chart.html",
          },
        },
      ],
    }),
  )
  const released: unknown[][] = []
  const contexts: unknown[][] = []
  const called = deferred<unknown>()
  const messaged = deferred<unknown>()
  const contexted = deferred<unknown>()
  const plugins = {
    releaseMcpApp: (...args: unknown[]) => {
      released.push(args)
      return Promise.resolve()
    },
    callMcpAppTool: () => called.promise,
    sendMcpAppMessage: () => messaged.promise,
    setMcpAppModelContext: (...args: unknown[]) => {
      contexts.push(args)
      return contexted.promise
    },
  } as unknown as ClientGroups["plugins"]
  const { client } = gateway
  let connects = 0
  return {
    released,
    contexts,
    called,
    messaged,
    contexted,
    subscribes: () => gateway.count("followView"),
    letGo: () => gateway.endView(conversation, { again: false, code: "invalid_request" }),
    connects: () => connects,
    connect: () => {
      connects++
      return Promise.resolve({
        ...fixtureCalls(client),
        get connectionState() {
          return client.connectionState
        },
        plugins,
      })
    },
  }
}

function fixtureCalls(
  client: ReturnType<typeof fakeGateway>["client"],
  calls: ReturnType<typeof answeringClient>["calls"] = settingsParts,
) {
  return {
    ...settingsParts,
    ...calls,
    ...client,
    artifacts: {
      ...calls.artifacts,
      follow: settingsParts.artifacts.follow,
      followKeptPages: settingsParts.artifacts.followKeptPages,
    },
    records: settingsParts.records,
    workflows: { ...settingsParts.workflows, ...calls.workflows },
    issues: { ...calls.issues, follow: settingsParts.issues.follow },
    files: { ...settingsParts.files, ...client.files },
    live: settingsParts.live,
    agents: { ...calls.agents, ...client.agents },
    projects: { ...calls.projects, ...client.projects },
    connection: { ...calls.connection, ...client.connection },
    organization: { ...calls.organization, ...client.organization },
    sessions: { ...calls.sessions, ...client.sessions },
    window: {
      ...calls.window,
      ...client.window,
      followBookmarks: settingsParts.window.followBookmarks,
      followReminders: settingsParts.window.followReminders,
    },
  }
}

describe("the window's workspace", () => {
  it("CATALOG-020: names the agents the sample workspace lists models for", () => {
    learnAgents({ ...(described as AgentsListDetailsResult), items: [] })
    createDesktopDependencies({ sample: sampleWorkspace })
    expect(agentChoices().map((choice) => choice.id)).toEqual(
      (described as AgentsListDetailsResult).items.map((agent) => agent.name),
    )
  })

  it("rebinds idle terminal panes when their workspace adopts a replacement client", async () => {
    const local = fakeGateway()
    const first = fakeGateway()
    const replacement = fakeGateway()
    const fit = { cols: 80, rows: 24 }
    const { terminal } = await first.client.window.openTerminal(fit, {
      requestId: "first-term",
    })
    const firstAttach = vi.spyOn(first.client.window, "attachTerminal")
    const replacementList = vi
      .spyOn(replacement.client.window, "listTerminals")
      .mockResolvedValue({ items: [terminal] })
    const replacementAttach = vi
      .spyOn(replacement.client.window, "attachTerminal")
      .mockResolvedValue({})
    const replacementFocus = vi
      .spyOn(replacement.client.window, "focusTerminal")
      .mockResolvedValue({})
    const connectRemote = vi
      .fn()
      .mockResolvedValueOnce({
        ...first.client,
        productSession: { gatewayId: "cloud-1" },
      })
      .mockResolvedValueOnce({
        ...replacement.client,
        productSession: { gatewayId: "cloud-1" },
      })
    const newId = vi.fn(() => "desktop-view")
    const { gatewayRegistry, terminals, workspace } = createDesktopDependencies({
      gateway: async () => ({
        ...fixtureCalls(local.client),
      }),
      gatewayStore: { read: () => [], write: () => {} },
      connectRemote,
      newId,
    })
    if (!gatewayRegistry || !terminals) throw new Error("missing desktop gateway")
    await gatewayRegistry.add({
      label: "Cloud Box",
      url: "wss://cloud.example",
      credential: "test",
    })
    const terminalId = qualifyEntityId("cloud-1", terminal.terminalId)
    const listed = vi.fn()
    const stopWorkspace = workspace.subscribe(() => {})
    const stop = terminals.follow(listed)
    await vi.waitFor(() =>
      expect(listed).toHaveBeenLastCalledWith([
        expect.objectContaining({ id: terminalId }),
      ]),
    )
    const view = terminals.view(terminalId)
    view.focus(fit)
    await vi.waitFor(() => expect(firstAttach).toHaveBeenCalledTimes(1))

    vi.useFakeTimers()
    try {
      first.setState({ status: "closed", error: new Error("retry exhausted") })
      await vi.advanceTimersByTimeAsync(defaultGatewayTiming.retryMs)
    } finally {
      vi.useRealTimers()
    }
    await vi.waitFor(() => expect(replacementFocus).toHaveBeenCalledTimes(1))
    expect(newId).toHaveBeenCalledTimes(1)
    expect(connectRemote).toHaveBeenCalledTimes(2)
    expect(replacementList).toHaveBeenCalledTimes(1)
    expect(replacementAttach).toHaveBeenCalledExactlyOnceWith({
      terminalId: terminal.terminalId,
      viewId: "desktop-view",
      ...fit,
    })
    view.release()
    stop()
    stopWorkspace()
    await settled()
    gatewayRegistry.dispose()
  })

  it("[MODEL-080|test|answer-delivery] checks the original decision on the chat's own gateway", async () => {
    const askId = "c".repeat(32)
    const local = fakeGateway()
    const remote = fakeGateway()
    const decisionsHeld = () =>
      answeringClient({
        ...undescribed,
        "sessions.listDecisions": () => ({ items: [], complete: true }),
        "decisions.setAutoPick": () => ({ applied: true }),
      })
    const localCalls = decisionsHeld()
    const remoteCalls = decisionsHeld()
    const { gatewayRegistry, decisions } = createDesktopDependencies({
      gateway: async () => ({
        ...fixtureCalls(local.client, localCalls.calls),
      }),
      gatewayStore: { read: () => [], write: () => {} },
      connectRemote: async () => ({
        ...fixtureCalls(remote.client, remoteCalls.calls),
        productSession: { gatewayId: "cloud-1" },
        files: { ...settingsParts.files, read: async () => new Blob() },
      }),
    })
    if (!gatewayRegistry || !decisions) throw new Error("missing decision source")
    await gatewayRegistry.add({
      label: "Cloud Box",
      url: "wss://cloud.example",
      credential: "test",
    })
    const chat = qualifyEntityId("cloud-1", conversation)
    await decisions.decisions(chat)
    await decisions.pauseAutoPick(chat, askId, true)
    const decisionCalls = ({ asked }: typeof localCalls) =>
      asked.filter(({ method }) =>
        ["sessions.listDecisions", "decisions.setAutoPick"].includes(method),
      )
    expect(decisionCalls(remoteCalls)).toEqual([
      { method: "sessions.listDecisions", params: { sessionId: conversation } },
      {
        method: "decisions.setAutoPick",
        params: { sessionId: conversation, askId, paused: true },
      },
    ])
    expect(decisionCalls(localCalls)).toEqual([])
    await decisions.decisions(conversation)
    const own = [
      { method: "sessions.listDecisions", params: { sessionId: conversation } },
    ]
    expect(decisionCalls(localCalls)).toEqual(own)
    await gatewayRegistry.remove("cloud-1")
    await expect(decisions.decisions(chat)).rejects.toThrow()
    expect(decisionCalls(localCalls)).toEqual(own)
    gatewayRegistry.dispose()
  })

  it("reads held attachments from the conversation's owning gateway", async () => {
    const local = fakeGateway()
    const remote = fakeGateway()
    const localBytes = new Blob(["local"])
    const remoteBytes = new Blob(["remote"])
    const localFetch = vi.fn(async () => localBytes)
    const remoteFetch = vi.fn(async () => remoteBytes)
    const { gatewayRegistry, heldFiles } = createDesktopDependencies({
      gateway: async () => ({
        ...fixtureCalls(local.client),
        files: { ...settingsParts.files, read: localFetch },
      }),
      gatewayStore: { read: () => [], write: () => {} },
      connectRemote: async () => ({
        ...remote.client,
        productSession: { gatewayId: "cloud-1" },
        files: { ...settingsParts.files, read: remoteFetch },
      }),
    })
    if (!gatewayRegistry) throw new Error("missing gateway registry")
    await gatewayRegistry.add({
      label: "Cloud Box",
      url: "wss://cloud.example",
      credential: "test",
    })
    const remoteConversation = qualifyEntityId("cloud-1", conversation)
    const file = { digest: `sha256:${"a".repeat(64)}`, mediaType: "image/png", size: 6 }
    const signal = new AbortController().signal
    await expect(heldFiles(remoteConversation, file, signal)).resolves.toBe(remoteBytes)
    expect(remoteFetch).toHaveBeenCalledExactlyOnceWith(
      { sessionId: conversation, ...file },
      { signal },
    )
    expect(localFetch).not.toHaveBeenCalled()
    await expect(heldFiles(conversation, file, signal)).resolves.toBe(localBytes)
    expect(localFetch).toHaveBeenCalledExactlyOnceWith(
      { sessionId: conversation, ...file },
      { signal },
    )

    remote.setState({ status: "closed", error: new Error("offline") })
    await expect(heldFiles(remoteConversation, file, signal)).rejects.toMatchObject({
      reason: "unavailable",
    })
    await gatewayRegistry.remove("cloud-1")
    await expect(heldFiles(remoteConversation, file, signal)).rejects.toMatchObject({
      reason: "unavailable",
    })
    expect(remoteFetch).toHaveBeenCalledTimes(1)
    expect(localFetch).toHaveBeenCalledTimes(1)
  })

  it("spec_defspage_010_a_lost_save_is_repeated_on_its_own_gateway_after_a_switch", async () => {
    const local = fakeGateway()
    const remote = fakeGateway()
    const sent: (string | undefined)[] = []
    const answeredBy = (name: string) =>
      answeringClient({
        "definitions.save": () => {
          sent.push(name)
          throw losing()
        },
      })
    const requests: (string | undefined)[] = []
    const keeping = ({ calls }: ReturnType<typeof answeredBy>) => ({
      ...calls,
      definitions: {
        ...calls.definitions,
        save: (
          params: Parameters<typeof calls.definitions.save>[0],
          options?: { requestId?: string },
        ) => {
          requests.push(options?.requestId)
          return calls.definitions.save(params)
        },
      },
    })
    const { gatewayRegistry, activeWorkspace, definitionsOf } = createDesktopDependencies(
      {
        gateway: async () => ({
          ...fixtureCalls(local.client, keeping(answeredBy("here"))),
        }),
        gatewayStore: { read: () => [], write: () => {} },
        connectRemote: async () => ({
          ...fixtureCalls(remote.client, keeping(answeredBy("there"))),
          productSession: { gatewayId: "cloud-1" },
        }),
      },
    )
    if (!gatewayRegistry || !activeWorkspace || !definitionsOf)
      throw new Error("missing workspaces")
    await gatewayRegistry.add({
      label: "Cloud Box",
      url: "wss://cloud.example",
      credential: `nessa-hosted:${JSON.stringify({ token: "sample", expiresAt: 9_999_999_999_999 })}`,
    })
    const ref = { kind: "skill", name: "review" } as const
    const what = { files: [{ path: "SKILL.md", text: "Read." }], note: "", ifLatest: 0 }
    activeWorkspace.switchWorkspace("cloud-1")
    await definitionsOf("cloud-1").save(ref, what, "draft")
    activeWorkspace.switchWorkspace(LOCAL_GATEWAY_ID)
    await definitionsOf("cloud-1").save(ref, what, "draft")
    expect(sent).toEqual(["there", "there"])
    expect(requests[0]).toBeDefined()
    expect(requests[1]).toBe(requests[0])
    gatewayRegistry.dispose()
  })

  it("[NDEV-083|test|own-computer] new sign-ins are looked for on the window's own gateway", async () => {
    const local = fakeGateway()
    const remote = fakeGateway()
    const devicesOf = (name: string) =>
      answeringClient({
        "cloudDevices.signOut": (asked) => asked,
        "sessionPlaces.list": () => ({ items: [], complete: true }),
        "handovers.list": () => ({ items: [], complete: true }),
        "agents.listDetails": () => {
          throw losing()
        },
        "cloudDevices.list": () => ({
          items: [
            {
              deviceId: `device_${"a".repeat(32)}`,
              name,
              kind: "computer" as const,
              thisDevice: true,
              signedInAtMs: 1,
            },
          ],
        }),
      })
    const here = devicesOf("This Mac")
    const there = devicesOf("Cloud box")
    const { gatewayRegistry, activeWorkspace, cloud, ownCloud } =
      createDesktopDependencies({
        gateway: async () => ({
          ...fixtureCalls(local.client, here.calls),
        }),
        gatewayStore: { read: () => [], write: () => {} },
        connectRemote: async () => ({
          ...fixtureCalls(remote.client, there.calls),
          productSession: { gatewayId: "cloud-1" },
        }),
      })
    if (!gatewayRegistry || !activeWorkspace) throw new Error("missing workspaces")
    await gatewayRegistry.add({
      label: "Cloud Box",
      url: "wss://cloud.example",
      credential: `nessa-hosted:${JSON.stringify({ token: "sample", expiresAt: 9_999_999_999_999 })}`,
    })
    activeWorkspace.switchWorkspace("cloud-1")
    expect(await cloud?.devices?.devices()).toMatchObject([{ name: "Cloud box" }])
    expect(await ownCloud?.devices?.devices()).toMatchObject([{ name: "This Mac" }])
    const heard = vi.fn()
    const stop = ownCloud?.devices?.follow(heard)
    const deviceId = `device_${"b".repeat(32)}`
    await cloud?.devices?.change("press-1", { kind: "sign_out", deviceId })
    expect(heard).toHaveBeenCalledOnce()
    stop?.()
    gatewayRegistry.dispose()
  })

  it("is the gateway's when composition can connect to one, which it does on first need", async () => {
    const gateway = fakeGateway()
    let connects = 0
    const { workspace, widgets } = createDesktopDependencies({
      gateway: () => {
        connects++
        return Promise.resolve({
          ...fixtureCalls(gateway.client),
        })
      },
    })
    expect(widgets.natives()).toEqual([])
    expect(connects).toBe(0)
    await workspace.index()
    expect(connects).toBe(1)
    expect(gateway.count("followList")).toBe(1)
  })

  it("learns the gateway's agents from the client it connected, without setup asking", async () => {
    const gateway = fakeGateway()
    const answer = {
      gatewayEpoch: "1".repeat(32),
      snapshotId: 2,
      items: [{ ...described.items[0], displayName: "Described here" }],
    }
    learnAgents({
      gatewayEpoch: "1".repeat(32),
      snapshotId: 1,
      items: [],
    } as unknown as AgentsListDetailsResult)
    const { workspace } = createDesktopDependencies({
      gateway: () =>
        Promise.resolve({
          ...fixtureCalls(
            gateway.client,
            answeringClient({
              "sessionPlaces.list": () => ({ items: [], complete: true }),
              "handovers.list": () => ({ items: [], complete: true }),
              "agents.listDetails": () => answer as AgentsListDetailsResult,
            }).calls,
          ),
        }),
    })
    expect(agentChoices()).toEqual([])
    await workspace.index()
    await vi.waitFor(() =>
      expect(agentChoices().map((choice) => choice.name)).toEqual(["Described here"]),
    )
  })

  it("gives Settings the gateway source's own client for its MCP servers, and none without one", async () => {
    const gateway = fakeGateway()
    let connects = 0
    const dependencies = createDesktopDependencies({
      gateway: () => {
        connects++
        return Promise.resolve({
          ...fixtureCalls(
            gateway.client,
            answeringClient({
              "sessionPlaces.list": () => ({ items: [], complete: true }),
              "handovers.list": () => ({ items: [], complete: true }),
              "agents.listDetails": () => {
                throw losing()
              },
              "mcpServers.list": () => ({ complete: true, revision: "r1", items: [] }),
            }).calls,
          ),
        })
      },
    })
    await dependencies.workspace.index()
    await expect(dependencies.mcpServers?.list()).resolves.toEqual({
      ok: true,
      value: { revision: "r1", servers: [] },
    })
    expect(connects).toBe(1)
    expect(
      createDesktopDependencies({ sample: sampleWorkspace }).mcpServers,
    ).toBeUndefined()
    expect(
      createDesktopDependencies({ workspace: fakeSource() }).mcpServers,
    ).toBeUndefined()
  })

  it("gives Settings the cookie-helper source composition names, and none without one", () => {
    const cookieHelpers = {
      read: () => Promise.resolve({ kind: "helpers" as const, helpers: [] }),
    }
    expect(
      createDesktopDependencies({ sample: sampleWorkspace, cookieHelpers }).cookieHelpers,
    ).toBe(cookieHelpers)
    expect(
      createDesktopDependencies({ sample: sampleWorkspace }).cookieHelpers,
    ).toBeUndefined()
  })

  it("is the source composition names, ahead of a gateway", () => {
    const named = fakeSource()
    expect(
      createDesktopDependencies({
        workspace: named,
        gateway: () => Promise.reject(new Error("never asked")),
      }).workspace,
    ).toBe(named)
  })

  it("omits launchSources when mockAgents is disabled", () => {
    const gateway = fakeGateway()
    const connect = () =>
      Promise.resolve({
        ...fixtureCalls(gateway.client),
      })
    expect(
      createDesktopDependencies({ gateway: connect, mockAgents: false }).launchSources,
    ).toBeUndefined()
    expect(
      createDesktopDependencies({ gateway: connect, mockAgents: true }).launchSources,
    ).toBeDefined()
  })

  it("wires workspace list updates into decisionInsights invalidation", async () => {
    const gateway = fakeGateway()
    const conversationId = "00000000-0000-4000-8000-000000000077"
    const askId = "c".repeat(32)
    gateway.rows.set(conversationId, {
      sessionId: conversationId,
      title: "Release check",
      preview: "Waiting on decision",
      createdAtMs: 1_000,
      updatedAtMs: 2_000,
      running: false,
      archived: false,
      ask: {
        askId,
        question: "Ship Friday?",
        choices: [
          { label: "Ship now", consequence: "Fast" },
          { label: "Monday", consequence: "Safe" },
        ],
        recommended: 0,
        reason: "Fast",
        askedAtMs: 1_900,
      },
    })
    const { workspace, decisionInsights } = createDesktopDependencies({
      gateway: async () => ({
        ...fixtureCalls(
          gateway.client,
          answeringClient({
            ...undescribed,
            "decisions.getHelperQueue": () => ({
              screening: 0,
              returned: [],
              answered: [],
              truncated: false,
            }),
          }).calls,
        ),
      }),
    })
    if (!decisionInsights) throw new Error("missing decisionInsights source")

    await workspace.index()
    const notified = vi.fn()
    const unsubscribe = decisionInsights.subscribe(notified)
    await vi.waitFor(() => expect(notified).toHaveBeenCalledTimes(1))
    notified.mockClear()

    gateway.rows.set(conversationId, {
      sessionId: conversationId,
      title: "Release check",
      preview: "Auto-picked Ship now",
      createdAtMs: 1_000,
      updatedAtMs: 3_000,
      running: false,
      archived: false,
    })
    gateway.publishList()
    await vi.waitFor(() => expect(notified).toHaveBeenCalledTimes(1))

    gateway.rows.set(conversationId, {
      sessionId: conversationId,
      title: "Release check",
      preview: "Auto-picked Ship now",
      createdAtMs: 1_000,
      updatedAtMs: 3_001,
      running: false,
      archived: false,
    })
    gateway.publishList()
    await vi.waitFor(() => expect(notified).toHaveBeenCalledTimes(2))

    unsubscribe()
  })
})
