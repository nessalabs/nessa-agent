#!/usr/bin/env node
import { createHash, randomUUID } from "node:crypto"
import { readFileSync, writeFileSync } from "node:fs"
import { setTimeout as sleep } from "node:timers/promises"
import { parseArgs } from "node:util"
import { cpus, arch, release } from "node:os"
import { TEXT_REPLY_SCENARIO } from "../../../scripts/mcp-test-server/scenarios.mjs"
import { launch, openPage } from "./lib/browser.mjs"
import { gatewayHost } from "./lib/fake-host.mjs"
import {
  connectClient,
  panelCredential,
  startGatewayStack,
  waitFor,
} from "./lib/gateway-stack.mjs"
import { chatLink } from "./lib/chat-link.mjs"
import { armPaint, clockOffset, summarize } from "./lib/chat-paint.mjs"
import { css, composerControls } from "./lib/selectors.mjs"
import { openStressConversation } from "./lib/stress-conversation.mjs"

const { values } = parseArgs({
  options: {
    viewers: { type: "string", default: "1" },
    history: { type: "string", default: "0" },
    samples: { type: "string", default: "6" },
    slow: { type: "boolean", default: false },
    output: { type: "string" },
  },
})
const viewers = Number(values.viewers)
const history = Number(values.history)
const samples = Number(values.samples)
if (
  ![1, 10, 50].includes(viewers) ||
  ![0, 32].includes(history) ||
  !Number.isSafeInteger(samples) ||
  samples < 1 ||
  (values.slow && viewers < 2) ||
  !values.output
)
  throw new Error(
    "Use --viewers 1|10|50 --history 0|32 --samples COUNT --output PATH [--slow]",
  )

const rows = []
const report = { viewers, history, slow: values.slow, rows, complete: false }
const cleanups = []
const ENDPOINT = (gateway) => gateway.url.replace(/^http/, "ws")
const agent = "claude"
const readTracing = "nessa_gateway::product::conversation=debug"
process.env.RUST_LOG = [process.env.RUST_LOG || "info", readTracing].join(",")

function cpuTicks(pid) {
  const stats = readFileSync("/proc/" + pid + "/stat", "utf8")
  const fields = stats.slice(stats.lastIndexOf(")") + 2).split(" ")
  return Number(fields[11]) + Number(fields[12])
}

async function windowFor(browser, stack, id, title, ready) {
  const window = await openPage(browser, {
    url: new URL("/desktop.html", stack.url).href,
    layout: "columns",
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

async function observer(gateway, id, label, connections) {
  const client = await connectClient(gateway, label, "panel")
  cleanups.push(() => client.close())
  const stats = { frames: 0, payloadBytes: 0, seen: new Map(), ended: null }
  connections.push(stats)
  await client.subscriptions.view(id, {
    view({ view, cursor }) {
      const at = performance.now()
      stats.frames++
      stats.payloadBytes += Buffer.byteLength(JSON.stringify({ view, cursor }))
      for (const message of view.messages) {
        if (
          message.userText?.startsWith("chat1899-") &&
          !stats.seen.has(message.userText)
        ) {
          stats.seen.set(message.userText, at)
        }
      }
    },
    ended(end) {
      stats.ended = end.reason
    },
  })
  if (!(await waitFor(() => stats.frames, values.slow ? 120_000 : 20_000)))
    throw new Error("A viewer never received its initial snapshot")
}

try {
  const browser = await launch("chromium", { channel: "bundled" })
  cleanups.push(() => browser.close())
  const stack = await startGatewayStack({ agent, mode: "prod" }, "gateway-viewer-load", {
    as: "panel",
    scenario: TEXT_REPLY_SCENARIO,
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
  report.hardware = { cpu: cpus()[0]?.model, arch: arch(), osRelease: release() }
  const ready = history ? "history " + (history - 1) : "hello from the grantor"
  const sender = await windowFor(browser, stack, id, title, ready)
  const viewer = await windowFor(browser, stack, id, title, ready)
  const watchers = []
  const idle = []
  await observer(stack.gateway, other, "idle-observer", idle)
  let slowLink
  if (values.slow) {
    slowLink = await chatLink(Number(new URL(stack.gateway.url).port), {
      rttMs: 100,
      megabits: 0.04,
    })
    cleanups.push(() => slowLink.close())
  }
  for (let index = 1; index < viewers; index++) {
    const gateway =
      slowLink && index === viewers - 1
        ? { ...stack.gateway, url: "http://" + slowLink.address }
        : stack.gateway
    await observer(gateway, id, "hot-observer-" + index, watchers)
  }
  await sleep(250)
  const startLog = stack.gateway.log().length
  let authorReads = 0
  const startTicks = cpuTicks(stack.gateway.server.pid)
  const baseIdleFrames = idle[0].frames
  const baseFrames = watchers.map((watcher) => watcher.frames)
  const baseBytes = watchers.map((watcher) => watcher.payloadBytes)
  const dock = sender.locator(css.conversationDock)
  for (let index = 0; index < samples; index++) {
    const marker = "chat1899-" + randomUUID()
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
    const healthy = values.slow ? watchers.slice(0, -1) : watchers
    if (
      !(await waitFor(() => healthy.every((watcher) => watcher.seen.has(marker)), 5_000))
    )
      throw new Error("A healthy viewer missed a measured change")
    rows.push({
      marker,
      actionNodeMs: action,
      peerPaintMs: peerPaintMs <= 5_000 ? peerPaintMs : null,
      healthyViewerMs: healthy.map((watcher) => watcher.seen.get(marker) - action),
      slowViewerMs:
        values.slow && watchers.at(-1).seen.has(marker)
          ? watchers.at(-1).seen.get(marker) - action
          : null,
    })
    if (
      !(await waitFor(async () => {
        authorReads++
        return (await stack.client.conversation.read(id)).messages?.some(
          (message) => message.userText === marker && message.status === "completed",
        )
      }, 30_000))
    )
      throw new Error("A measured turn did not complete")
  }
  const finalLog = stack.gateway.log().slice(startLog)
  const reads = finalLog
    .split("\n")
    .filter((line) => line.includes("conversation read asked"))
  report.projectionReads = {
    hot: reads.filter((line) => line.includes(id)).length - authorReads,
    idle: reads.filter((line) => line.includes(other)).length,
  }
  if (report.projectionReads.hot <= 0)
    throw new Error("No hot subscription projection was observed in the gateway trace")
  report.cpuTicks = cpuTicks(stack.gateway.server.pid) - startTicks
  report.idleViews = idle[0].frames - baseIdleFrames
  report.fanout = watchers.map((watcher, index) => ({
    frames: watcher.frames - baseFrames[index],
    payloadBytes: watcher.payloadBytes - baseBytes[index],
    ended: watcher.ended,
  }))
  report.summary = summarize(rows, 350)
  report.complete = true
} catch (error) {
  report.error = error.message
  report.commandCode = error.code ?? error.cause?.code ?? null
  process.exitCode = 1
} finally {
  writeFileSync(values.output, JSON.stringify(report, null, 2) + "\n")
  for (const cleanup of cleanups.reverse()) await cleanup()
}
console.log(
  JSON.stringify({ ...report.summary, complete: report.complete, error: report.error }),
)
