import { mkdtempSync, rmSync } from "node:fs"
import { createServer as createHttp, request as httpRequest } from "node:http"
import { request as httpsRequest } from "node:https"
import { connect as connectTcp } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { createServer as createTls } from "node:tls"
import { runAuthority } from "../lib/run-authority.mjs"

export const PUBLIC_HOST = "team.test"

function listen(server) {
  return new Promise((resolve, reject) => {
    server.once("error", reject)
    server.listen(0, "127.0.0.1", () => resolve(server.address().port))
  })
}

function closing(server, sockets) {
  return () =>
    new Promise((resolve) => {
      for (const socket of sockets) socket.destroy()
      server.close(() => resolve())
    })
}

function pipe(client, upstream) {
  client.on("error", () => upstream.destroy())
  upstream.on("error", () => client.destroy())
  client.pipe(upstream)
  upstream.pipe(client)
}

export async function startPublicOrigin() {
  const directory = mkdtempSync(join(tmpdir(), "nessa-public-origin-"))
  const authority = runAuthority(directory, {
    name: PUBLIC_HOST,
    alt: `DNS:${PUBLIC_HOST}`,
  })
  let target
  const sockets = new Set()
  const front = createTls({ key: authority.key, cert: authority.cert }, (client) => {
    sockets.add(client)
    client.on("close", () => sockets.delete(client))
    if (!target) return client.destroy()
    const upstream = connectTcp(target, "127.0.0.1")
    sockets.add(upstream)
    upstream.on("close", () => sockets.delete(upstream))
    pipe(client, upstream)
  })
  const port = await listen(front)
  const origin = `https://${PUBLIC_HOST}:${port}`
  const tunnels = new Set()
  const proxy = createHttp((_, answer) => answer.writeHead(405).end())
  proxy.on("connect", (asked, client, head) => {
    tunnels.add(client)
    client.on("close", () => tunnels.delete(client))
    if (asked.url !== `${PUBLIC_HOST}:${port}`) {
      client.end("HTTP/1.1 403 Forbidden\r\n\r\n")
      return
    }
    const upstream = connectTcp(port, "127.0.0.1", () => {
      client.write("HTTP/1.1 200 Connection Established\r\n\r\n")
      if (head.length) upstream.write(head)
      pipe(client, upstream)
    })
    tunnels.add(upstream)
    upstream.on("close", () => tunnels.delete(upstream))
    upstream.on("error", () => client.destroy())
  })
  const proxyPort = await listen(proxy)
  const closeFront = closing(front, sockets)
  const closeProxy = closing(proxy, tunnels)

  const send = (
    path,
    { method = "GET", headers = {}, body, host, tls = true, port: to } = {},
  ) =>
    new Promise((resolve, reject) => {
      const options = {
        host: "127.0.0.1",
        port: to ?? port,
        path,
        method,
        headers: { host: host ?? `${PUBLIC_HOST}:${port}`, ...headers },
      }
      const asked = tls
        ? httpsRequest({
            ...options,
            servername: PUBLIC_HOST,
            ca: authority.ca,
            agent: false,
          })
        : httpRequest({ ...options, agent: false })
      asked.on("upgrade", (answer, socket) => {
        socket.destroy()
        resolve({ status: answer.statusCode, headers: answer.headers, body: "" })
      })
      asked.on("response", (answer) => {
        const chunks = []
        answer.on("data", (chunk) => chunks.push(chunk))
        answer.on("end", () =>
          resolve({
            status: answer.statusCode,
            headers: answer.headers,
            body: Buffer.concat(chunks).toString("utf8"),
          }),
        )
      })
      asked.setTimeout(15_000, () =>
        asked.destroy(new Error(`no answer to ${path} in 15 s`)),
      )
      asked.on("error", reject)
      asked.end(body)
    })

  return {
    origin,
    port,
    proxy: `http://127.0.0.1:${proxyPort}`,
    environment: () => ({ NESSA_PUBLIC_ORIGIN: origin, NESSA_HOST: "0.0.0.0" }),
    forward(gatewayUrl) {
      target = Number(new URL(gatewayUrl).port)
    },
    send,
    async close() {
      await closeProxy()
      await closeFront()
      rmSync(directory, { recursive: true, force: true })
    },
  }
}

export default {
  name: "publicOrigin",
  needs: [],
  async start(context) {
    const front = await startPublicOrigin()
    context.defer(() => front.close())
    return { front }
  },
}
