#!/usr/bin/env node
import { createHash, randomUUID } from "node:crypto"
import { readFileSync, renameSync, writeFileSync } from "node:fs"
import { setTimeout as sleep } from "node:timers/promises"
import { parseArgs, stripVTControlCharacters } from "node:util"
import { availableParallelism, cpus, arch, release } from "node:os"
import { startLocalGateway } from "../../../scripts/mcp-test-server/local-gateway.mjs"
import { TEXT_REPLY_SCENARIO } from "../../../scripts/mcp-test-server/scenarios.mjs"
import { launch, openPage } from "./lib/browser.mjs"
import { gatewayHost } from "./lib/fake-host.mjs"
import {
  connectClient,
  panelCredential,
  scriptedLaunch,
  startGatewayStack,
  waitFor,
} from "./lib/gateway-stack.mjs"
import { chatLink } from "./lib/chat-link.mjs"
import { armPaint, clockOffset, summarize } from "./lib/chat-paint.mjs"
import { css, composerControls } from "./lib/selectors.mjs"
import { applyProbe } from "./lib/chat-retained-receipt.mjs"
import {
  readCarrierTrace,
  sampleWitness,
  verifiedCarrier,
} from "./lib/chat-carrier-witness.mjs"
import { startChatRecordRoute } from "./lib/chat-record-route.mjs"
import { freePort } from "./lib/server.mjs"
import { openStressConversation } from "./lib/stress-conversation.mjs"

const { values } = parseArgs({
  options: {
    route: { type: "string", default: "owner" },
    carrier: { type: "string" },
    transport: { type: "string", default: "direct" },
    viewers: { type: "string", default: "1" },
    history: { type: "string", default: "0" },
    samples: { type: "string", default: "6" },
    slow: { type: "boolean", default: false },
    output: { type: "string" },
    "binary-revision": { type: "string" },
    "fingerprints-output": { type: "string" },
  },
})
const retained = values.route === "retained"
const carrier = values.carrier ?? "product"
const selectedLive = retained && carrier === "live"
const viewers = Number(values.viewers)
const history = Number(values.history)
const samples = Number(values.samples)
if (
  !["owner", "retained"].includes(values.route) ||
  !["product", "live"].includes(carrier) ||
  (!retained && values.carrier !== undefined) ||
  values.transport !== "direct" ||
  ![1, 10, 50].includes(viewers) ||
  ![0, 32].includes(history) ||
  !Number.isSafeInteger(samples) ||
  samples < 1 ||
  (values.slow && viewers < 2) ||
  !values.output
)
  throw new Error(
    "Use --route owner|retained --viewers 1|10|50 --history 0|32 --samples COUNT --output PATH [--slow] [--carrier product|live --transport direct]",
  )

const rows = []
const report = {
  route: values.route,
  carrier: retained ? carrier : null,
  recordTransport: retained ? values.transport : null,
  viewers,
  history,
  slow: values.slow,
  binaryRevision: values["binary-revision"] ?? null,
  rows,
  complete: false,
}
const cleanups = []
const ENDPOINT = (gateway) => gateway.url.replace(/^http/, "ws")
const agent = "claude"
const rustLog = [
  process.env.RUST_LOG || "info",
  "nessa_gateway::product::conversation=debug",
  "nessa_gateway::product::subscription::target=debug",
  ...(retained
    ? ["nessa_client_core::retained=debug", "nessa_gateway::product::record_read=debug"]
    : []),
  ...(values["fingerprints-output"]
    ? ["nessa_gateway::product::subscription::fingerprint=trace"]
    : []),
].join(",")

function save() {
  const path = values.output + "." + process.pid + ".tmp"
  writeFileSync(path, JSON.stringify(report, null, 2) + "\n")
  renameSync(path, values.output)
}

function viewStats() {
  return { frames: 0, payloadBytes: 0, seen: new Map(), settled: new Map(), cursor: null }
}

