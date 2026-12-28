import { mkdtempSync, rmSync } from "node:fs"
import {
  createServer as createHttp,
  request as httpRequest,
  type IncomingHttpHeaders,
  type IncomingMessage,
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
  readonly plain: string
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

const openFronts = new Map<string, number>()

export async function startPublicOriginFront(
  hostname = PUBLIC_HOST,
): Promise<PublicOriginFront> {
  const directory = mkdtempSync(join(tmpdir(), "nessa-eval-public-origin-"))
  let authority: ReturnType<typeof createTlsAuthority>
  try {
    authority = createTlsAuthority(directory, {
      name: hostname,
      alt: `DNS:${hostname}`,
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
  let port = 0
  let proxyPort: number
  let plainPort: number

  const ahead = (asked: IncomingMessage) => ({
    host: "127.0.0.1",
    port: targetPort,
    path: asked.url,
    method: asked.method,
    headers: { ...asked.headers, host: `${hostname}:${port}` },
  })
  const plain = createHttp((asked, answer) => {
    const upstream = httpRequest(ahead(asked), (got) => {
      answer.writeHead(got.statusCode ?? 502, got.headers)
      got.pipe(answer)
    })
    upstream.on("error", () => answer.destroy())
    asked.pipe(upstream)
  })
  plain.on("upgrade", (asked, client, head) => {
    const socket = client as Socket
    tunnels.add(socket)
    socket.on("close", () => tunnels.delete(socket))
    const upstream = httpRequest(ahead(asked))
    upstream.on("error", () => socket.destroy())
    upstream.on("response", () => socket.destroy())
    upstream.on("upgrade", (got, gateway) => {
      const lines = got.rawHeaders.flatMap((name, at) =>
        at % 2 === 0 ? [`${name}: ${got.rawHeaders[at + 1]}`] : [],
      )
      socket.write(`HTTP/1.1 101 Switching Protocols\r\n${lines.join("\r\n")}\r\n\r\n`)
      if (head.length > 0) gateway.write(head)
      tunnels.add(gateway)
      gateway.on("close", () => tunnels.delete(gateway))
      pipeSockets(socket, gateway)
    })
    upstream.end()
  })

  try {
    port = await listenOnLoopback(front)
    proxy.on("connect", (asked, client, head) => {
      const socket = client as Socket
      tunnels.add(socket)
      socket.on("close", () => tunnels.delete(socket))
      const front = openFronts.get(asked.url ?? "")
      if (front === undefined) {
        socket.end("HTTP/1.1 403 Forbidden\r\n\r\n")
        return
      }
      const upstream = connectTcp(front, "127.0.0.1", () => {
        socket.write("HTTP/1.1 200 Connection Established\r\n\r\n")
        if (head.length > 0) upstream.write(head)
        pipeSockets(socket, upstream)
      })
      tunnels.add(upstream)
      upstream.on("close", () => tunnels.delete(upstream))
      upstream.on("error", () => socket.destroy())
    })
    proxyPort = await listenOnLoopback(proxy)
    plainPort = await listenOnLoopback(plain)
  } catch (error) {
    for (const socket of [...tunnels, ...sockets]) socket.destroy()
    proxy.closeAllConnections()
    proxy.close()
    plain.close()
    front.close()
    rmSync(directory, { recursive: true, force: true })
    throw error
  }

  const site = `${hostname}:${port}`
  const origin = `https://${site}`
  openFronts.set(site, port)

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
          host: options.host ?? site,
          ...options.headers,
        },
        agent: false as const,
      }
      const asked = useTls
        ? httpsRequest({
            ...requestOptions,
            servername: hostname,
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
    plain: `http://127.0.0.1:${plainPort}`,
    port,
    proxy: `http://127.0.0.1:${proxyPort}`,
    environment: () => ({ NESSA_PUBLIC_ORIGIN: origin, NESSA_HOST: "0.0.0.0" }),
    forward(gatewayUrl) {
      targetPort = Number(new URL(gatewayUrl).port)
    },
    send,
    async close() {
      for (const socket of [...tunnels, ...sockets]) socket.destroy()
      openFronts.delete(site)
      proxy.closeAllConnections()
      plain.closeAllConnections()
      await new Promise<void>((resolve) => plain.close(() => resolve()))
      await new Promise<void>((resolve) => proxy.close(() => resolve()))
      await new Promise<void>((resolve) => front.close(() => resolve()))
      rmSync(directory, { recursive: true, force: true })
    },
  }
}
