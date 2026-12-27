import { createServer } from "node:http"
import { createHash, randomUUID } from "node:crypto"
import { connect } from "@nessa/client"

const env = process.env

let nessa
let unavailable = "Signing in to Nessa…"
async function signIn() {
  for (;;) {
    try {
      nessa = await connect({
        stage: env.NESSA_STAGE,
        role: "surface",
        surface: { kind: "desktop", instance: env.NESSA_APP_ID },
        client: { id: env.NESSA_APP_ID, version: "1.0.0", platform: "node" },
        auth: { credential: env.NESSA_APP_CREDENTIAL },
      })
      return
    } catch (error) {
      unavailable = `Can't reach Nessa: ${error.message}`
      await new Promise((resolve) => setTimeout(resolve, 5_000))
    }
  }
}
void signIn()

const routes = {
  "GET /chats": async () => {
    const { items } = await nessa.sessions.list({})
    return items.map((row) => ({ id: row.sessionId, title: row.title }))
  },
  "POST /chats": async ({ text }) => {
    if (typeof text !== "string" || !text.trim()) throw new Error("say something")
    const id = randomUUID()
    await nessa.sessions.create({ sessionId: id })
    await nessa.sessions.send({
      sessionId: id,
      turnId: randomUUID(),
      text,
      attachments: [],
      files: [],
    })
    return { id }
  },
}

const MAX_BODY = 64 * 1024

async function body(request) {
  const chunks = []
  let size = 0
  for await (const chunk of request) {
    size += chunk.length
    if (size > MAX_BODY) throw new Error("too large")
    chunks.push(chunk)
  }
  const text = Buffer.concat(chunks).toString("utf8")
  return text ? JSON.parse(text) : {}
}

const ready = createHash("sha256").update(env.NESSA_APP_TOKEN).digest("hex")

createServer(async (request, response) => {
  if (request.method === "GET" && request.url === "/.nessa-ready")
    return response.writeHead(200, { "content-type": "text/plain" }).end(ready)
  response.setHeader("access-control-allow-origin", "*")
  response.setHeader("access-control-allow-headers", "content-type, x-nessa-app-token")
  if (request.method === "OPTIONS") return response.writeHead(204).end()
  if (request.headers["x-nessa-app-token"] !== env.NESSA_APP_TOKEN)
    return response.writeHead(401).end()
  const route = routes[`${request.method} ${new URL(request.url, "http://app").pathname}`]
  if (!route) return response.writeHead(404).end()
  if (!nessa)
    return response
      .writeHead(503, { "content-type": "application/json" })
      .end(JSON.stringify({ error: unavailable }))
  try {
    const answer = await route(await body(request))
    response
      .writeHead(200, { "content-type": "application/json" })
      .end(JSON.stringify(answer))
  } catch (error) {
    response
      .writeHead(400, { "content-type": "application/json" })
      .end(JSON.stringify({ error: error.code ?? error.message }))
  }
}).listen(Number(env.NESSA_APP_PORT), env.NESSA_APP_HOST)