function recordView(stats, view, cursor, bytes) {
  const at = performance.now()
  stats.frames++
  stats.payloadBytes += bytes
  stats.cursor = cursor
  for (const message of view.messages) {
    const marker = message.userText
    if (!marker?.startsWith("chat1899-")) continue
    if (!stats.seen.has(marker)) stats.seen.set(marker, at)
    if (message.status === "completed" && !stats.settled.has(marker))
      stats.settled.set(marker, { at, cursor })
  }
}

function frameListeners(page, id, incoming, outgoing) {
  page.on("websocket", (socket) => {
    if (!new URL(socket.url()).pathname.endsWith("/session")) return
    if (incoming) {
      socket.on("framereceived", ({ payload }) => {
        const frame = JSON.parse(String(payload))
        if (
          frame.event !== "conversation.view" ||
          frame.payload?.view?.conversationId !== id
        )
          return
        recordView(
          incoming,
          frame.payload.view,
          frame.payload.cursor,
          Buffer.byteLength(payload),
        )
      })
    }
    if (outgoing) {
      socket.on("framesent", ({ payload }) => {
        const frame = JSON.parse(String(payload))
        if (frame.method === "conversation.send" && frame.params?.conversationId === id)
          outgoing.set(frame.params.text, frame.params.executionId)
      })
    }
  })
}

const portOf = (gateway) => Number(new URL(gateway.url).port)
const through = (gateway, link) => ({ ...gateway, url: "http://" + link.address })

async function followerFor(originClient, route, hot, idle) {
  const launch = scriptedLaunch(agent, { scenario: TEXT_REPLY_SCENARIO }).command
  const gateway = await startLocalGateway({
    stage: "ci",
    agent,
    port: await freePort(),
    instance: "retained-fanout",
    agentArgv: launch.argv,
    stagedRuntime: launch.stagedRuntime,
    semanticArgs: launch.semanticArgs,
    model: launch.model,
    mcpServers: [],
    signedOut: true,
    native: {
      enabled: true,
      listenAddress: "127.0.0.1:" + (await freePort()),
      ...(selectedLive ? {} : { desktopLiveRecord: false }),
    },
    environment: { RUST_LOG: rustLog },
  })
  cleanups.push(() => gateway.stop())
  const control = await connectClient(gateway, "retained-fanout-control", "panel")
  cleanups.push(() => control.close())
  const binding = await route.openFollower({
    follower: control,
    grantor: originClient,
    id: hot,
    ids: [hot, idle],
  })
  cleanups.push(() => binding.close())
  const peer = async () =>
    (await control.peer.list()).items.find((item) =>
      Buffer.from(item.peerKey).equals(Buffer.from(binding.peerKey)),
    )
  if (!binding.credentialId) {
    const credentialId = (await peer())?.credentialId
    if (!credentialId) throw new Error("The enrolled follower has no read credential")
    await originClient.conversation.share(idle, credentialId, ["read"])
    await control.peer.follow({
      peerKey: binding.peerKey,
      conversations: [hot, idle],
      keepBytes: 268435456,
    })
  }
  async function checkRoute() {
    await binding.check()
    return (await peer())?.sync ?? null
  }
  if (
    !(await waitFor(async () => {
      const rows = (await control.conversation.list({})).conversations
      return [hot, idle].every((id) => rows.some((row) => row.conversationId === id))
    }, 45_000))
  )
    throw new Error("Follower did not list both granted conversations")
  const warm = await waitFor(async () => {
    const sync = await checkRoute()
    return sync?.state === "synced" && sync.conversations === 2 ? sync : null
  }, 45_000)
  if (!warm) throw new Error("Follower did not sync both grants before measurement")
  const viewerLink = await chatLink(portOf(gateway), { rttMs: 0, megabits: Infinity })
  cleanups.push(() => viewerLink.close())
  const idleLink = await chatLink(portOf(gateway), { rttMs: 0, megabits: Infinity })
  cleanups.push(() => idleLink.close())
  return {
    gateway,
    originLink: binding.link,
    viewerLink,
    idleLink,
    checkRoute,
    peerKey: binding.peerKey,
  }
}

