#!/usr/bin/env node
import { createHash, randomUUID } from "node:crypto"
import { DatabaseSync } from "node:sqlite"
import { basename, join, resolve } from "node:path"
import {
  mkdtempSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { cpus, arch, release, tmpdir } from "node:os"
import { execFileSync } from "node:child_process"
import { parseArgs } from "node:util"
import { setTimeout as sleep } from "node:timers/promises"
import {
  startLocalGateway,
  repoRoot,
} from "../../../scripts/mcp-test-server/local-gateway.mjs"
import { TEXT_REPLY_SCENARIO } from "../../../scripts/mcp-test-server/scenarios.mjs"
import { openPage, launch, withCleanup } from "./lib/browser.mjs"
import { gatewayHost } from "./lib/fake-host.mjs"
import {
  panelCredential,
  startGatewayStack,
  connectClient,
  scriptedLaunch,
  waitFor,
} from "./lib/gateway-stack.mjs"
import { startChatRecordRoute } from "./lib/chat-record-route.mjs"
import {
  observeStream,
  scriptedStreams,
  measureReconnect,
  reconnectDeadlineMs,
} from "./lib/chat-delivery-workloads.mjs"
import {
  readCarrierTrace,
  sampleWitness,
  reconnectWitnesses,
  streamWitnesses,
  verifiedCarrier,
} from "./lib/chat-carrier-witness.mjs"
import { openStressConversation } from "./lib/stress-conversation.mjs"
import { freePort } from "./lib/server.mjs"
import { css, composerControls } from "./lib/selectors.mjs"
import { chatLink } from "./lib/chat-link.mjs"
import { armPaint, clockOffset, summarize } from "./lib/chat-paint.mjs"

const { values } = parseArgs({
  options: {
    route: { type: "string", default: "owner" },
    carrier: { type: "string", default: "product" },
    transport: { type: "string", default: "direct" },
    workload: { type: "string", default: "message" },
    samples: { type: "string", default: "1000" },
    sessions: { type: "string", default: "3" },
    output: { type: "string" },
    "binary-revision": { type: "string" },
  },
})
const route = values.route
const { carrier, transport, workload } = values
const live = carrier === "live"
const tracing = {
  RUST_LOG:
    "info,nessa_client_core::retained=debug,nessa_gateway::product::record_read=debug",
}
const samples = Number(values.samples)
const sessions = Number(values.sessions)
if (
  !["owner", "retained"].includes(route) ||
  !["product", "live"].includes(carrier) ||
  !["direct", "relay"].includes(transport) ||
  !["message", "stream", "reconnect"].includes(workload) ||
  (route === "owner" && (live || transport === "relay")) ||
  !Number.isSafeInteger(samples) ||
  !Number.isSafeInteger(sessions) ||
  samples < sessions ||
  sessions < 1 ||
  !values.output
)
  throw new Error(
    "Use --route owner|retained --output PATH [--samples 1000 --sessions 3 --binary-revision SHA]",
  )
const agent = "claude"
const binary = resolve(process.env.MCP_LIVE_NESSA ?? join(repoRoot, "target/debug/nessa"))
const checkpointPath = values.output + "." + process.pid + ".tmp"
const report = {
  route,
  carrier,
  transport,
  workload,
  revision: execFileSync("git", ["rev-parse", "HEAD"], {
    cwd: repoRoot,
    encoding: "utf8",
  }).trim(),
  binaryRevision: values["binary-revision"] ?? null,
  binarySha256: createHash("sha256").update(readFileSync(binary)).digest("hex"),
  hardware: { cpu: cpus()[0]?.model, arch: arch(), osRelease: release() },
  network: {
    rttMs: 100,
    megabits: 10,
    boundary:
      route === "owner"
        ? "viewer socket to origin"
        : transport === "relay"
          ? "follower native connection to opaque relay"
          : "follower native connection to origin",
  },
  plannedSamples: samples,
  plannedSessions: sessions,
  sessions: [],
  complete: false,
}
function save() {
  const attempted = report.sessions
    .flatMap((s) => s.samples)
    .filter((s) => Number.isFinite(s.actionNodeMs))
  report.summary = summarize(attempted, route === "owner" ? 350 : 500)
  report.summary.unobservedLocalEcho = attempted.filter(
    (s) => s.localEchoMs == null,
  ).length
  report.summary.unobservedOriginCommit = attempted.filter(
    (s) => s.originObservedMs == null,
  ).length
  if (route === "retained")
    report.summary.unobservedDurableApply = attempted.filter((s) => !s.applied).length
  if (route === "retained") {
    report.summary.unverifiedCarrier = attempted.filter(
      (s) => !verifiedCarrier(s.witness, carrier),
    ).length
    if (workload === "stream")
      report.summary.unverifiedStreamCarrier = attempted.filter(
        (s) =>
          !s.stream?.witnesses ||
          s.stream.witnesses.length !== s.stream.chunks.length ||
          !s.stream.witnesses.every(({ witness }) => verifiedCarrier(witness, carrier)),
      ).length
    if (workload === "reconnect")
      report.summary.unverifiedReconnectCarrier = attempted.filter(
        (s) =>
          !s.reconnect ||
          s.reconnect.witnesses?.length !== s.reconnect.originCommitted ||
          !s.reconnect.witnesses.every((w) => verifiedCarrier(w, carrier)),
      ).length
  }
  if (workload === "stream")
    report.summary.incompleteStreams = attempted.filter(
      (s) =>
        !s.stream ||
        s.stream.chunks.some((c) => !c.withinDeadline || c.emitLatestMs === null),
    ).length
  if (workload === "reconnect")
    report.summary.incompleteReconnects = attempted.filter(
      (s) =>
        !s.reconnect?.allPresentOnce ||
        s.reconnect.lastPaintAfterReconnectMs === null ||
        s.reconnect.lastPaintAfterReconnectMs > reconnectDeadlineMs ||
        (route === "retained" &&
          s.reconnect.applied.length !== s.reconnect.originCommitted),
    ).length
  writeFileSync(checkpointPath, JSON.stringify(report, null, 2) + "\n")
  renameSync(checkpointPath, values.output)
}

async function openWindow(browser, origin, gw, endpoint, id, title, track) {
  const opened = await openPage(browser, {
    url: new URL("/desktop.html", origin).href,
    layout: "columns",
    initScripts: [[gatewayHost, { endpoint, credential: panelCredential(gw) }]],
    beforeLoad: track
      ? (context) =>
          context.on("page", (page) =>
            page.on("websocket", (socket) =>
              socket.on("framesent", ({ payload }) => {
                const frame = JSON.parse(String(payload))
                if (
                  frame.method === "conversation.send" &&
                  frame.params?.conversationId === id
                )
                  track.set(frame.params.text, frame.params.executionId)
              }),
            ),
          )
      : undefined,
  })
  try {
    await openStressConversation(opened.page, id, title)
    await opened.page
      .locator(css.message)
      .filter({ hasText: "hello from the grantor" })
      .first()
      .waitFor()
    return opened
  } catch (error) {
    await opened.close()
    throw error
  }
}

function applyProbe(directory, peerKey) {
  const name = Buffer.from(peerKey).toString("hex") + ".sqlite3"
  const path = readdirSync(directory, { recursive: true }).find(
    (path) => basename(path) === name,
  )
  if (!path) throw new Error("The enrolled peer has no retained database")
  const db = new DatabaseSync(join(directory, path), { readOnly: true })
  db.exec("PRAGMA busy_timeout = 50")
  const stmt = db.prepare(`SELECT hex(r.position) AS position, hex(p.applied) AS applied
    FROM transcript_records r JOIN transcript_progress p USING(receiver, origin, stream)
    WHERE r.position > ? AND r.position <= p.applied AND instr(r.payload, ?) > 0
    ORDER BY r.position LIMIT 1`)
  let previous = Buffer.alloc(8)
  return {
    read(marker, lowerBound) {
      let hit
      try {
        hit = stmt.get(
          lowerBound ? Buffer.from(lowerBound, "hex") : previous,
          Buffer.from(marker),
        )
      } catch (error) {
        if (error.errcode === 5 || error.errcode === 6) return null
        throw error
      }
      if (hit && !lowerBound) previous = Buffer.from(hit.position, "hex")
      return hit ?? null
    },
    close: () => db.close(),
  }
}

async function measure(sender, viewer, sent, accepted, db, raw, evidence) {
  const prompt = streams?.prompts[nextStream++]
  const marker = prompt?.text ?? "chat1896-" + randomUUID()
  raw.id = marker
  const text = marker.padEnd(256, ".")
  const dock = sender.locator(css.conversationDock)
  await dock.locator("textarea").fill(text)
  const [senderClock, viewerClock] = await Promise.all([
    clockOffset(sender),
    clockOffset(viewer),
  ])
  raw.clockUncertaintyMs = senderClock.uncertaintyMs + viewerClock.uncertaintyMs
  const selector = css.message + '[data-role="user"]'
  await Promise.all(
    [sender, viewer].map((page) => page.evaluate(armPaint, { marker, selector })),
  )
  const button = dock.getByRole(...composerControls.send)
  await button.evaluate((el) =>
    el.addEventListener(
      "click",
      () => {
        window.__chatSample.action = performance.now()
      },
      { once: true, capture: true },
    ),
  )
  const stream = prompt ? await observeStream(viewer, evidence, prompt.markers) : null
  try {
    await button.click({ timeout: 5000 })
    const clicked = await sender.evaluate(() => window.__chatSample.action)
    if (clicked === null) throw new Error("No composer click observed")
    const action = clicked + senderClock.offsetMs
    raw.actionNodeMs = action
    raw.peerPaintMs = null
    raw.latePeerPaintMs = null
    raw.localEchoMs = null
    raw.originObservedMs = null
    if (db) raw.applied = null
    while (true) {
      const deadlinePassedBeforeRead = performance.now() - action >= 5000
      raw.executionId = sent.get(text) ?? null
      const committed = accepted.get(raw.executionId)
      if (committed) {
        raw.originObservedMs = committed.at - action
        raw.originCursor = committed.cursor
      }
      const [local, remote] = await Promise.all(
        [sender, viewer].map((p) => p.evaluate(() => window.__chatSample.paint)),
      )
      if (local !== null) raw.localEchoMs = local + senderClock.offsetMs - action
      if (remote !== null) {
        const elapsed = remote + viewerClock.offsetMs - action
        if (elapsed <= 5000) raw.peerPaintMs = elapsed
        else raw.latePeerPaintMs = elapsed
      }
      if (db && !raw.applied) {
        const hit = db.read(marker)
        if (hit) raw.applied = { ...hit, observedMs: performance.now() - action }
      }
      if (
        raw.peerPaintMs !== null &&
        raw.localEchoMs !== null &&
        raw.originObservedMs !== null &&
        (!db || raw.applied)
      )
        break
      if (deadlinePassedBeforeRead) break
      await sleep(20)
    }
    if (stream)
      raw.stream = await stream.result(action, viewerClock, db, raw.applied?.position)
  } finally {
    stream?.close()
  }
}

async function runSession(browser, stack, recordRoute, number, total, evidence) {
  const session = { number, plannedSamples: total, samples: [] }
  report.sessions.push(session)
  const close = []
  await withCleanup(
    async () => {
      const native = route === "retained"
      let link, viewerEndpoint
      if (!native) {
        link = await chatLink(Number(new URL(stack.gateway.url).port), report.network)
        close.push(() => link.close())
        viewerEndpoint = "ws://" + link.address
      }
      let viewerGateway = stack.gateway
      let db
      let checkPeerRoute
      const id = randomUUID()
      const title = "Window latency " + number
      await stack.client.conversation.create({ conversationId: id, agent })
      await stack.client.conversation.submit(
        stack.client.conversation.prepare(id, "hello from the grantor"),
      )
      if (
        !(await waitFor(
          async () =>
            (await stack.client.conversation.read(id)).messages?.some(
              (m) => m.userText === "hello from the grantor",
            ),
          30000,
        ))
      )
        throw new Error("Seed turn missing")
      await stack.client.conversation.rename(id, title)
      if (native) {
        const launch = scriptedLaunch(agent, { scenario: TEXT_REPLY_SCENARIO }).command
        viewerGateway = await startLocalGateway({
          stage: "ci",
          agent,
          port: await freePort(),
          instance: "chat-viewer",
          agentArgv: launch.argv,
          stagedRuntime: launch.stagedRuntime,
          semanticArgs: launch.semanticArgs,
          model: launch.model,
          mcpServers: [],
          signedOut: true,
          environment: tracing,
          native: {
            enabled: true,
            listenAddress: "127.0.0.1:" + (await freePort()),
            desktopLiveRecord: live,
          },
        })
        close.push(() => viewerGateway.stop())
        const client = await connectClient(viewerGateway, "chat-viewer", "panel")
        close.push(() => client.close())
        const binding = await recordRoute.openFollower({
          follower: client,
          grantor: stack.client,
          id,
        })
        close.push(binding.close)
        link = binding.link
        checkPeerRoute = binding.check
        session.routeAtStart = await checkPeerRoute()
        db = applyProbe(viewerGateway.directory, binding.peerKey)
        close.push(() => db.close())
        viewerEndpoint = viewerGateway.url.replace(/^http/, "ws")
      }
      const sent = new Map()
      const accepted = new Map()
      const events = await stack.client.subscribe(id, { kinds: ["turn.accepted"] })
      const listening = (async () => {
        for await (const batch of events)
          for (const event of batch.events)
            if (event.executionId)
              accepted.set(event.executionId, {
                at: performance.now(),
                cursor: event.cursor,
              })
      })()
      listening.catch(() => {})
      close.push(async () => {
        await events.close()
        await listening
      })
      const sender = await openWindow(
        browser,
        stack.url,
        stack.gateway,
        stack.gateway.url.replace(/^http/, "ws"),
        id,
        title,
        sent,
      )
      close.push(() => sender.close())
      const viewer = await openWindow(
        browser,
        stack.url,
        viewerGateway,
        viewerEndpoint,
        id,
        title,
      )
      close.push(() => viewer.close())
      const trace = () => readCarrierTrace(stack.gateway, viewerGateway, id, transport)
      if (
        native &&
        !(await waitFor(() => {
          const state = trace()
          return live ? state.accept.length && state.arms.length : state.product.length
        }, 30000))
      )
        throw new Error("No warm witness for the requested carrier on " + transport)
      session.shapedConnections = link.count()
      if (!session.shapedConnections)
        throw new Error("No connection used the measured link")
      for (let i = 0; i < total; i++) {
        const before = link.bytes()
        const raw = {}
        session.samples.push(raw)
        try {
          await measure(sender.page, viewer.page, sent, accepted, db, raw, evidence)
          if (native) {
            const delivered = trace()
            raw.witness = sampleWitness(raw, delivered)
            if (raw.stream) raw.stream.witnesses = streamWitnesses(raw, delivered)
          }
          if (workload === "reconnect") {
            raw.reconnect = await measureReconnect({
              link,
              stack,
              viewer: viewer.page,
              id,
              db,
            })
            if (native)
              raw.reconnect.witnesses = reconnectWitnesses(raw.reconnect, trace())
          }
        } catch (error) {
          raw.error = error.message
          throw error
        } finally {
          const after = link.bytes()
          raw.shapedBytes = {
            toOrigin: after.toOrigin - before.toOrigin,
            fromOrigin: after.fromOrigin - before.fromOrigin,
          }
          save()
        }
      }
      session.routeAtEnd = await checkPeerRoute?.()
    },
    async () => {
      const errors = []
      for (const cleanup of close.reverse())
        try {
          await cleanup()
        } catch (error) {
          errors.push(error)
        }
      if (errors.length) throw new AggregateError(errors, "Session cleanup failed")
    },
  )
}

save()
let browser, stack, recordRoute, evidence
let scenario = TEXT_REPLY_SCENARIO
let streams
let nextStream = 0
try {
  browser = await launch("chromium", { channel: "bundled" })
  report.browser = browser.version()
  const port = await freePort()
  if (route === "retained")
    recordRoute = await startChatRecordRoute({
      transport,
      binary,
      nativePort: port,
      network: report.network,
    })
  if (workload === "stream") {
    evidence = mkdtempSync(join(tmpdir(), "chat-stream-"))
    scenario = join(evidence, "scenario.json")
    streams = scriptedStreams(samples)
    writeFileSync(scenario, JSON.stringify(streams.scenario))
  }
  stack = await startGatewayStack({ agent, mode: "prod" }, "chat-latency", {
    as: "panel",
    scenario,
    evidence,
    environment: tracing,
    native: recordRoute ? { ...recordRoute.native, recordCarrier: true } : undefined,
  })
  for (let index = 0; index < sessions; index++)
    await runSession(
      browser,
      stack,
      recordRoute,
      index + 1,
      Math.floor(samples / sessions) + (index < samples % sessions ? 1 : 0),
      evidence,
    )
  if (
    report.sessions.length !== sessions ||
    report.sessions.some((s) => s.samples.length !== s.plannedSamples) ||
    report.summary.samples !== samples
  )
    throw new Error("Sessions ended before all planned sends were observed")
  report.complete = true
} catch (error) {
  report.error = error.message
  process.exitCode = 1
} finally {
  save()
  try {
    await stack?.close()
  } finally {
    try {
      await browser?.close()
    } finally {
      try {
        await recordRoute?.close()
      } finally {
        if (evidence) rmSync(evidence, { recursive: true, force: true })
      }
    }
  }
}
if (
  report.summary.unverifiedCarrier ||
  report.summary.unverifiedReconnectCarrier ||
  report.summary.unverifiedStreamCarrier ||
  report.summary.incompleteStreams ||
  report.summary.incompleteReconnects ||
  report.summary.missesAt5s ||
  report.summary.unobservedLocalEcho ||
  report.summary.unobservedOriginCommit ||
  report.summary.unobservedDurableApply ||
  report.summary.p95 > report.summary.targetMs
)
  process.exitCode = 1
console.log(
  JSON.stringify({ complete: report.complete, ...report.summary, error: report.error }),
)
