import { afterAll, beforeAll, describe, expect, it, vi } from "vitest"
import { type AddressInfo } from "node:net"
import { WebSocket, WebSocketServer } from "ws"

import { CallFailed, Refusal } from "../application/call-errors.js"
import { productGroups } from "../generated/product-groups.js"
import { connect, NessaClient } from "./nessa-client.js"
import { connect as connectFromNode, NessaClient as NodeClient } from "./node.js"
import { NessaClientConfig } from "../application/client-config.js"
import type { ComputeStartParams } from "../generated/product.js"
import { prepareSubmission } from "../application/prepared-submission.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import gatewayPorts from "../../../../protocol/defaults/gateway-ports.json"

describe("NessaClient.defaultUrl", () => {
  /**
   * The package keeps its own literal so its source stays self-contained, and
   * this is what stops that literal drifting from the one table. It named 7420
   * for a while — the port an installed Nessa holds through its background
   * service — so a client that omitted `url` reached the product gateway, or
   * nothing, instead of the dev one.
   */
  it("is the dev gateway in protocol/defaults/gateway-ports.json", () => {
    expect(NessaClient.defaultUrl).toBe(`ws://127.0.0.1:${gatewayPorts.stages.dev}`)
    expect(gatewayPorts.stages.dev).not.toBe(gatewayPorts.stages.prod)
  })
})

if (typeof globalThis.WebSocket === "undefined") {
  ;(globalThis as typeof globalThis & { WebSocket: typeof WebSocket }).WebSocket =
    WebSocket as unknown as typeof globalThis.WebSocket
}

const TOKEN = "test-token"
const CHALLENGE_NONCE = "test-challenge-nonce"
const CONVERSATION_ID = "00000000-0000-4000-8000-000000000001"