function difference(before, after) {
  return {
    toOrigin: after.toOrigin - before.toOrigin,
    fromOrigin: after.fromOrigin - before.fromOrigin,
  }
}

function traceWork(log, hot, idle) {
  return Object.fromEntries(
    Object.entries({ hot, idle }).map(([label, id]) => {
      const lines = log.split("\n").filter((line) => line.includes(id))
      return [
        label,
        {
          reads: lines.filter((line) =>
            line.includes("subscription view projection requested"),
          ).length,
          encodes: lines.filter((line) =>
            line.includes("subscription view payload encoded"),
          ).length,
          wakes: lines.filter((line) => line.includes("subscription view woke")).length,
          membershipWakes: lines.filter(
            (line) =>
              line.includes("subscription view woke") && line.includes("membership"),
          ).length,
        },
      ]
    }),
  )
}

function cpuTicks(pid) {
  const stats = readFileSync("/proc/" + pid + "/stat", "utf8")
  const fields = stats.slice(stats.lastIndexOf(")") + 2).split(" ")
  return Number(fields[11]) + Number(fields[12])
}

async function windowFor(browser, stack, id, title, ready, { incoming, outgoing } = {}) {
  const window = await openPage(browser, {
    url: new URL("/desktop.html", stack.url).href,
    layout: "columns",
    preparePage: async (page) => frameListeners(page, id, incoming, outgoing),
    initScripts: [
      [
        gatewayHost,
        { endpoint: ENDPOINT(stack.gateway), credential: panelCredential(stack.gateway) },
      ],
    ],
  })
  cleanups.push(() => window.close())
  await openStressConversation(window.page, id, title)
  await window.page.locator(css.message).filter({ hasText: ready }).first().waitFor()
  return window.page
}

async function seed(client, id, title) {
  await client.conversation.create({ conversationId: id, agent })
  await client.conversation.submit(
    client.conversation.prepare(id, "hello from the grantor"),
  )
  if (
    !(await waitFor(
      async () =>
        (await client.conversation.read(id)).messages?.some(
          (message) =>
            message.userText === "hello from the grantor" &&
            message.status === "completed",
        ),
      30_000,
    ))
  )
    throw new Error("Seed turn did not complete")
  await client.conversation.rename(id, title)
}

async function observer(gateway, id, label, connections = []) {
  const client = await connectClient(gateway, label, "panel")
  cleanups.push(() => client.close())
  const stats = { ...viewStats(), ended: null }
  connections.push(stats)
  await client.subscriptions.view(id, {
    view({ view, cursor }) {
      recordView(stats, view, cursor, Buffer.byteLength(JSON.stringify({ view, cursor })))
    },
    ended(end) {
      stats.ended = end.reason
    },
  })
  if (!(await waitFor(() => stats.frames, values.slow ? 120_000 : 20_000)))
    throw new Error("A viewer never received its initial snapshot")
  return stats
}

