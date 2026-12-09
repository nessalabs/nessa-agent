import { mkdtempSync, rmSync } from "node:fs"
import {
  createServer as createHttp,
  request as httpRequest,
  type IncomingHttpHeaders,
} from "node:http"
import { request as httpsRequest } from "node:https"
import { connect as connectTcp, type AddressInfo, type Socket } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { createServer as createTls } from "node:tls"
import { createTlsAuthority } from "./tls-ca.ts"

export const PUBLIC_HOST = "team.test"

export type PublicOriginAnswer = {
  readonly status: number
  readonly headers: IncomingHttpHeaders
  readonly body: string
}

export type PublicOriginFront = {
  readonly origin: string
  readonly port: number
  readonly proxy: string
  environment(): Readonly<Record<string, string>>
  forward(gatewayUrl: string): void
  send(
    path: string,
    options?: {
      readonly method?: string
      readonly headers?: Readonly<Record<string, string>>
      readonly body?: string
      readonly host?: string
      readonly tls?: boolean
      readonly port?: number
    },
  ): Promise<PublicOriginAnswer>
  close(): Promise<void>
}

function listenOnLoopback(server: {
  once(event: "error", listener: (error: Error) => void): unknown
  off(event: "error", listener: (error: Error) => void): unknown
  listen(port: number, host: string, cb: () => void): unknown
  address(): string | AddressInfo | null
}): Promise<number> {
  return new Promise<number>((resolve, reject) => {
    const onError = (error: Error) => reject(error)
    server.once("error", onError)
    server.listen(0, "127.0.0.1", () => {
      server.off("error", onError)
      resolve((server.address() as AddressInfo).port)
    })
  })
}

function pipeSockets(client: Socket, upstream: Socket): void {
  client.on("error", () => upstream.destroy())
  upstream.on("error", () => client.destroy())
  client.pipe(upstream)
  upstream.pipe(client)
}

export async function startPublicOriginFront(): Promise<PublicOriginFront> {
  const directory = mkdtempSync(join(tmpdir(), "nessa-eval-public-origin-"))
  let authority: ReturnType<typeof createTlsAuthority>
  try {
    authority = createTlsAuthority(directory, {
      name: PUBLIC_HOST,
      alt: `DNS:${PUBLIC_HOST}`,
    })
  } catch (error) {
    rmSync(directory, { recursive: true, force: true })
    throw error
  }
  let targetPort: number | undefined
  const sockets = new Set<Socket>()
  const front = createTls({ key: authority.key, cert: authority.cert }, (client) => {
    sockets.add(client)
    client.on("close", () => sockets.delete(client))
    if (targetPort === undefined) {
      client.destroy()
      return
    }
    const upstream = connectTcp(targetPort, "127.0.0.1")
    sockets.add(upstream)
    upstream.on("close", () => sockets.delete(upstream))
    pipeSockets(client, upstream)
  })

  const tunnels = new Set<Socket>()
  const proxy = createHttp((_req, answer) => answer.writeHead(405).end())
  let port: number
  let proxyPort: number

  try {
    port = await listenOnLoopback(front)
    proxy.on("connect", (asked, client, head) => {
      const socket = client as Socket
      tunnels.add(socket)
      socket.on("close", () => tunnels.delete(socket))
      if (asked.url !== `${PUBLIC_HOST}:${port}`) {
        socket.end("HTTP/1.1 403 Forbidden\r\n\r\n")
        return
      }
      const upstream = connectTcp(port, "127.0.0.1", () => {
        socket.write("HTTP/1.1 200 Connection Established\r\n\r\n")
        if (head.length > 0) upstream.write(head)
        pipeSockets(socket, upstream)
      })
      tunnels.add(upstream)
      upstream.on("close", () => tunnels.delete(upstream))
      upstream.on("error", () => socket.destroy())
    })
    proxyPort = await listenOnLoopback(proxy)
  } catch (error) {
    for (const socket of [...tunnels, ...sockets]) socket.destroy()
    proxy.closeAllConnections()
    proxy.close()
    front.close()
    rmSync(directory, { recursive: true, force: true })
    throw error
  }

  const origin = `https://${PUBLIC_HOST}:${port}`

  const send: PublicOriginFront["send"] = (path, options = {}) =>
    new Promise<PublicOriginAnswer>((resolve, reject) => {
      const method = options.method ?? "GET"
      const useTls = options.tls ?? true
      const target = options.port ?? port
      const requestOptions = {
        host: "127.0.0.1",
        port: target,
        path,
        method,
        headers: {
          host: options.host ?? `${PUBLIC_HOST}:${port}`,
          ...options.headers,
        },
        agent: false as const,
      }
      const asked = useTls
        ? httpsRequest({
            ...requestOptions,
            servername: PUBLIC_HOST,
            ca: authority.ca,
          })
        : httpRequest(requestOptions)
      asked.on("upgrade", (answer, socket) => {
        socket.destroy()
        resolve({
          status: answer.statusCode ?? 0,
          headers: answer.headers,
          body: "",
        })
      })
      asked.on("response", (answer) => {
        const chunks: Buffer[] = []
        answer.on("data", (chunk: Buffer) => chunks.push(chunk))
        answer.on("end", () =>
          resolve({
            status: answer.statusCode ?? 0,
            headers: answer.headers,
            body: Buffer.concat(chunks).toString("utf8"),
          }),
        )
      })
      asked.setTimeout(15_000, () =>
        asked.destroy(new Error(`no answer to ${path} in 15 s`)),
      )
      asked.on("error", reject)
      asked.end(options.body)
    })

  return {
    origin,
    port,
    proxy: `http://127.0.0.1:${proxyPort}`,
    environment: () => ({ NESSA_PUBLIC_ORIGIN: origin, NESSA_HOST: "0.0.0.0" }),
    forward(gatewayUrl) {
      targetPort = Number(new URL(gatewayUrl).port)
    },
    send,
    async close() {
      for (const socket of [...tunnels, ...sockets]) socket.destroy()
      proxy.closeAllConnections()
      await new Promise<void>((resolve) => proxy.close(() => resolve()))
      await new Promise<void>((resolve) => front.close(() => resolve()))
      rmSync(directory, { recursive: true, force: true })
    },
  }
}
