import {
  createServer as createHttpServer,
  type IncomingMessage,
  type ServerResponse,
} from "node:http"
import { createServer as createHttpsServer, type ServerOptions } from "node:https"
import type { AddressInfo } from "node:net"
import type { Plugin } from "vite"
import { sandboxMetaName } from "../adapters/dom/sandbox-origin"

const proxyPath = "/proxy.html"
const host = "127.0.0.1"

export function sandboxResponse(
  method: string | undefined,
  url: string | undefined,
  proxy: Buffer,
): { status: number; headers: Record<string, string>; body: Buffer | string } {
  const path = (url ?? "").split("?", 1)[0]
  if (method !== "GET" || path !== proxyPath)
    return { status: 404, headers: { "Content-Type": "text/plain" }, body: "Not found" }
  return {
    status: 200,
    headers: {
      "Content-Type": "text/html; charset=utf-8",
      "Cache-Control": "no-store",
      "X-Content-Type-Options": "nosniff",
    },
    body: proxy,
  }
}

function listen(
  proxy: Buffer,
  https: ServerOptions | undefined,
): Promise<{ url: string; close(): void }> {
  const answer = (request: IncomingMessage, response: ServerResponse) => {
    const { status, headers, body } = sandboxResponse(request.method, request.url, proxy)
    response.writeHead(status, headers).end(body)
  }
  const server = https ? createHttpsServer(https, answer) : createHttpServer(answer)
  return new Promise((resolve, reject) => {
    server.once("error", reject)
    server.listen(0, host, () => {
      const { port } = server.address() as AddressInfo
      resolve({
        url: `${https ? "https" : "http"}://${host}:${port}${proxyPath}`,
        close: () => server.close(),
      })
    })
  })
}

export function withMeta(html: string, url: string): string {
  const meta = `<meta name="${sandboxMetaName}" content="${url}">`
  return html.includes("</head>")
    ? html.replace("</head>", `${meta}</head>`)
    : meta + html
}

export function appSandbox(proxy: Buffer): Plugin {
  let url: string | undefined
  return {
    name: "nessa-app-sandbox",
    async configureServer(server) {
      const https = server.config.server.https || undefined
      const listener = await listen(proxy, https)
      url = listener.url
      server.httpServer?.once("close", listener.close)
    },
    transformIndexHtml: {
      order: "post",
      handler: (html) => (url ? withMeta(html, url) : html),
    },
  }
}
