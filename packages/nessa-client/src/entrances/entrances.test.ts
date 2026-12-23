import { mkdtemp, mkdir, rm, writeFile } from "node:fs/promises"
import { createServer } from "node:http"
import type { AddressInfo } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import process from "node:process"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type { NessaClientConnectOptions } from "../application/options.js"
import { NessaCredentialUnavailableError } from "../ports/credential-source.js"
import * as anyHost from "../index.js"
import * as node from "./node.js"

const options: NessaClientConnectOptions = {
  role: "surface",
  surface: { kind: "cli", instance: "test" },
  client: { id: "test", version: "1", platform: "node" },
}
const elsewhere = "ws://127.0.0.1:9/session"
const instance = "0b8f1c52-6d0e-4b7c-9a44-3a1f3c1d2e4f"

let home: string
const opened = vi.fn((_url: string) => {
  throw new Error("opened")
})
const stops: (() => Promise<void>)[] = []

async function assignCredential() {
  const folder = join(home, "dev", "auth", "surfaces")
  await mkdir(folder, { recursive: true, mode: 0o700 })
  await writeFile(join(folder, "test.token"), "secret", { mode: 0o600 })
}

async function publishGateway(): Promise<string> {
  const server = createServer((_request, response) => {
    response.setHeader("x-nessa-endpoint-instance", instance)
    response.setHeader("x-nessa-endpoint-process-id", String(process.pid))
    response.end()
  })
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done))
  stops.push(() => new Promise((done) => void server.close(() => done())))
  const webSocketUrl = `ws://127.0.0.1:${(server.address() as AddressInfo).port}`
  const folder = join(home, "dev", "logs")
  await mkdir(folder, { recursive: true, mode: 0o700 })
  await writeFile(
    join(folder, "gateway-endpoint.json"),
    JSON.stringify({ webSocketUrl, endpointInstance: instance, processId: process.pid }),
    { mode: 0o600 },
  )
  return `${webSocketUrl}/session`
}

beforeEach(async () => {
  home = await mkdtemp(join(tmpdir(), "nessa-entrances-"))
  vi.stubEnv("NESSA_DATA_DIR", home)
  vi.stubEnv("NESSA_INSTANCE", undefined)
  vi.stubGlobal("WebSocket", opened)
  opened.mockClear()
})

afterEach(async () => {
  vi.unstubAllEnvs()
  vi.unstubAllGlobals()
  for (const stop of stops.splice(0)) await stop()
  await rm(home, { recursive: true, force: true })
})

describe("the entrance for any host", () => {
  it("reads neither the local gateway's address nor a local credential", async () => {
    await publishGateway()
    await assignCredential()
    await expect(anyHost.NessaClient.connect(options)).rejects.toBeInstanceOf(
      NessaCredentialUnavailableError,
    )
    expect(opened).not.toHaveBeenCalled()
    const auth = { credential: "given" }
    await expect(anyHost.NessaClient.connect({ ...options, auth })).rejects.toThrow(
      "opened",
    )
    expect(opened).toHaveBeenLastCalledWith("ws://127.0.0.1:7421/session")
  })
})

describe("the entrance for Node", () => {
  it("finds the published gateway and the assigned credential, even called unbound", async () => {
    const url = await publishGateway()
    const { connect } = node.NessaClient
    await expect(connect(options)).rejects.toBeInstanceOf(NessaCredentialUnavailableError)
    expect(opened).not.toHaveBeenCalled()
    await assignCredential()
    await expect(connect(options)).rejects.toThrow("opened")
    expect(opened).toHaveBeenLastCalledWith(url)
  })

  it("looks for nothing the caller gave", async () => {
    await publishGateway()
    const credentialSource = { load: vi.fn(async () => "own") }
    await expect(
      node.NessaClient.connect({ ...options, url: elsewhere, credentialSource }),
    ).rejects.toThrow("opened")
    expect(credentialSource.load).toHaveBeenCalledOnce()
    expect(opened).toHaveBeenLastCalledWith(elsewhere)

    const endpointSource = { load: vi.fn(async () => elsewhere) }
    await expect(
      node.NessaClient.connect({
        ...options,
        endpointSource,
        credentialSource,
        auth: { credential: "given" },
      }),
    ).rejects.toThrow("opened")
    expect(endpointSource.load).toHaveBeenCalledOnce()
    expect(credentialSource.load).toHaveBeenCalledOnce()
    expect(opened).toHaveBeenLastCalledWith(elsewhere)
  })

  it("has its own client class and its own guest reach", () => {
    expect(node.NessaClient).not.toBe(anyHost.NessaClient)
    expect(node.guestReaches).not.toBe(anyHost.guestReaches)
    expect(node.guestReachPorts).not.toBe(anyHost.guestReachPorts)
  })

  it("opens guest sessions with the assigned credential", async () => {
    const reach = {
      org: {},
      laptop: {},
      connect: { ...options, url: elsewhere },
      changed: () => {},
    } as unknown as node.GuestReachOptions
    const signal = new AbortController().signal
    const open = (ports: { open: node.GuestReachPorts<node.NessaClient>["open"] }) =>
      ports.open("gateway", signal)
    await expect(open(node.guestReachPorts(reach))).rejects.toBeInstanceOf(
      NessaCredentialUnavailableError,
    )
    await assignCredential()
    await expect(open(node.guestReachPorts(reach))).rejects.toThrow("opened")
  })
})
