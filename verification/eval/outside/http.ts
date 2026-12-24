import {
  createServer,
  type IncomingMessage,
  type Server,
  type ServerResponse,
} from "node:http"

export type Asked = {
  readonly method: string
  readonly url: URL
  readonly headers: IncomingMessage["headers"]
  readonly body: string
}

export type Answer = {
  readonly status: number
  readonly body?: unknown
  readonly html?: string
  readonly headers?: Readonly<Record<string, string>>
}

export type Answers = (asked: Asked) => Answer | Promise<Answer>

const MOST_BYTES = 32 * 1024 * 1024

export const json = (status: number, body: unknown): Answer => ({ status, body })

export function objectOf(body: string): Record<string, unknown> {
  const read: unknown = body === "" ? {} : JSON.parse(body)
  if (typeof read !== "object" || read === null || Array.isArray(read))
    throw new Error("the body must be an object")
  return read as Record<string, unknown>
}

export function send(response: ServerResponse, answer: Answer): void {
  const { status, body, html, headers = {} } = answer
  const type = html === undefined ? "application/json" : "text/html; charset=utf-8"
  response.writeHead(status, { "content-type": type, ...headers })
  response.end(html ?? (body === undefined ? undefined : JSON.stringify(body)))
}

const HERE = /^(127[.]0[.]0[.]1|localhost|\[::1\])(:\d+)?$/

export function askedFromHere({
  host = "",
  origin,
}: IncomingMessage["headers"]): boolean {
  return HERE.test(host) && (origin === undefined || origin === `http://${host}`)
}

export async function bodyOf(request: IncomingMessage): Promise<string> {
  const chunks: Buffer[] = []
  let size = 0
  for await (const chunk of request as AsyncIterable<Buffer>) {
    size += chunk.length
    if (size > MOST_BYTES) throw new Error("the body is too long")
    chunks.push(chunk)
  }
  return Buffer.concat(chunks).toString("utf8")
}

export async function listens(
  port: number,
  answers: Answers,
  prepare: (server: Server) => void = () => {},
): Promise<Server> {
  const respond = async (request: IncomingMessage, response: ServerResponse) => {
    const asked = {
      method: request.method ?? "GET",
      url: new URL(request.url ?? "/", "http://outside"),
      headers: request.headers,
      body: await bodyOf(request),
    }
    send(response, await answers(asked))
  }
  const server = createServer((request, response) => {
    if (!askedFromHere(request.headers)) return void response.writeHead(403).end()
    respond(request, response).catch((error: unknown) => {
      if (response.headersSent) return void response.destroy()
      send(response, json(400, { error: String(error) }))
    })
  })
  prepare(server)
  await new Promise<void>((done, fail) => {
    server.once("error", fail)
    server.listen(port, "127.0.0.1", () => done())
  })
  return server
}
