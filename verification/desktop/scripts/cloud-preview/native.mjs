// Exercise the production registry, conversation routing, sidebar tab and native forward.
// The test peer is a real Linux gateway. Boat carries only the gateway connection.
import assert from "node:assert/strict"
import { spawn, execFileSync } from "node:child_process"
import { randomUUID } from "node:crypto"
import { readFileSync, mkdtempSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { createConnection, createServer } from "node:net"
import { once } from "node:events"
import { setTimeout as delay } from "node:timers/promises"
import { createServer as createViteServer } from "vite"
import { NessaClient } from "@nessa/client"

const transportOnly = process.argv.includes("--transport-only")
const url = process.env.NESSA_PREVIEW_GATEWAY
const credential = readFileSync(process.env.NESSA_PREVIEW_TOKEN_FILE, "utf8").trim()
const conversationId = randomUUID()
const client = await NessaClient.connect({
  url,
  auth: { credential },
  role: "surface",
  surface: { kind: "desktop", instance: conversationId },
  client: { id: "boat-preview-check", platform: "node", version: "1" },
})
const collision = createServer((socket) => socket.destroy())
const secret = randomUUID()
const scratch = mkdtempSync(join(tmpdir(), "nessa-cloud-preview-"))
const inspector = join(scratch, "inspect")
let app
let vite
let stage = "starting"
let created = false
let rejectDriver
const driver = new Promise((_, reject) => {
  rejectDriver = reject
})
driver.catch(() => {})
const seen = (name) => fetch(name).then((r) => r.json())
async function wait(check, label, attempts = 420) {
  for (let i = 0; i < attempts; i++) {
    const value = await check()
    if (value) return value
    await delay(150)
  }
  throw Error("Timed out waiting for " + label + " (" + stage + ")")
}
try {
  if (process.env.NESSA_CLOUD_PREVIEW_SCREENSHOT)
    execFileSync("swiftc", [
      "verification/desktop/scripts/browser-window.swift",
      "-o",
      inspector,
    ])
  await client.conversation.create({
    conversationId,
    requestId: randomUUID(),
    agent: "claude",
  })
  created = true
  const turn = "measure-stream-" + randomUUID()
  await client.conversation.submit(
    client.conversation.prepare(
      conversationId,
      "Check the preview\nfixtureCorrelation:" + turn,
      [],
      [],
      { requestId: randomUUID(), executionId: turn },
    ),
  )
  collision.listen(38163, "127.0.0.1")
  await once(collision, "listening")
  // Let startup finish before mounting the real window.
  await wait(
    async () => client.previews.open(conversationId, 38163).catch(() => false),
    "conversation web server",
  )
  await client.previews.open(conversationId, 38164)
  // The gateway listens outside this proven live ACP group.
  await assert.rejects(
    client.previews.open(conversationId, 38162),
    (error) => error?.code === "preview_service_unavailable",
  )
  if (transportOnly) {
    const portFile = join(scratch, "port")
    app = spawn(
      "cargo",
      [
        "test",
        "--quiet",
        "--locked",
        "-p",
        "nessa-app",
        "--bin",
        "nessa-app",
        "--no-default-features",
        "boat_transport_listener",
        "--",
        "--ignored",
      ],
      {
        env: {
          ...process.env,
          NESSA_PREVIEW_TRANSPORT_GRANT: await client.previews.open(
            conversationId,
            38163,
          ),
          NESSA_PREVIEW_PORT_FILE: portFile,
        },
        stdio: "inherit",
      },
    )
    const port = await wait(() => {
      try {
        return Number(readFileSync(portFile, "utf8"))
      } catch {
        return 0
      }
    }, "native listener")
    stage = "http://127.0.0.1:" + port + "/report?q=1#chart"
  } else {
    vite = await createViteServer({
      define: { "import.meta.env.VITE_NESSA_SAMPLE_WORKSPACE": JSON.stringify("1") },
      server: { host: "127.0.0.1", port: 1420, strictPort: true },
      plugins: [
        {
          name: "boat-verification-composition",
          enforce: "pre",
          transform(source, id) {
            if (!id.endsWith("/src/desktop/main.tsx")) return
            // Supply an ephemeral local connection and metadata store. The mounted remote
            // gateway still takes the same add(), session selection and browser path as Settings.
            return (
              source.replace(
                "  gateway,\n  stage: environment.stage,",
                `
          gateway: async () => (await import("@nessa/client")).NessaClient.connect(await (await fetch("/${secret}/connection")).json()),
          gatewayStore: {read:()=>[],write:()=>{}},
          stage: environment.stage,`,
              ) +
              `
          import {runCloudCheck} from "/verification/desktop/scripts/cloud-preview/drive-tab.mjs"
          runCloudCheck({base:"/${secret}",conversationId:"${conversationId}",dependencies,store,loadWorkspace,openSession}).catch(e=>fetch("/${secret}/error",{method:"POST",body:String(e)}))
        `
            )
          },
          configureServer(server) {
            server.middlewares.use(async (req, res, next) => {
              if (!req.url?.startsWith("/" + secret + "/")) return next()
              if (
                req.headers.host !== "localhost:1420" &&
                req.headers.host !== "127.0.0.1:1420"
              )
                return res.writeHead(403).end()
              res.setHeader("Cache-Control", "no-store")
              if (req.url.endsWith("/connection"))
                return res.end(
                  JSON.stringify({
                    url,
                    role: "surface",
                    surface: { kind: "desktop", instance: conversationId },
                    client: { id: "preview-check", version: "1", platform: "browser" },
                    auth: { credential },
                  }),
                )
              let data = ""
              for await (const chunk of req) data += chunk
              if (req.url.endsWith("/shared") || req.url.endsWith("/released")) {
                const target = new URL(data)
                if (target.hostname !== "127.0.0.1" || target.protocol !== "http:")
                  return res.writeHead(400).end()
                try {
                  if (req.url.endsWith("/shared")) assert.ok((await fetch(target)).ok)
                  else
                    await wait(
                      async () => {
                        try {
                          await fetch(target)
                          return false
                        } catch {
                          return true
                        }
                      },
                      "closed tab's listener",
                      30,
                    )
                  return res.end()
                } catch (error) {
                  rejectDriver(error)
                  return res.writeHead(500).end()
                }
              }
              if (req.url.endsWith("/step")) console.log(data)
              if (req.url.endsWith("/error")) rejectDriver(Error(data))
              else if (req.url.endsWith("/forward")) {
                const shot = process.env.NESSA_CLOUD_PREVIEW_SCREENSHOT
                if (shot) {
                  try {
                    const id = execFileSync(inspector, ["window", String(app.pid)], {
                      encoding: "utf8",
                    }).trim()
                    await wait(
                      async () => {
                        execFileSync("screencapture", ["-ox", "-l", id, shot])
                        try {
                          execFileSync(inspector, ["paint", shot])
                          return true
                        } catch {
                          return false
                        }
                      },
                      "visible Boat page",
                      12,
                    )
                  } catch (error) {
                    rejectDriver(error)
                    return res.writeHead(500).end("Cloud preview was not painted")
                  }
                }
                stage = data
              }
              res.end()
            })
          },
        },
      ],
    })
    await vite.listen()
    app = spawn("target/debug/nessa-app", [], { stdio: ["ignore", "inherit", "inherit"] })
    app.once("exit", (code, signal) =>
      rejectDriver(Error("Desktop closed " + (signal ?? code))),
    )
  }
  const forwarded = await Promise.race([
    wait(() => stage.startsWith("http:") && stage, "forwarded address"),
    driver,
  ])
  const address = new URL(forwarded)
  assert.equal(address.hostname, "127.0.0.1")
  assert.notEqual(address.port, "38163")
  assert.equal(address.pathname + address.search + address.hash, "/report?q=1#chart")
  // Two harmless pipelined requests exercise framing: the listener serves exactly
  // one exchange per connection, without forwarding trailing requests as body bytes.
  const pipeline = createConnection(Number(address.port), address.hostname)
  await once(pipeline, "connect")
  pipeline.write(
    ("GET /reports HTTP/1.1\r\nHost: " + address.host + "\r\n\r\n").repeat(2),
  )
  let replies = ""
  for await (const chunk of pipeline) replies += chunk.toString()
  assert.equal((replies.match(/HTTP\/1\.1 200/g) || []).length, 1)
  const agents = new Set()
  let marker
  if (transportOnly) {
    const page = await (await fetch(forwarded)).text()
    marker = page.match(/<p>([a-f0-9-]+)<\/p>/)?.[1]
    assert.ok(marker)
  } else {
    const reports = await wait(async () => {
      const visits = await seen(address.origin + "/reports")
      return (
        new Set(visits.filter((v) => v.url === forwarded).map((v) => v.agent)).size ===
          2 && visits
      )
    }, "two independent browsers")
    for (const report of reports) agents.add(report.agent)
    assert.equal(agents.size, 2)
    assert.ok(
      reports.every(
        (v) => v.bridge === "undefined" && v.standalone && v.marker === reports[0].marker,
      ),
    )
    marker = reports[0].marker
  }
  const response = await fetch(address.origin + "/events", {
    signal: AbortSignal.timeout(4000),
  })
  const reader = response.body.getReader()
  assert.match(new TextDecoder().decode((await reader.read()).value), new RegExp(marker))
  const ws = new WebSocket("ws://" + address.host + "/socket")
  const message = await Promise.race([
    delay(5000).then(() => {
      throw Error("WebSocket handshake timed out")
    }),
    new Promise((resolve, reject) => {
      ws.onmessage = (e) => resolve(e.data)
      ws.onerror = reject
    }),
  ])
  assert.equal(message, marker)
  const socketClosed = once(ws, "close")
  const streamClosed = reader.read().then(
    (r) => r.done,
    () => true,
  )
  await client.conversation.delete(conversationId)
  created = false
  await wait(async () => {
    try {
      await fetch(address.origin, { signal: AbortSignal.timeout(800) })
      return false
    } catch {
      return true
    }
  }, "lease cleanup")
  await Promise.race([
    Promise.all([socketClosed, streamClosed.then((done) => assert.ok(done))]),
    delay(5000).then(() => {
      throw Error("Open streams survived lease close")
    }),
  ])
  console.log(
    JSON.stringify({
      forwarded,
      browsers: [...agents],
      sse: true,
      webSocket: true,
      leaseClosed: true,
    }),
  )
} finally {
  if (app && app.exitCode === null) {
    app.kill()
    await once(app, "exit").catch(() => {})
  }
  await vite?.close()
  collision.close()
  if (created) await client.conversation.delete(conversationId).catch(() => {})
  rmSync(scratch, { recursive: true, force: true })
  await client.close()
}
