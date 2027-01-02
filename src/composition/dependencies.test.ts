import type {
  AgentsListDetailsResult,
  connectWindow,
  WindowClient,
} from "@nessa/client/internal"
import described from "../../protocol/defaults/agents-described.json"
import { answeringClient } from "@nessa/client/testing"
import type { NessaClientConnectOptions } from "@nessa/client/internal"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type { PanelSession } from "../session/adapters/client/handle"
import { createDependencies } from "./dependencies"
import { scenarioEffects } from "../conversation/adapters/scenario/effects"
import { makeStore } from "../store"
import { sendDraft } from "../conversation/adapters/store/slice"
import { sha256Digest } from "../conversation/adapters/browser/sha256"
import { loadEnvironment } from "../env/environment"

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }))
vi.mock("@tauri-apps/api/core", () => ({ invoke }))

describe("application dependency scope", () => {
  it("keeps explicit gateway authority distinct from derived endpoint discovery", async () => {
    const selected: string[] = []
    const clientConnect = vi.fn(async (options: NessaClientConnectOptions) => {
      const url =
        options.url ??
        (await options.endpointSource?.load({ stage: options.stage ?? "dev" }))
      if (!url) throw new Error("missing selected endpoint")
      selected.push(url)
      await options.credentialSource?.load({
        stage: options.stage ?? "dev",
        url,
        clientId: options.client.id,
      })
      return {
        productSession: {},
        connection: { getGatewayHealth: vi.fn(async () => ({})) },
        close: vi.fn(),
      } as unknown as WindowClient
    }) as unknown as typeof connectWindow

    const explicitEndpoint = { load: vi.fn(async () => "ws://127.0.0.1:9137") }
    const explicitCredential = { load: vi.fn(async () => "explicit-secret") }
    await createDependencies({
      environment: loadEnvironment({
        VITE_NESSA_GATEWAY_URL: "http://127.0.0.1:42177/path-is-an-origin-only-input",
      }),
      endpointSource: explicitEndpoint,
      credentialSource: explicitCredential,
      clientConnect,
    }).connectSession()

    expect(explicitEndpoint.load).not.toHaveBeenCalled()
    expect(explicitCredential.load).toHaveBeenCalledWith(
      expect.objectContaining({ url: "ws://127.0.0.1:42177" }),
    )

    const discoveredEndpoint = { load: vi.fn(async () => "ws://127.0.0.1:43177") }
    const discoveredCredential = { load: vi.fn(async () => "discovered-secret") }
    await createDependencies({
      environment: loadEnvironment({}),
      endpointSource: discoveredEndpoint,
      credentialSource: discoveredCredential,
      clientConnect,
    }).connectSession()

    expect(discoveredEndpoint.load).toHaveBeenCalledWith({ stage: "prod" })
    expect(discoveredCredential.load).toHaveBeenCalledWith(
      expect.objectContaining({ url: "ws://127.0.0.1:43177" }),
    )
    expect(selected).toEqual(["ws://127.0.0.1:42177", "ws://127.0.0.1:43177"])
  })

  it("routes real conversation operations through each injected adapter without sharing state", async () => {
    const first = makeStore(createDependencies({ conversation: scenarioEffects("echo") }))
    const second = makeStore(
      createDependencies({ conversation: scenarioEffects("echo") }),
    )
    await Promise.all([
      first.dispatch(sendDraft({ content: [{ type: "text", text: "first" }] })),
      second.dispatch(sendDraft({ content: [{ type: "text", text: "second" }] })),
    ])
    expect(first.getState().conversation.conversations[0]!.turns[1]).toMatchObject({
      text: "first",
    })
    expect(second.getState().conversation.conversations[0]!.turns[1]).toMatchObject({
      text: "second",
    })
    expect(first.getState().conversation.conversations[0]!.serverConversationId).not.toBe(
      second.getState().conversation.conversations[0]!.serverConversationId,
    )
    const disconnected = makeStore()
    await disconnected.dispatch(sendDraft({ content: [{ type: "text", text: "hello" }] }))
    expect(disconnected.getState().conversation.conversations[0]!.turns[0]).toMatchObject(
      { receipt: "failed" },
    )
    expect(disconnected.getState().conversation.conversations[0]!.turns).toHaveLength(1)
  })

  it("hands out the digest an upload is identified by, and takes a substitute for it", async () => {
    const bytes = new Blob(["abc"])
    expect(await createDependencies().digest(bytes)).toBe(await sha256Digest(bytes))
    const substitute = vi.fn(async () => `sha256:${"cd".repeat(32)}`)
    const scoped = createDependencies({ digest: substitute })
    expect(await scoped.digest(bytes)).toBe(`sha256:${"cd".repeat(32)}`)
    expect(substitute).toHaveBeenCalledExactlyOnceWith(bytes)
  })
})

const answering = (create: (sent: { sessionId: string }) => { sessionId: string }) =>
  answeringClient({
    "sessions.create": create,
    "agents.listDetails": () => described as AgentsListDetailsResult,
  }).client