try {
  const browser = await launch("chromium", { channel: "bundled" })
  cleanups.push(() => browser.close())
  const recordRoute = retained
    ? await startChatRecordRoute({
        transport: values.transport,
        binary: process.env.MCP_LIVE_NESSA,
        nativePort: await freePort(),
        network: { rttMs: 100, megabits: 10 },
      })
    : null
  if (recordRoute) cleanups.push(() => recordRoute.close())
  const stack = await startGatewayStack({ agent, mode: "prod" }, "gateway-viewer-load", {
    as: "panel",
    scenario: TEXT_REPLY_SCENARIO,
    environment: { RUST_LOG: rustLog },
    native: recordRoute
      ? { ...recordRoute.native, ...(selectedLive ? {} : { recordCarrier: false }) }
      : undefined,
  })
  cleanups.push(() => stack.close())
  const id = randomUUID()
  const other = randomUUID()
  const title = "Viewer fanout hot chat"
  await seed(stack.client, id, title)
  await seed(stack.client, other, "Viewer fanout idle chat")
  for (let index = 0; index < history; index++) {
    const text = ("history " + index + " ").padEnd(2048, ".")
    await stack.client.conversation.submit(stack.client.conversation.prepare(id, text))
    const ready = await waitFor(async () => {
      const view = await stack.client.conversation.read(id)
      return view.messages?.some(
        (message) => message.userText === text && message.status === "completed",
      )
    }, 30_000)
    if (!ready) throw new Error("A history seed turn did not complete")
  }

  report.binarySha256 = createHash("sha256")
    .update(readFileSync(stack.gateway.executable))
    .digest("hex")
  report.hardware = {
    cpu: cpus()[0]?.model,
    cpus: availableParallelism(),
    arch: arch(),
    osRelease: release(),
  }
  report.browser = browser.version()
  report.node = process.version
  report.harnessSha256 = createHash("sha256")
    .update(readFileSync(new URL(import.meta.url)))
    .digest("hex")
  const ready = history ? "history " + (history - 1) : "hello from the grantor"
  const follower = retained
    ? await followerFor(stack.client, recordRoute, id, other)
    : null
  const viewing = follower
    ? through(follower.gateway, follower.viewerLink)
    : stack.gateway
  const observedOrigin = retained
    ? await observer(stack.gateway, id, "origin-commit-cursor")
    : null
  const browserViewer = retained ? viewStats() : null
  const sent = new Map()
  const accepted = new Map()
  if (retained) {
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
    cleanups.push(async () => {
      await events.close()
      await listening
    })
  }
  const sender = await windowFor(browser, stack, id, title, ready, { outgoing: sent })
  const viewer = await windowFor(
    browser,
    { url: stack.url, gateway: viewing },
    id,
    title,
    ready,
    {
      incoming: browserViewer,
    },
  )
  let probe, trace
  if (retained) {
    probe = applyProbe(follower.gateway.directory, follower.peerKey, id)
    cleanups.push(() => probe.close())
    trace = () => readCarrierTrace(stack.gateway, follower.gateway, id, values.transport)
    if (
      selectedLive &&
      !(await waitFor(() => {
        const state = trace()
        return state.accept.length && state.arms.length
      }, 30_000))
    )
      throw new Error("The focused browser did not arm a direct LivePage")
  }
  const watchers = []
  const idle = []
  await observer(
    follower ? through(follower.gateway, follower.idleLink) : viewing,
    other,
    "idle-observer",
    idle,
  )
  let slowLink
  if (values.slow) {
    slowLink = await chatLink(portOf(follower?.gateway ?? viewing), {
      rttMs: 100,
      megabits: 0.04,
    })
    cleanups.push(() => slowLink.close())
  }
  for (let index = 1; index < viewers; index++) {
    const gateway =
      slowLink && index === viewers - 1 ? through(viewing, slowLink) : viewing
    await observer(gateway, id, "hot-observer-" + index, watchers)
  }
  await sleep(250)
  const measuredGateway = follower?.gateway ?? stack.gateway
  if (follower) {
    let lastMembership = traceWork(measuredGateway.log(), id, other).idle.membershipWakes
    let since = performance.now()
    if (
      !(await waitFor(() => {
        const count = traceWork(measuredGateway.log(), id, other).idle.membershipWakes
        if (count !== lastMembership) {
          lastMembership = count
          since = performance.now()
        }
        return performance.now() - since >= 1_000
      }, 5_000))
    )
      throw new Error("Follower membership wakes did not settle")
    report.membership = { before: await follower.checkRoute() }
  }
  const startLog = measuredGateway.log().length
  let authorReads = 0
  const startTicks = cpuTicks(measuredGateway.server.pid)
  const baseIdleFrames = idle[0].frames
  const baseFrames = watchers.map((watcher) => watcher.frames)
  const baseBytes = watchers.map((watcher) => watcher.payloadBytes)
  const links = follower
    ? {
        record: follower.originLink,
        healthyViewers: follower.viewerLink,
        idleViewer: follower.idleLink,
        ...(slowLink ? { slowViewer: slowLink } : {}),
      }
    : {}
  const wire = () =>
    Object.fromEntries(Object.entries(links).map(([name, link]) => [name, link.bytes()]))
  const dock = sender.locator(css.conversationDock)
  for (let index = 0; index < samples; index++) {
    const marker = "chat1899-" + randomUUID()
    const before = wire()
    const originBefore = observedOrigin?.cursor
    const beforeLog = measuredGateway.log().length
    const selector = css.message + '[data-role="user"]'
    await dock.locator("textarea").fill(marker)
    const [senderClock, viewerClock] = await Promise.all([
      clockOffset(sender),
      clockOffset(viewer),
    ])
    await Promise.all(
      [sender, viewer].map((page) => page.evaluate(armPaint, { marker, selector })),
    )
    const send = dock.getByRole(...composerControls.send)
    await send.evaluate((element) =>
      element.addEventListener(
        "click",
        () => {
          window.__chatSample.action = performance.now()
        },
        { capture: true, once: true },
      ),
    )
    await send.click()
    const click = await sender.evaluate(() => window.__chatSample.action)
    if (click === null) throw new Error("No composer click observed")
    const action = click + senderClock.offsetMs
    const painted = await waitFor(async () => {
      const paint = await viewer.evaluate(() => window.__chatSample.paint)
      return paint === null ? null : { time: paint }
    }, 5_000)
    const peerPaintMs = painted ? painted.time + viewerClock.offsetMs - action : null
    const receiptDeadline = action + 5_000
    const healthy = values.slow ? watchers.slice(0, -1) : watchers
    if (
      !(await waitFor(
        () =>
          healthy.every(
            (watcher) => (watcher.seen.get(marker) ?? Infinity) <= receiptDeadline,
          ),
        Math.max(1, receiptDeadline - performance.now()),
      ))
    )
      throw new Error("A healthy viewer missed a measured change")
    const row = {
      marker,
      actionNodeMs: action,
      clockUncertaintyMs: senderClock.uncertaintyMs + viewerClock.uncertaintyMs,
      peerPaintMs: peerPaintMs <= 5_000 ? peerPaintMs : null,
      healthyViewerMs: healthy.map((watcher) => watcher.seen.get(marker) - action),
      slowViewerMs:
        values.slow && watchers.at(-1).seen.has(marker)
          ? watchers.at(-1).seen.get(marker) - action
          : null,
    }
    rows.push(row)
    if (retained) {
      const survived = [browserViewer, ...healthy]
      const complete = await waitFor(
        () =>
          observedOrigin.settled.has(marker) &&
          survived.every((watcher) => watcher.settled.has(marker)),
        30_000,
      )
      const acceptedTurn = accepted.get(sent.get(marker))
      if (!complete || !acceptedTurn)
        throw new Error("A committed viewer sample did not settle")
      const originAfter = observedOrigin.settled.get(marker).cursor
      if (!originBefore || originAfter.incarnation !== originBefore.incarnation)
        throw new Error("Origin view cursor changed incarnation during the sample")
      const originRecords = Number(
        BigInt(originAfter.position) - BigInt(originBefore.position),
      )
      if (originRecords < 1) throw new Error("Origin view cursor did not advance")
      row.originCommit = {
        acceptedObservedMs: acceptedTurn.at - action,
        acceptedCursor: acceptedTurn.cursor,
        before: originBefore,
        after: originAfter,
        records: originRecords,
      }
      row.healthyViewerMs.unshift(browserViewer.seen.get(marker) - action)
      if (row.healthyViewerMs[0] > 5_000)
        throw new Error("Browser view receipt missed its deadline")
      const applied = await waitFor(() => probe.read(marker), 5_000)
      row.carrierReceipt = applied && {
        ...applied,
        route: values.transport,
        witness: sampleWitness(
          {
            actionNodeMs: action,
            applied: { position: applied.position, observedMs: row.healthyViewerMs[0] },
          },
          trace(),
        ),
      }
      if (!verifiedCarrier(row.carrierReceipt?.witness, carrier)) {
        save()
        throw new Error("No exact " + carrier + " carrier witness for a browser sample")
      }
      row.healthySettledMs = survived.map(
        (viewer) => viewer.settled.get(marker).at - action,
      )
      row.transport = Object.fromEntries(
        Object.entries(wire()).map(([name, after]) => [
          name,
          difference(before[name], after),
        ]),
      )
      row.work = traceWork(measuredGateway.log().slice(beforeLog), id, other)
    } else if (
      !(await waitFor(async () => {
        authorReads++
        return (await stack.client.conversation.read(id)).messages?.some(
          (message) => message.userText === marker && message.status === "completed",
        )
      }, 30_000))
    ) {
      throw new Error("A measured turn did not complete")
    }
    save()
  }
  const finalLog = measuredGateway.log().slice(startLog)
  if (values["fingerprints-output"]) {
    const fingerprints = finalLog
      .split("\n")
      .filter(
        (line) =>
          line.includes(id) && line.includes("subscription view payload fingerprint"),
      )
      .map(stripVTControlCharacters)
    if (!fingerprints.length) throw new Error("No view fingerprints were observed")
    writeFileSync(values["fingerprints-output"], fingerprints.join("\n") + "\n")
  }
  if (follower) {
    report.membership.after = await follower.checkRoute()
    report.linkConnections = Object.fromEntries(
      Object.entries(links).map(([name, link]) => [name, link.count()]),
    )
    if (Object.values(report.linkConnections).some((count) => count < 1))
      throw new Error("A measured transport hop was unused")
    report.projection = traceWork(finalLog, id, other)
    report.healthyViewReceipts = summarize(
      rows.flatMap((row) => row.healthyViewerMs.map((peerPaintMs) => ({ peerPaintMs }))),
      350,
    )
    const records = rows.reduce((total, row) => total + row.originCommit.records, 0)
    report.perOriginRecord = {
      records,
      hotProjections: rows.reduce((sum, row) => sum + row.work.hot.reads, 0) / records,
      hotEncodes: rows.reduce((sum, row) => sum + row.work.hot.encodes, 0) / records,
      transport: Object.fromEntries(
        Object.keys(links).map((name) => [
          name,
          Object.fromEntries(
            ["toOrigin", "fromOrigin"].map((direction) => [
              direction,
              rows.reduce((sum, row) => sum + row.transport[name][direction], 0) /
                records,
            ]),
          ),
        ]),
      ),
    }
    if (!report.projection.hot.reads || !report.projection.hot.encodes)
      throw new Error("Missing retained hot projection or encoding evidence")
  } else {
    const reads = finalLog
      .split("\n")
      .filter((line) => line.includes("conversation read asked"))
    report.projectionReads = {
      hot: reads.filter((line) => line.includes(id)).length - authorReads,
      idle: reads.filter((line) => line.includes(other)).length,
    }
    if (report.projectionReads.hot <= 0)
      throw new Error("No hot subscription projection was observed in the gateway trace")
  }
  report.cpuTicks = cpuTicks(measuredGateway.server.pid) - startTicks
  report.idleViews = idle[0].frames - baseIdleFrames
  report.fanout = watchers.map((watcher, index) => ({
    frames: watcher.frames - baseFrames[index],
    payloadBytes: watcher.payloadBytes - baseBytes[index],
    ended: watcher.ended,
  }))
  report.summary = summarize(rows, 350)
  report.complete =
    rows.length === samples && rows.every((row) => row.peerPaintMs !== null)
  if (!report.complete) throw new Error("A browser viewer missed a committed change")
} catch (error) {
  report.error = error.message
  report.commandCode = error.code ?? error.cause?.code ?? null
  process.exitCode = 1
} finally {
  save()
  for (const cleanup of cleanups.reverse()) await cleanup()
}
console.log(
  JSON.stringify({ ...report.summary, complete: report.complete, error: report.error }),
)
