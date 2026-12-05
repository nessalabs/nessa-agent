#!/usr/bin/env node
import { spawnSync } from "node:child_process"
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import { parseArgs } from "node:util"
import { chromium } from "playwright"
import { register } from "tsx/esm/api"
import { demoScenario, DEMO } from "../../../scripts/mcp-test-server/scenarios/demo.mjs"
import { demoPlan, demoSpec, demoCounts } from "./lib/demo-plan.mjs"
import { seedDemo } from "./lib/demo-seed.mjs"
import { startGatewayStack } from "./lib/gateway-stack.mjs"

register()

const { values } = parseArgs({
  options: {
    size: { type: "string", default: "large" },
    "long-turns": { type: "string" },
    out: { type: "string" },
    opens: { type: "string", default: "12" },
  },
})

const log = (line) => process.stderr.write(`${line}\n`)

function gatewayPid(port) {
  const found = spawnSync(
    "bash",
    ["-c", `lsof -t -iTCP:${port} -sTCP:LISTEN | head -1`],
    {
      encoding: "utf8",
    },
  )
  return Number(found.stdout.trim()) || undefined
}

function proc(pid) {
  const stat = readFileSync(`/proc/${pid}/stat`, "utf8").split(") ")[1].split(" ")
  const io = Object.fromEntries(
    readFileSync(`/proc/${pid}/io`, "utf8")
      .trim()
      .split("\n")
      .map((line) => line.split(": "))
      .map(([key, value]) => [key, Number(value)]),
  )
  const status = readFileSync(`/proc/${pid}/status`, "utf8")
  const rss = Number(/VmRSS:\s+(\d+)/.exec(status)[1]) * 1024
  const ticks = Number(stat[11]) + Number(stat[12])
  return {
    cpuMs: ticks * 10,
    rchar: io.rchar,
    readBytes: io.read_bytes,
    syscr: io.syscr,
    rss,
  }
}

const delta = (after, before) =>
  Object.fromEntries(Object.keys(after).map((key) => [key, after[key] - before[key]]))

function frameLedger() {
  const byName = new Map()
  const asked = new Map()
  const firsts = new Map()
  let origin = Date.now()
  const add = (name, bytes) => {
    if (!firsts.has(name)) firsts.set(name, Date.now() - origin)
    const entry = byName.get(name) ?? { count: 0, bytes: 0 }
    entry.count += 1
    entry.bytes += bytes
    byName.set(name, entry)
  }
  return {
    sent(text) {
      try {
        const frame = JSON.parse(text)
        if (frame.method) {
          asked.set(frame.id, frame.method)
          add(`> ${frame.method}`, text.length)
        }
      } catch {
        add("> unparsed", text.length)
      }
    },
    received(text) {
      try {
        const frame = JSON.parse(text)
        const named =
          frame.method ?? frame.event ?? frame.name ?? frame.params?.event ?? frame.type
        if (named) add(`< ${named}`, text.length)
        else if (frame.id !== undefined)
          add(`< ${asked.get(frame.id) ?? "?"} (result)`, text.length)
        else add(`< ? ${Object.keys(frame).join(",")}`, text.length)
      } catch {
        add("< binary", text.length ?? 0)
      }
    },
    start() {
      origin = Date.now()
      firsts.clear()
    },
    firsts() {
      return Object.fromEntries([...firsts.entries()].sort((a, b) => a[1] - b[1]))
    },
    take() {
      const rows = [...byName.entries()]
        .map(([name, entry]) => ({ name, ...entry }))
        .sort((a, b) => b.bytes - a.bytes)
      byName.clear()
      return rows
    },
  }
}

async function heap(cdp) {
  await cdp.send("HeapProfiler.collectGarbage")
  const { usedSize } = await cdp.send("Runtime.getHeapUsage")
  return usedSize
}

