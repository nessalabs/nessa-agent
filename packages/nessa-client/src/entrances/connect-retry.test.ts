import "../protocol/product-shapes-at-once.js"
import { NessaClientConfig } from "../application/client-config.js"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { connectWindow } from "./connected-client.js"
import { NessaProtocolCompatibilityError } from "../application/protocol-compatibility-error.js"
import { NessaEndpointDiscoveryError } from "../ports/gateway-endpoint.js"
import { NessaGatewayIdentityError } from "../application/managed-session.js"
import {
  retryProductConnection,
  resolveConnectRetry,
} from "../application/connect-retry.js"
import { RetryableConnectError } from "../ports/retryable-connect-error.js"
import { nodeGatewayEndpointSource } from "../transport/local-gateway-endpoint.js"
import { createHash } from "node:crypto"
import { mkdir, mkdtemp, rm, symlink, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

type Scenario =
  | "ready"
  | "different-gateway"
  | "no-open"
  | "no-challenge"
  | "drop"
  | "timeout"
  | "denied"
  | "auth-close"
  | "incompatible"
  | "malformed"
  | "error-before-open"
  | "close-before-open"
  | "malformed-ready"
  | "send-error"
  | "late-ready"
  | "gone-after-ready"
let scenarios: Scenario[]
let sockets: FakeSocket[]
class FakeSocket extends EventTarget {
  static OPEN = 1
  readyState = 0
  sent: { id: string; method: string; params: { nonce: string } }[] = []
  readonly nonce: string
  readonly scenario: Scenario
  constructor(readonly url: string) {
    super()
    this.nonce = `nonce-${sockets.length}`
    this.scenario = scenarios.shift() ?? "ready"
    sockets.push(this)
    if (this.scenario === "no-open") return
    setTimeout(() => {
      if (this.scenario === "error-before-open") {
        this.dispatchEvent(new Event("error"))
        return
      }
      if (this.scenario === "close-before-open") {
        this.close(1012)
        return
      }
      this.readyState = 1
      this.dispatchEvent(new Event("open"))
      if (this.scenario === "no-challenge") return
      this.message({
        type: "event",
        event: "connection.challenged",
        seq: 1,
        stateVersion: 0,
        payload:
          this.scenario === "malformed"
            ? {}
            : {
                minVersion: this.scenario === "incompatible" ? 2 : 1,
                maxVersion: this.scenario === "incompatible" ? 3 : 1,
                nonce: this.nonce,
                expiresAtSeconds: 2_000_000_000,
              },
      })
    }, 0)
  }
  message(value: unknown) {
    this.dispatchEvent(new MessageEvent("message", { data: JSON.stringify(value) }))
  }
  send(raw: string) {
    const frame = JSON.parse(raw)
    this.sent.push(frame)
    if (this.scenario === "timeout") return
    if (this.scenario === "gone-after-ready" && this.sent.length > 1) return
    if (this.scenario === "send-error") throw new Error("transport failed")
    if (this.scenario === "late-ready") {
      setTimeout(
        () => this.message({ type: "res", id: frame.id, ok: true, payload: {} }),
        100,
      )
      this.close(1006)
      return
    }
    if (this.scenario === "malformed-ready") {
      this.message({ type: "res", id: frame.id, ok: true, payload: {} })
      return
    }
    if (this.scenario === "drop") return this.close(1006)
    if (this.scenario === "auth-close") return this.close(4001)
    if (this.scenario === "denied") {
      this.message({
        type: "res",
        id: frame.id,
        ok: false,
        error: { code: "not_signed_in", message: "Invalid credential" },
      })
      return
    }
    this.message({
      type: "res",
      id: frame.id,
      ok: true,
      payload: {
        version: 1,
        gatewayId:
          this.scenario === "different-gateway" ? "different-gateway" : "gateway",
        buildVersion: "0.2.1",
        audienceId: "gateway",
        principalId: "reader",
        organizationId: "org",
        membershipId: "membership",
        credentialId: "credential",
        expiresAtSeconds: 2_000_000_000,
        grants: [],
        complete: true,
        methods: ["connection.get"],
      },
    })
  }
  close(code = 1000) {
    this.readyState = 3
    this.dispatchEvent(Object.assign(new Event("close"), { code, reason: "" }))
  }
}

const options = {
  profile: "product" as const,
  role: "surface" as const,
  surface: { kind: "cli" as const, instance: "test" },
  client: { id: "test", version: "1", platform: "node" as const },
  auth: { credential: "never-print-this-secret" },
  endpointSource: { load: async () => undefined },
}

beforeEach(() => {
  scenarios = []
  sockets = []
  vi.useFakeTimers()
  vi.stubGlobal("WebSocket", FakeSocket)
})
afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

const settle = () => vi.advanceTimersByTimeAsync(120_000)

async function connect(
  retry?: import("../application/connect-retry.js").ProductConnectRetryOptions,
) {
  const result = Promise.resolve()
    .then(() => connectWindow({ ...options, config: new NessaClientConfig({ retry }) }))
    .then(
      (client) => ({ client, error: undefined }),
      (error: Error) => ({ client: undefined, error }),
    )
  await settle()
  return result
}

describe("product connection recovery", () => {
  it("verifies discovery before loading or sending credentials", async () => {
    const order: string[] = []
    const result = connectWindow({
      ...options,
      auth: undefined,
      endpointSource: {
        async load() {
          order.push("endpoint")
          return "ws://127.0.0.1:9137"
        },
      },
      credentialSource: {
        async load({ url }) {
          order.push(`credential:${url}`)
          return "discovered-credential"
        },
      },
    })
    await settle()
    const client = await result
    expect(order).toEqual(["endpoint", "credential:ws://127.0.0.1:9137"])
    expect(sockets[0].url).toBe("ws://127.0.0.1:9137/connection")
    client.close()
  })

  it("never asks for a credential when present discovery is untrustworthy", async () => {
    const credential = vi.fn()
    const result = connectWindow({
      ...options,
      auth: undefined,
      endpointSource: {
        async load() {
          throw new NessaEndpointDiscoveryError("identity mismatch")
        },
      },
      credentialSource: { load: credential },
    })
    await expect(result).rejects.toBeInstanceOf(NessaEndpointDiscoveryError)
    expect(credential).not.toHaveBeenCalled()
    expect(sockets).toHaveLength(0)
  })

  it.runIf(process.platform !== "win32")(
    "sends no credential or auth frame for a symlinked endpoint namespace",
    async () => {
      const root = await mkdtemp(join(tmpdir(), "nessa-connect-endpoint-"))
      const outside = await mkdtemp(join(tmpdir(), "nessa-connect-outside-"))
      try {
        await mkdir(join(outside, "logs"), { mode: 0o700 })
        await writeFile(join(outside, "logs/gateway-endpoint.json"), "{}", {
          mode: 0o600,
        })
        await symlink(outside, join(root, "dev"))
        const endpointSource = await nodeGatewayEndpointSource({
          dataDir: root,
          uid: process.getuid?.(),
          request: vi.fn(),
        })
        const credential = vi.fn()
        await expect(
          connectWindow({
            ...options,
            auth: undefined,
            endpointSource,
            credentialSource: { load: credential },
          }),
        ).rejects.toBeInstanceOf(NessaEndpointDiscoveryError)
        expect(credential).not.toHaveBeenCalled()
        expect(sockets).toHaveLength(0)
      } finally {
        await rm(root, { recursive: true })
        await rm(outside, { recursive: true })
      }
    },
  )

  it("[GROUPS-009|test|on-the-gateway-of-now] rediscovers and reloads credentials before each managed reconnect", async () => {
    const endpoints = ["ws://127.0.0.1:9137", "ws://127.0.0.1:9138"]
    const endpointSource = { load: vi.fn(async () => endpoints.shift()) }
    const credentialSource = { load: vi.fn(async () => "current-credential") }
    const connecting = connectWindow({
      ...options,
      auth: undefined,
      endpointSource,
      credentialSource,
      pinGatewayIdentity: true,
      config: new NessaClientConfig({
        reconnect: { initialDelayMs: 0, maxDelayMs: 0, jitter: false },
      }),
    })
    await settle()
    const client = await connecting
    sockets[0].close(1012)
    await settle()
    expect(sockets.map((socket) => socket.url)).toEqual([
      "ws://127.0.0.1:9137/connection",
      "ws://127.0.0.1:9138/connection",
    ])
    expect(endpointSource.load).toHaveBeenCalledTimes(2)
    expect(credentialSource.load).toHaveBeenCalledTimes(2)

    const stored = {
      digest: `sha256:${"b".repeat(64)}`,
      mediaType: "image/png",
      size: 7,
    }
    const uploadRequest = vi.fn(
      async (_target: string, _init?: RequestInit) =>
        new Response(JSON.stringify(stored), { status: 200 }),
    )
    vi.stubGlobal("fetch", uploadRequest)
    const ticket = "a".repeat(64)
    await expect(
      client.files.upload({ ticket, mediaType: "image/png", bytes: new Blob(["again"]) }),
    ).resolves.toEqual(stored)
    expect(uploadRequest.mock.calls.map(([target]) => target)).toEqual([
      "http://127.0.0.1:9138/attachments",
    ])
    expect(uploadRequest.mock.calls[0]?.[1]).toMatchObject({
      headers: { "x-nessa-upload-ticket": ticket },
    })

    const bytes = new TextEncoder().encode("<!doctype html>")
    const sha256 = createHash("sha256").update(bytes).digest("hex")
    const described = { ticket: "a".repeat(43), size: bytes.byteLength, sha256 }
    const resourceRequest = vi.fn(async () => new Response(bytes, { status: 200 }))
    vi.stubGlobal("fetch", resourceRequest)
    await expect(client.files.readAppResource(described)).resolves.toEqual(bytes)
    expect(resourceRequest).toHaveBeenCalledExactlyOnceWith(
      "http://127.0.0.1:9138/mcp-resources",
      expect.objectContaining({
        method: "GET",
        headers: { "x-nessa-resource-ticket": described.ticket },
      }),
    )

    const file = {
      artifactId: "ab".repeat(16),
      digest: `sha256:${sha256}`,
      mediaType: "text/html",
      size: bytes.byteLength,
    }
    const asked = vi.spyOn(sockets[1], "send").mockImplementation(() => {})
    const reading = client.files.read(file)
    const frame = JSON.parse(asked.mock.calls[0][0])
    expect(frame).toMatchObject({
      method: "artifacts.read",
      params: { ...file, offset: 0, maxBytes: 32768 },
    })
    sockets[1].message({
      type: "res",
      id: frame.id,
      ok: true,
      payload: {
        requestId: frame.params.requestId,
        offset: 0,
        data: Buffer.from(bytes).toString("base64"),
      },
    })
    expect(await (await reading).text()).toBe("<!doctype html>")

    const caller = new AbortController()
    const left = client.files.read(file, caller)
    caller.abort()
    await expect(left).rejects.toMatchObject({ reason: "cancelled" })

    client.close()
    await expect(client.files.readAppResource(described)).rejects.toMatchObject({
      reason: "not_connected",
      applied: "no",
    })
  })

  it("[GROUPS-009|test|on-the-gateway-of-now] rejects a different gateway before restoring a pinned client's events or RPCs", async () => {
    scenarios = ["ready", "different-gateway"]
    const connecting = connectWindow({ ...options, pinGatewayIdentity: true })
    await settle()
    const client = await connecting
    const states = vi.fn()
    const listed = vi.fn()
    client.onConnectionStateChange(states)
    client.on("terminals.listChanged", listed)

    sockets[0].close(1012)
    await settle()
    sockets[1].message({
      type: "event",
      event: "terminals.listChanged",
      seq: 2,
      stateVersion: 0,
      payload: { terminals: [] },
    })
    const file = {
      artifactId: "ab".repeat(16),
      digest: `sha256:${"b".repeat(64)}`,
      mediaType: "image/png",
      size: 7,
    }
    const away = { reason: "not_connected", applied: "no" }
    await expect(client.window.listTerminals()).rejects.toMatchObject(away)
    await expect(client.files.read(file)).rejects.toMatchObject(away)
    await expect(
      client.files.upload({
        ticket: "a".repeat(64),
        mediaType: "image/png",
        bytes: new Blob(["payload"]),
      }),
    ).rejects.toMatchObject(away)
    expect(client.connectionState).toMatchObject({
      status: "closed",
      error: expect.any(NessaGatewayIdentityError),
    })
    expect(states.mock.calls.map(([state]) => state.status)).toEqual([
      "reconnecting",
      "closed",
    ])
    expect(sockets[1].readyState).toBe(3)
    expect(sockets[1].sent.map(({ method }) => method)).toEqual([
      "connection.authenticate",
    ])
    expect(listed).not.toHaveBeenCalled()
  })

  it("[CALL-012|test|gone-gateway] connects again when a connected gateway no longer answers", async () => {
    scenarios = ["gone-after-ready", "ready"]
    const connecting = connectWindow(options)
    await vi.advanceTimersByTimeAsync(1_000)
    const client = await connecting
    const states: string[] = []
    client.onConnectionStateChange(({ status }) => states.push(status))
    await vi.advanceTimersByTimeAsync(40_000)
    expect(states).toEqual(["reconnecting", "connected"])
    expect(sockets).toHaveLength(2)
    expect(sockets[0].sent.map(({ method }) => method)).toEqual([
      "connection.authenticate",
      "connection.get",
    ])
    expect(sockets[0].readyState).toBe(3)
    client.close()
    expect(vi.getTimerCount()).toBe(0)
  })

  it("[CALL-012|test|quiet-gateway] keeps a quiet connection whose gateway answers", async () => {
    const connecting = connectWindow(options)
    await vi.advanceTimersByTimeAsync(1_000)
    const client = await connecting
    await vi.advanceTimersByTimeAsync(3_600_000)
    expect(sockets).toHaveLength(1)
    expect(client.connectionState.status).toBe("connected")
    client.close()
    expect(vi.getTimerCount()).toBe(0)
  })

  it("lets an unpinned client recover across gateway identities", async () => {
    scenarios = ["ready", "different-gateway"]
    const connecting = connectWindow(options)
    await settle()
    const client = await connecting
    sockets[0].close(1012)
    await settle()
    expect(client.productSession.gatewayId).toBe("different-gateway")
    expect(client.connectionState.status).toBe("connected")
    client.close()
  })

  it("uses a verified publication outside dev", async () => {
    const connecting = connectWindow({
      ...options,
      stage: "prod",
      endpointSource: { load: async () => "wss://gateway.example.test" },
    })
    await settle()
    const client = await connecting
    expect(sockets[0]?.url).toBe("wss://gateway.example.test/connection")
    client.close()
  })

  it("preserves the explicit-URL requirement outside dev when publication is absent", async () => {
    const result = connectWindow({
      ...options,
      stage: "prod",
      endpointSource: { load: async () => undefined },
    })
    await expect(result).rejects.toThrow("url is required for the prod stage")
    expect(sockets).toHaveLength(0)
  })

  it.each([
    "no-open",
    "no-challenge",
    "drop",
    "timeout",
    "error-before-open",
    "close-before-open",
    "send-error",
    "late-ready",
  ] as Scenario[])("recovers from %s with a fresh socket and nonce", async (scenario) => {
    scenarios = [scenario, "ready"]
    const { client, error } = await connect()
    expect(error).toBeUndefined()
    expect(client?.connectionState.status).toBe("connected")
    expect(sockets).toHaveLength(2)
    expect(sockets[0].readyState).toBe(3)
    expect(sockets[1].sent[0].params.nonce).toBe("nonce-1")
    expect(sockets.every((socket) => socket.url.endsWith("/connection"))).toBe(true)
    client?.close()
    expect(vi.getTimerCount()).toBe(0)
  })

  it("stops after three attempts and cleans up all timers and sockets", async () => {
    scenarios = ["no-challenge", "no-challenge", "no-challenge"]
    const { error } = await connect()
    expect(error?.message).toBe("connection.challenged timeout")
    expect(sockets).toHaveLength(3)
    expect(sockets.every((socket) => socket.readyState === 3)).toBe(true)
    expect(vi.getTimerCount()).toBe(0)
  })

  it.each([
    "denied",
    "auth-close",
    "incompatible",
    "malformed",
    "malformed-ready",
  ] as Scenario[])("does not retry %s", async (scenario) => {
    scenarios = [scenario]
    const { error } = await connect()
    expect(error).toBeInstanceOf(Error)
    expect(error?.message).not.toContain(options.auth.credential)
    expect(sockets).toHaveLength(1)
    expect(sockets[0].readyState).toBe(3)
    expect(vi.getTimerCount()).toBe(0)
    if (scenario === "incompatible") {
      expect(error).toBeInstanceOf(NessaProtocolCompatibilityError)
      expect(error).toMatchObject({
        code: "protocol_incompatible",
        clientMinVersion: 1,
        clientMaxVersion: 1,
        serverMinVersion: 2,
        serverMaxVersion: 3,
      })
      expect(error?.message).toContain("Client supports 1–1; gateway supports 2–3")
      expect(sockets[0].sent).toEqual([])
    }
  })

  it("settles 250 concurrent sessions with a repeatable mixed-failure schedule and no leftover timers", async () => {
    let seed = 0x12345678
    const failures: Scenario[] = [
      "no-open",
      "no-challenge",
      "drop",
      "timeout",
      "denied",
      "auth-close",
      "incompatible",
      "malformed",
      "error-before-open",
      "close-before-open",
      "malformed-ready",
      "send-error",
      "late-ready",
    ]
    scenarios = Array.from({ length: 250 }, () => {
      seed ^= seed << 13
      seed ^= seed >>> 17
      seed ^= seed << 5
      return failures[(seed >>> 0) % failures.length]
    })
    const permanent = scenarios.filter((scenario) =>
      ["denied", "auth-close", "incompatible", "malformed", "malformed-ready"].includes(
        scenario,
      ),
    ).length
    const result = Promise.all(
      Array.from({ length: 250 }, () =>
        connectWindow(options).then(
          (client) => {
            client.close()
            return "ready"
          },
          () => "rejected",
        ),
      ),
    )
    await settle()
    const values = await result
    expect(values.filter((value) => value === "rejected")).toHaveLength(permanent)
    expect(values.filter((value) => value === "ready")).toHaveLength(250 - permanent)
    expect(sockets).toHaveLength(500 - permanent)
    expect(sockets.every((socket) => socket.readyState === 3)).toBe(true)
    for (const socket of sockets) {
      expect(socket.sent.length).toBeLessThanOrEqual(1)
      if (socket.sent.length) expect(socket.sent[0].params.nonce).toBe(socket.nonce)
    }
    expect(vi.getTimerCount()).toBe(0)
  })

  it("honors a caller's attempt limit, including disabling retries", async () => {
    for (const maxAttempts of [1, 4]) {
      sockets = []
      scenarios = Array.from({ length: maxAttempts }, () => "drop")
      const { error } = await connect({ maxAttempts, initialDelayMs: 0, maxDelayMs: 0 })
      expect(error).toBeInstanceOf(Error)
      expect(sockets).toHaveLength(maxAttempts)
      expect(vi.getTimerCount()).toBe(0)
    }
  })

  it.each([
    { maxAttempts: 0 },
    { maxAttempts: Infinity },
    { maxAttempts: 1.5 },
    { initialDelayMs: -1 },
    { initialDelayMs: NaN },
    { maxDelayMs: 2_147_483_648 },
    { initialDelayMs: 500, maxDelayMs: 100 },
  ])("rejects invalid retry configuration before opening a socket: %j", async (retry) => {
    const { error } = await connect(retry)
    expect(error?.message).toContain("retry.")
    expect(sockets).toHaveLength(0)
  })

  it("honors the backoff cap and disabling jitter", async () => {
    const delays: number[] = []
    let attempts = 0
    const policy = resolveConnectRetry({
      maxAttempts: 4,
      initialDelayMs: 100,
      maxDelayMs: 150,
      jitter: false,
    })
    const random = vi.fn()
    await retryProductConnection(
      async () => {
        if (++attempts < 4) throw new RetryableConnectError("temporary")
      },
      {
        wait: async (ms) => {
          delays.push(ms)
        },
        random,
      },
      policy,
    )
    expect(delays).toEqual([100, 150, 150])
    expect(random).not.toHaveBeenCalled()
  })

  it("backs off with bounded jitter between attempts", async () => {
    const delays: number[] = []
    let attempts = 0
    await expect(
      retryProductConnection(
        async () => {
          if (++attempts < 3) throw new RetryableConnectError("temporary failure")
          return "ready"
        },
        {
          random: () => 0.5,
          wait: async (ms) => {
            delays.push(ms)
          },
        },
      ),
    ).resolves.toBe("ready")
    expect(delays).toEqual([187.5, 375])
  })
})
