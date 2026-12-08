import assert from "node:assert/strict"
import { readdirSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { request } from "node:http"
import { createServer } from "node:net"
import { join } from "node:path"

export type Listen = {
  readonly pid: number
  readonly tcp: string
  readonly socket: string
}

export function namespaceOf(directory: string): string {
  const instances = join(directory, "ci", "instances")
  const found = readdirSync(instances)
  if (found.length !== 1)
    throw new Error(
      `expected one gateway instance under ${instances}, found ${found.length}`,
    )
  return join(instances, found[0])
}

export function listenRecord(directory: string): Listen {
  return JSON.parse(
    readFileSync(join(namespaceOf(directory), "run", "listen.json"), "utf8"),
  ) as Listen
}

export function metadataFile(directory: string): string {
  return join(namespaceOf(directory), "conversations", "metadata.sqlite3")
}

export type SocketHealth =
  | { readonly status: number | undefined; readonly pid: number }
  | { readonly error: string }

export function healthOverSocket(socketPath: string): Promise<SocketHealth> {
  return new Promise((resolve) => {
    const asked = request(
      { socketPath, path: "/health", headers: { host: "127.0.0.1" }, timeout: 5_000 },
      (response) => {
        response.resume()
        resolve({
          status: response.statusCode,
          pid: Number(response.headers["x-nessa-endpoint-process-id"]),
        })
      },
    )
    asked.on("error", (error) => resolve({ error: error.message }))
    asked.on("timeout", () => asked.destroy(new Error("timed out")))
    asked.end()
  })
}

export async function healthOverTcp(url: string): Promise<SocketHealth> {
  try {
    const response = await fetch(`${url}/health`)
    await response.body?.cancel()
    return {
      status: response.status,
      pid: Number(response.headers.get("x-nessa-endpoint-process-id")),
    }
  } catch (error) {
    return { error: error instanceof Error ? error.message : String(error) }
  }
}

export async function assertNamesGateway(
  record: Listen,
  url: string | undefined,
  sockets: string,
): Promise<void> {
  assert.ok(url, "the world runs a gateway")
  assert.equal(
    record.tcp,
    `127.0.0.1:${portOf(url)}`,
    "listen.json names the port the gateway serves",
  )
  assert.ok(
    record.socket.startsWith(`${sockets}/`),
    `listen.json's socket ${record.socket} is under ${sockets}`,
  )
  assert.deepEqual(
    await healthOverTcp(url),
    { status: 200, pid: record.pid },
    "listen.json names the process that serves the port",
  )
  assert.deepEqual(
    await healthOverSocket(record.socket),
    { status: 200, pid: record.pid },
    "the socket answers as listen.json says",
  )
}

export function freePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const server = createServer()
    server.once("error", reject)
    server.listen(0, "127.0.0.1", () => {
      const address = server.address()
      server.close(() =>
        typeof address === "object" && address
          ? resolve(address.port)
          : reject(new Error("no port")),
      )
    })
  })
}

export function socketDirectory(name: string): string {
  return join(tmpdir(), `nessa-eval-${name}-${process.pid}`)
}

export function removeSocketDirectory(path: string): void {
  rmSync(path, { recursive: true, force: true })
}

export function portOf(url: string): number {
  return Number(new URL(url).port)
}