async function run() {
  const spec = demoSpec({
    size: values.size,
    seed: 1,
    agents: ["claude", "codex"],
    // Chats only: tasks are not what this measures.
    tasks: 0,
    ...(values["long-turns"] ? { longTurns: Number(values["long-turns"]) } : {}),
  })
  const plan = demoPlan(spec)
  log(`demo ${JSON.stringify(demoCounts(plan))}`)
  const folder = mkdtempSync(join(tmpdir(), "nessa-cost-"))
  const scenario = join(folder, "scenario.json")
  writeFileSync(scenario, JSON.stringify(demoScenario()))
  const stack = await startGatewayStack(
    { agent: "claude", mode: "dev", verbose: false },
    "cost",
    { as: "panel", scenario, others: ["codex"], web: true },
  )
  const report = { size: values.size, counts: demoCounts(plan) }
  let browser
  try {
    const seeded = await seedDemo(stack.client, plan, { parallel: 6, report: log })
    report.seedMs = seeded.ms
    const port = new URL(stack.gateway.url).port
    const pid = gatewayPid(port)
    log(`gateway pid ${pid}`)
    const link = spawnSync(
      stack.gateway.executable,
      ["web", "link", "--credential-file", stack.gateway.token],
      { env: stack.gateway.environment, encoding: "utf8" },
    ).stdout.trim()
    await sleep(3000)
    report.gatewayIdle = proc(pid)

    browser = await chromium.launch()
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
    await page.addInitScript(() => {
      const marks = { longTasks: [] }
      window.__listCost = marks
      new PerformanceObserver((list) => {
        for (const entry of list.getEntries())
          marks.longTasks.push([Math.round(entry.startTime), Math.round(entry.duration)])
      }).observe({ type: "longtask", buffered: true })
      new MutationObserver((_, observer) => {
        if (!document.querySelector("[data-session-row]")) return
        marks.firstRowInDom = Math.round(performance.now())
        observer.disconnect()
      }).observe(document, { childList: true, subtree: true })
    })
    const cdp = await page.context().newCDPSession(page)
    const ledger = frameLedger()
    page.on("websocket", (socket) => {
      socket.on("framesent", (frame) => ledger.sent(frame.payload))
      socket.on("framereceived", (frame) => ledger.received(frame.payload))
    })

    const before = proc(pid)
    const started = Date.now()
    ledger.start()
    await page.goto(link)
    const rows = page.locator("[data-session-row]")
    await rows
      .first()
      .waitFor({ timeout: 90_000 })
      .catch(async (error) => {
        await page.screenshot({ path: "/tmp/claude-0/cost-no-rows.png" })
        report.loadFrames = ledger.take()
        process.stdout.write(`${JSON.stringify(report.loadFrames)}\n`)
        throw error
      })
    report.firstRowMs = Date.now() - started
    report.firstFrameMs = ledger.firsts()
    report.window = await page.evaluate(() => window.__listCost)
    report.navigation = await page.evaluate(() => {
      const [entry] = performance.getEntriesByType("navigation")
      const scripts = performance
        .getEntriesByType("resource")
        .filter((resource) => /\.(js|css|wasm)/.test(resource.name))
      return {
        responseEnd: Math.round(entry.responseEnd),
        domContentLoaded: Math.round(entry.domContentLoadedEventEnd),
        load: Math.round(entry.loadEventEnd),
        assets: scripts.length,
        assetBytes: scripts.reduce((sum, resource) => sum + resource.encodedBodySize, 0),
        assetsDone: Math.round(
          Math.max(0, ...scripts.map((resource) => resource.responseEnd)),
        ),
      }
    })
    let last = -1
    for (;;) {
      const now = await rows.count()
      if (now === last) break
      last = now
      await sleep(1000)
    }
    report.rowsShown = last
    report.listSettledMs = Date.now() - started
    await sleep(3000)
    report.load = { frames: ledger.take(), gateway: delta(proc(pid), before) }
    report.windowHeapAfterLoad = await heap(cdp)

    const idleBefore = proc(pid)
    await sleep(10_000)
    report.idle10s = { frames: ledger.take(), gateway: delta(proc(pid), idleBefore) }

    const streamBefore = proc(pid)
    const chat = seeded.chats[0].conversationId
    await stack.client.conversation.submit(
      stack.client.conversation.prepare(chat, `${DEMO.essay} while the list is shown`),
    )
    const streamStart = Date.now()
    for (;;) {
      const view = await stack.client.conversation.read(chat)
      const lastTurn = view.messages.findLast((message) =>
        message.userText?.includes("while the list"),
      )
      if (lastTurn && ["completed", "failed", "cancelled"].includes(lastTurn.status))
        break
      if (Date.now() - streamStart > 120_000) break
      await sleep(250)
    }
    await sleep(3000)
    report.streaming = {
      ms: Date.now() - streamStart,
      frames: ledger.take(),
      gateway: delta(proc(pid), streamBefore),
    }

    const changeBefore = proc(pid)
    for (const each of seeded.chats.slice(0, 5)) {
      await stack.client.conversation.rename(
        each.conversationId,
        `${each.title} (renamed)`,
      )
      await sleep(1000)
    }
    await sleep(2000)
    report.fiveRenames = {
      frames: ledger.take(),
      gateway: delta(proc(pid), changeBefore),
    }

    const planned = [...plan.projects.flatMap((project) => project.chats), ...plan.loose]
    const lastSaid = new Map(
      seeded.chats.map((each, at) => [
        each.conversationId,
        planned[at].prompts.at(-1).text,
      ]),
    )
    if (seeded.long)
      lastSaid.set(seeded.long.conversationId, plan.long.prompts.at(-1).text)
    const visible = await page
      .locator("[data-session-row]")
      .evaluateAll((rows) => [
        ...new Set(rows.map((row) => row.getAttribute("data-session-row"))),
      ])
    const ids = visible.filter((id) => lastSaid.has(id)).slice(0, Number(values.opens))
    if (
      seeded.long &&
      visible.includes(seeded.long.conversationId) &&
      !ids.includes(seeded.long.conversationId)
    )
      ids.unshift(seeded.long.conversationId)
    const opens = []
    const openBefore = proc(pid)
    for (const id of [...ids, ids[0], ids[1]]) {
      const row = page.locator(`[data-session-row="${id}"]`).first()
      if ((await row.count()) === 0) {
        opens.push({ id, ms: null, note: "no row" })
        continue
      }
      const at = Date.now()
      await row.click()
      const shown = await page
        .locator(`.workspace-transcript .workspace-message[data-role="user"]`, {
          hasText: lastSaid.get(id),
        })
        .first()
        .waitFor({ timeout: 30_000 })
        .then(
          () => true,
          () => false,
        )
      opens.push({ id, ms: Date.now() - at, shown })
      await sleep(500)
    }
    report.opens = {
      each: opens,
      frames: ledger.take(),
      gateway: delta(proc(pid), openBefore),
    }
    report.windowHeapAfterOpens = await heap(cdp)
    report.gatewayEnd = proc(pid)
  } finally {
    await browser?.close()
    await stack.close()
    rmSync(folder, { recursive: true, force: true })
  }
  const text = JSON.stringify(report, null, 2)
  if (values.out) writeFileSync(values.out, text)
  process.stdout.write(`${text}\n`)
}

run().then(
  () => process.exit(0),
  (error) => {
    log(error.stack)
    process.exit(1)
  },
)