describe("NessaClient", () => {
  let wss: WebSocketServer
  let port: number
  let connections = 0

  beforeAll(async () => {
    wss = new WebSocketServer({ host: "127.0.0.1", port: 0 })
    wss.on("connection", (socket, request) => {
      connections += 1
      let seq = 0
      let connected = false
      const product = request.url === "/session"

      seq += 1
      socket.send(
        JSON.stringify({
          type: "event",
          event: "session.challenge",
          payload: {
            minVersion: 1,
            maxVersion: 1,
            nonce: CHALLENGE_NONCE,
            expiresAt: 2_000_000_000,
          },
          seq,
          stateVersion: 0,
        }),
      )

      socket.on("message", (raw) => {
        const frame = JSON.parse(String(raw)) as {
          type?: string
          id?: string
          method?: string
          params?: {
            credential?: string
            nonce?: string
            text?: string
            executionId?: string
            conversationId?: string
            requestId?: string
            surface?: { kind?: string; instance?: string }
          }
        }

        if (frame.method === "session.authenticate") {
          const surface = frame.params?.surface
          if (
            !product ||
            frame.params?.nonce !== CHALLENGE_NONCE ||
            frame.params?.credential !== TOKEN ||
            typeof surface?.kind !== "string" ||
            surface.kind.length === 0 ||
            typeof surface?.instance !== "string" ||
            surface.instance.length === 0
          ) {
            socket.send(
              JSON.stringify({
                type: "res",
                id: frame.id,
                ok: false,
                error: { code: "unauthorized", message: "invalid credential" },
              }),
            )
            socket.close()
            return
          }
          connected = true
          socket.send(
            JSON.stringify({
              type: "res",
              id: frame.id,
              ok: true,
              payload: {
                version: 1,
                gatewayId: "gateway-1",
                buildVersion: "0.2.1",
                principalId: "principal-1",
                organizationId: "organization-1",
                membershipId: "membership-1",
                credentialId: "credential-1",
                audienceId: "gateway-1",
                expiresAt: 2_000_000_000,
                grants: [
                  {
                    action: "organization.manage",
                    resource: { organizationId: "organization-1", id: "gateway-1" },
                  },
                ],
                complete: true,
                methods: [
                  "auth.session",
                  "server.health",
                  "credential.issue",
                  "credential.list",
                  "credential.revoke",
                ],
                additiveFutureField: true,
              },
            }),
          )
          return
        }

        const credential = {
          id: "issued-1",
          principalId: "agent-1",
          organizationId: "organization-1",
          audienceId: "gateway-1",
          issuedAt: 1_900_000_000,
          expiresAt: 1_900_086_400,
          revokedAt: null,
          grants: [
            {
              action: "machines.read",
              resource: { organizationId: "organization-1", id: "gateway-1" },
            },
          ],
        }
        if (product && frame.method === "credential.issue") {
          socket.send(
            JSON.stringify({
              type: "res",
              id: frame.id,
              ok: true,
              payload: { credential, secret: "issued-secret" },
            }),
          )
          return
        }
        if (product && frame.method === "auth.session") {
          socket.send(
            JSON.stringify({
              type: "res",
              id: frame.id,
              ok: true,
              payload: {
                version: 1,
                gatewayId: "gateway-1",
                buildVersion: "0.2.1",
                principalId: "principal-1",
                organizationId: "organization-1",
                membershipId: "membership-1",
                credentialId: "credential-1",
                audienceId: "gateway-1",
                expiresAt: 2_000_000_000,
                grants: [],
                complete: true,
                methods: ["auth.session", "server.health"],
              },
            }),
          )
          return
        }
        if (product && frame.method === "credential.list") {
          socket.send(
            JSON.stringify({
              type: "res",
              id: frame.id,
              ok: true,
              payload: { credentials: [credential] },
            }),
          )
          return
        }
        if (product && frame.method === "credential.revoke") {
          socket.send(
            JSON.stringify({
              type: "res",
              id: frame.id,
              ok: true,
              payload: { credentialId: "issued-1", revision: 2 },
            }),
          )
          return
        }
        if (frame.type !== "req" || !frame.id || !frame.method) {
          socket.send(
            JSON.stringify({
              type: "res",
              id: frame.id ?? "0",
              ok: false,
              error: { code: "invalid_request", message: "expected req frame" },
            }),
          )
          return
        }

        if (frame.method === "compute.start" || frame.method === "group.list") return
        if (frame.method === "conversation.steer") return

        if (frame.method === "server.health") {
          if (!connected) {
            socket.send(
              JSON.stringify({
                type: "res",
                id: frame.id,
                ok: false,
                error: { code: "not_connected", message: "connect required" },
              }),
            )
            return
          }
          socket.send(
            JSON.stringify({
              type: "res",
              id: frame.id,
              ok: true,
              payload: {
                ok: true,
                runtimeStatus: "ready",
                uptimeMs: 42,
              },
            }),
          )
          return
        }

        if (frame.method === "conversation.send") {
          if (!connected) {
            socket.send(
              JSON.stringify({
                type: "res",
                id: frame.id,
                ok: false,
                error: { code: "not_connected", message: "connect required" },
              }),
            )
            return
          }
          const executionId = frame.params?.executionId
          socket.send(
            JSON.stringify({
              type: "res",
              id: frame.id,
              ok: true,
              payload: { executionId, disposition: "queued" },
            }),
          )
          return
        }

        if (connected && frame.method === "conversation.create") {
          socket.send(
            JSON.stringify({
              type: "res",
              id: frame.id,
              ok: true,
              payload: { conversationId: frame.params?.conversationId },
            }),
          )
          return
        }
        if (connected && frame.method === "conversation.stop") {
          socket.send(
            JSON.stringify({
              type: "res",
              id: frame.id,
              ok: true,
              payload: {
                requestId: frame.params?.requestId,
                stage: "settled",
                outcome: "already_final",
              },
            }),
          )
          return
        }
        if (connected && frame.method === "conversation.subscribeEvents") {
          socket.send(
            JSON.stringify({
              type: "res",
              id: frame.id,
              ok: true,
              payload: { subscriptionId: "1" },
            }),
          )
          socket.send(
            JSON.stringify({
              type: "event",
              event: "conversation.events",
              payload: {
                subscriptionId: "1",
                cursor: "cursor-1",
                events: [
                  {
                    id: "cursor-1",
                    cursor: "cursor-1",
                    kind: "state.changed",
                    status: "opened",
                  },
                ],
              },
              seq: ++seq,
              stateVersion: 0,
            }),
          )
          return
        }
        if (connected && frame.method === "conversation.unsubscribe") {
          socket.send(
            JSON.stringify({ type: "res", id: frame.id, ok: true, payload: {} }),
          )
          return
        }

        socket.send(
          JSON.stringify({
            type: "res",
            id: frame.id,
            ok: false,
            error: { code: "unknown_method", message: frame.method },
          }),
        )
      })
    })
    await new Promise<void>((resolve) => wss.once("listening", resolve))
    port = (wss.address() as AddressInfo).port
  })

  afterAll(() => {
    for (const client of wss.clients) client.terminate()
    wss.close()
  })

  it("connects, completes handshake, and calls server.health", async () => {
    const client = await NessaClient.connect({
      stage: "ci",
      url: `ws://127.0.0.1:${port}`,
      role: "surface",
      surface: { kind: "panel", instance: "test" },
      client: { id: "test-client", version: "0.1.0", platform: "node" },
      auth: { credential: TOKEN },
    })

    expect(client.productSession.gatewayId).toBe("gateway-1")
    expect(client.sessionUrl).toBe(`ws://127.0.0.1:${port}/session`)

    const health = await client.server.health()
    expect(health).toEqual({
      ok: true,
      runtimeStatus: "ready",
      uptimeMs: 42,
    })

    const receipt = await client.conversation.submit(
      client.conversation.prepare(CONVERSATION_ID, "hey", [], [], {
        executionId: "execution",
        requestId: "action",
      }),
    )
    expect(receipt).toMatchObject({
      conversationId: CONVERSATION_ID,
      executionId: "execution",
      disposition: "queued",
      requestId: "action",
    })

    client.close()
    expect(client.sessionUrl).toBeUndefined()
  })

  it.each([
    ["any host", NessaClient],
    ["Node", NodeClient],
  ])("answers with the client class of the entrance for %s", async (_name, Client) => {
    const client = await Client.connect({
      stage: "ci",
      url: `ws://127.0.0.1:${port}`,
      role: "surface",
      surface: { kind: "cli", instance: "entrance" },
      client: { id: "entrance", version: "1", platform: "node" },
      auth: { credential: TOKEN },
    })
    client.close()
    expect(client.constructor).toBe(Client)
  })

  describe.each([
    ["any host", connect],
    ["Node", connectFromNode],
  ])("connect for %s", (_name, open) => {
    const options = () => ({
      stage: "ci" as const,
      url: `ws://127.0.0.1:${port}`,
      role: "surface" as const,
      surface: { kind: "cli" as const, instance: "groups" },
      client: { id: "groups", version: "1", platform: "node" as const },
      auth: { credential: TOKEN },
    })

    it("[GROUPS-005|test|groups-over-the-connection] calls, is refused, and ends with its connection", async () => {
      const before = connections
      const client = await open(options())
      const states: string[] = []
      const closed = vi.fn()
      client.onConnectionStateChange((state) => states.push(state.status))
      client.onClose(closed)
      expect(client.connectionState.status).toBe("connected")
      expect(await client.connection.getGatewayHealth()).toMatchObject({ uptimeMs: 42 })
      const refused = await client.projects.list({}).catch((error: unknown) => error)
      expect(refused).toBeInstanceOf(Refusal)
      expect(refused).toMatchObject({ method: "channel.list", code: "unknown_method" })
      expect(connections).toBe(before + 1)

      client.close()
      expect(client.connectionState.status).toBe("closed")
      expect(states).toEqual(["closed"])
      expect(closed).toHaveBeenCalledOnce()
      const late = await client.connection
        .getGatewayHealth()
        .catch((error: unknown) => error)
      expect(late).toBeInstanceOf(CallFailed)
      expect(late).toMatchObject({ applied: "no" })
    })

    it("[GROUPS-004|test|waits-for-the-method] gives a slow method its own time", async () => {
      const client = await open({
        ...options(),
        config: new NessaClientConfig({ requestTimeoutMs: 300 }),
      })
      const failure = (call: Promise<unknown>) =>
        call.then(
          () => undefined,
          (error: unknown) => error,
        )
      const slow = failure(client.machines.startComputeGroup({} as ComputeStartParams))
      expect(await failure(client.organization.listGroups({}))).toMatchObject({
        reason: "timed_out",
      })
      client.close()
      expect(await slow).toMatchObject({ method: "compute.start", reason: "lost" })
    })

    it("answers with the groups and its connection, and nothing else", async () => {
      const client = await open(options())
      client.close()
      expect(Object.keys(client).sort()).toEqual(
        [
          ...Object.keys(productGroups),
          "connectionState",
          "onConnectionStateChange",
          "onClose",
          "close",
          "files",
        ].sort(),
      )
    })
  })

  it.each([
    ["any host", NessaClient],
    ["Node", NodeClient],
  ])(
    "[GROUPS-005|test|class-and-groups-share] gives the class for %s the groups on its own connection",
    async (_name, Client) => {
      const before = connections
      const client = await Client.connect({
        stage: "ci",
        url: `ws://127.0.0.1:${port}`,
        role: "surface",
        surface: { kind: "cli", instance: "shared" },
        client: { id: "shared", version: "1", platform: "node" },
        auth: { credential: TOKEN },
      })
      expect(await client.server.health()).toMatchObject({ uptimeMs: 42 })
      expect(await client.calls.connection.getGatewayHealth()).toMatchObject({
        uptimeMs: 42,
      })
      expect(connections).toBe(before + 1)
      client.close()
      await expect(client.calls.connection.getGatewayHealth()).rejects.toBeInstanceOf(
        CallFailed,
      )
      const review = { conversationId: crypto.randomUUID(), review: "a".repeat(32) }
      await expect(client.chat.readReview(review)).rejects.toMatchObject({
        name: "CallFailed",
        reason: "not_connected",
      })
    },
  )

  it("[GROUPS-010|test|message-as-prepared] sends within the time the connection was given", async () => {
    const client = await NessaClient.connect({
      stage: "ci",
      url: `ws://127.0.0.1:${port}`,
      role: "surface",
      surface: { kind: "cli", instance: "chat" },
      client: { id: "chat", version: "1", platform: "node" },
      auth: { credential: TOKEN },
      config: new NessaClientConfig({ requestTimeoutMs: 300 }),
    })
    const message = prepareSubmission({
      conversationId: CONVERSATION_ID,
      executionId: "turn",
      requestId: "one",
      mode: "steering",
      text: "Hello",
    })
    const askedAt = performance.now()
    await expect(client.chat.send(message)).rejects.toMatchObject({
      reason: "timed_out",
      applied: "unknown",
    })
    expect(performance.now() - askedAt).toBeGreaterThan(250)
    client.close()
  })

  it("[GROUPS-007|test|class-and-groups-share] refuses one broken answer the same way for the class and its groups", async () => {
    const reported = vi.spyOn(console, "error").mockImplementation(() => undefined)
    const client = await NessaClient.connect({
      stage: "ci",
      url: `ws://127.0.0.1:${port}`,
      role: "surface",
      surface: { kind: "cli", instance: "answers" },
      client: { id: "answers", version: "1", platform: "node" },
      auth: { credential: TOKEN },
    })
    const { revokeCredential } = client.calls.organization
    await expect(revokeCredential({ credentialId: "issued-1" })).resolves.toMatchObject({
      revision: 2,
    })
    const asked = { credentialId: "issued-2" }
    const broken =
      "Invalid credential.revoke answer: the answer is for another credentialId"
    await expect(revokeCredential(asked)).rejects.toMatchObject({
      reason: "unreadable",
      applied: "unknown",
      cause: { message: broken },
    })
    await expect(client.credentials.revoke("issued-2")).rejects.toMatchObject({
      cause: { message: broken },
    })
    expect(reported.mock.calls).toEqual([[broken], [broken]])
    reported.mockRestore()
    client.close()
  })

  it("routes four public thread methods through the existing authenticated session", async () => {
    const client = await NessaClient.connect({
      stage: "ci",
      url: `ws://127.0.0.1:${port}`,
      role: "surface",
      surface: { kind: "cli", instance: "threads" },
      client: { id: "thread-client", version: "1", platform: "node" },
      auth: { credential: TOKEN },
    })
    try {
      const { conversationId } = await client.createThread({
        conversationId: CONVERSATION_ID,
      })
      const stream = await client.subscribe(conversationId)
      try {
        const receipt = await client.sendMessage(conversationId, "hello", {
          requestId: "one-message",
        })
        expect(receipt.executionId).toBe("one-message")
        const iterator = stream[Symbol.asyncIterator]()
        expect((await iterator.next()).value).toMatchObject({
          cursor: "cursor-1",
          events: [{ kind: "state.changed", status: "opened" }],
        })
        expect(
          await client.stopThread(conversationId, { executionId: receipt.executionId }),
        ).toMatchObject({ outcome: "already_final" })
      } finally {
        await stream.close()
      }
    } finally {
      client.close()
    }
  })

  it("rejects invalid credentials with NessaRpcError", async () => {
    try {
      await NessaClient.connect({
        stage: "ci",
        url: `ws://127.0.0.1:${port}`,
        role: "surface",
        surface: { kind: "panel", instance: "test" },
        client: { id: "test-client", version: "0.1.0", platform: "node" },
        auth: { credential: "wrong" },
      })
      expect.unreachable("expected connect to reject")
    } catch (error) {
      expect(error).toBeInstanceOf(NessaRpcError)
      expect((error as NessaRpcError).code).toBe("unauthorized")
      expect((error as NessaRpcError).message).toBe("invalid credential")
    }
  })

  it("uses /session and requires a successful product handshake", async () => {
    const client = await NessaClient.connect({
      profile: "product",
      stage: "ci",
      url: `ws://127.0.0.1:${port}`,
      role: "surface",
      surface: { kind: "cli", instance: "admin" },
      client: { id: "admin-cli", version: "0.1.0", platform: "node" },
      auth: { credential: TOKEN },
    })

    expect(client.profile).toBe("product")
    expect(client.productSession).toMatchObject({
      principalId: "principal-1",
      organizationId: "organization-1",
      expiresAt: 2_000_000_000,
      methods: expect.arrayContaining(["server.health", "credential.issue"]),
    })
    expect(await client.auth.session()).toMatchObject({
      credentialId: "credential-1",
      methods: ["auth.session", "server.health"],
    })
    const issue = await client.credentials.issue({
      requestId: "command-1",
      principal: { id: "agent-1", kind: "agent" },
      membership: {
        id: "membership-agent-1",
        principalId: "agent-1",
        organizationId: "organization-1",
        role: "member",
        state: "active",
      },
      expiresAt: 1_900_086_400,
      grants: [
        {
          action: "machines.read",
          resource: { organizationId: "organization-1", id: "gateway-1" },
        },
      ],
    })
    expect(issue).toMatchObject({
      credential: { id: "issued-1" },
      secret: "issued-secret",
    })
    expect(await client.credentials.list()).toMatchObject({
      credentials: [{ id: "issued-1" }],
    })
    expect(await client.credentials.revoke("issued-1", "command-2")).toEqual({
      requestId: "command-2",
      credentialId: "issued-1",
      revision: 2,
    })
    client.close()
  })

  it("closes and rejects a failed product handshake without exposing the credential", async () => {
    await expect(
      NessaClient.connect({
        profile: "product",
        stage: "ci",
        url: `ws://127.0.0.1:${port}`,
        role: "surface",
        surface: { kind: "cli", instance: "admin" },
        client: { id: "admin-cli", version: "0.1.0", platform: "node" },
        auth: { credential: "private-wrong-value" },
      }),
    ).rejects.toMatchObject({ code: "unauthorized", message: "invalid credential" })
  })
})