const chats = {
  duringSetup: "00000000-0000-4000-8000-000000000001",
  afterSetup: "00000000-0000-4000-8000-000000000002",
  inPlace: "00000000-0000-4000-8000-000000000003",
  afterHandover: "00000000-0000-4000-8000-000000000004",
  first: "00000000-0000-4000-8000-000000000005",
  second: "00000000-0000-4000-8000-000000000006",
  third: "00000000-0000-4000-8000-000000000007",
}

it("asks Contacts once the window is connected (CHATVIEW-042)", async () => {
  const dependencies = createDependencies()
  const asked = dependencies.textMessages.people.ask("+16045550142")
  const mia = { names: ["Mia Chen"], complete: true }
  const { client } = answeringClient({
    "agents.listDetails": () => described as AgentsListDetailsResult,
    "messages.getPerson": () => mia,
  })
  dependencies.session.set(client as unknown as PanelSession)
  await expect(asked).resolves.toEqual(mia)
})

describe("the agent every conversation is created on", () => {
  beforeEach(() => {
    vi.resetModules()
    invoke.mockReset()
    vi.stubGlobal("window", { __TAURI_INTERNALS__: {} })
  })
  afterEach(() => vi.unstubAllGlobals())

  it("is asked for again while nobody has chosen, because setup finishes after the panel is usable", async () => {
    const { createDependencies } = await import("./dependencies")
    const create = vi.fn(({ sessionId }: { sessionId: string }) => ({
      sessionId,
    }))
    const dependencies = createDependencies()
    dependencies.session.set(answering(create) as unknown as PanelSession)

    invoke.mockResolvedValueOnce(null)
    await dependencies.conversation.create(chats.duringSetup)
    expect(create).toHaveBeenLastCalledWith({
      requestId: expect.any(String),
      sessionId: chats.duringSetup,
      agent: undefined,
    })

    invoke.mockResolvedValue("codex")
    await dependencies.conversation.create(chats.afterSetup)
    expect(create).toHaveBeenLastCalledWith({
      requestId: expect.any(String),
      sessionId: chats.afterSetup,
      agent: "codex",
    })
    expect(invoke).toHaveBeenCalledTimes(2)
  })

  it("is not asked at all once a surface with no host has handed its choice over", async () => {
    const { createDependencies } = await import("./dependencies")
    const create = vi.fn(({ sessionId }: { sessionId: string }) => ({
      sessionId,
    }))
    const dependencies = createDependencies()
    dependencies.session.set(answering(create) as unknown as PanelSession)

    dependencies.rememberChosenAgent("codex")
    await dependencies.conversation.create(chats.inPlace)
    expect(create).toHaveBeenLastCalledWith({
      requestId: expect.any(String),
      sessionId: chats.inPlace,
      agent: "codex",
    })
    expect(invoke).not.toHaveBeenCalled()
  })

  it("keeps a choice handed over while a host read was still in flight", async () => {
    const { createDependencies } = await import("./dependencies")
    const create = vi.fn(({ sessionId }: { sessionId: string }) => ({
      sessionId,
    }))
    const dependencies = createDependencies()
    dependencies.session.set(answering(create) as unknown as PanelSession)

    let answer!: (value: null) => void
    invoke.mockReturnValueOnce(
      new Promise<null>((resolve) => {
        answer = resolve
      }),
    )
    const asking = dependencies.conversation.create(chats.duringSetup)
    dependencies.rememberChosenAgent("codex")
    answer(null)
    await asking

    await dependencies.conversation.create(chats.afterHandover)
    expect(create).toHaveBeenLastCalledWith({
      requestId: expect.any(String),
      sessionId: chats.afterHandover,
      agent: "codex",
    })
    expect(invoke).toHaveBeenCalledTimes(1)
  })

  it("is asked for again after a host that could not answer, not settled for good", async () => {
    const { createDependencies } = await import("./dependencies")
    const create = vi.fn(({ sessionId }: { sessionId: string }) => ({
      sessionId,
    }))
    const dependencies = createDependencies()
    dependencies.session.set(answering(create) as unknown as PanelSession)

    invoke.mockRejectedValueOnce(new Error("the host is not up yet"))
    await dependencies.conversation.create(chats.first)
    expect(create).toHaveBeenLastCalledWith({
      requestId: expect.any(String),
      sessionId: chats.first,
      agent: undefined,
    })

    invoke.mockResolvedValue("codex")
    await dependencies.conversation.create(chats.second)
    expect(create).toHaveBeenLastCalledWith({
      requestId: expect.any(String),
      sessionId: chats.second,
      agent: "codex",
    })

    await dependencies.conversation.create(chats.third)
    expect(invoke).toHaveBeenCalledTimes(2)
    expect(create).toHaveBeenLastCalledWith({
      requestId: expect.any(String),
      sessionId: chats.third,
      agent: "codex",
    })
  })
})
