#!/usr/bin/env node
import { spawnSync } from "node:child_process"
import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { parseArgs } from "node:util"
import { register } from "tsx/esm/api"
import { demoScenario } from "../../../scripts/mcp-test-server/scenarios/demo.mjs"
import { launch } from "./lib/browser.mjs"
import { demoPlan, demoSpec } from "./lib/demo-plan.mjs"
import { seedDemo } from "./lib/demo-seed.mjs"
import { startGatewayStack } from "./lib/gateway-stack.mjs"
import { median } from "./lib/perf.mjs"
import { css } from "./lib/selectors.mjs"

register()

const HELP = `Usage: node verification/desktop/scripts/startup-load.mjs [options]

Seeds a demo gateway that serves the desktop window, opens the window cold
(a new browser context each run, so nothing is cached) and reports, per run
and as medians, on the document's own clock:

  firstContentfulPaintMs  the paint entry
  firstRowMs              the first sidebar chat row in the document
  scriptBytes             JavaScript decoded before the first row, and
  scriptTransferBytes     what crossed the network for it
  scriptFiles             how many script files that took
  scriptDurationMs        Chromium's ScriptDuration at the first row
                          (parse, compile and run)
  heapUsedBytes           JSHeapUsedSize at the first row

  --size <name>        Demo size (default large).
  --runs <n>           Cold loads (default 5).
  --web <dir>          Serve this already built window (a \`pnpm build\` dist)
                       instead of building this checkout's.
  --network <list>     local, remote (40 ms round trip, 20 Mbit/s down), or both
                       comma-separated (default local).
  --coding <list>      compressed (the browser's own Accept-Encoding), identity
                       (every asset asked for uncompressed), or both (default compressed).
  --channel <name>     Chromium channel (default bundled).
  --out <file>         Also write the JSON there.

Prints one JSON object on stdout; progress goes to stderr.`

const networks = {
  local: null,
  remote: {
    offline: false,
    latency: 40,
    downloadThroughput: (20 * 1024 * 1024) / 8,
    uploadThroughput: (5 * 1024 * 1024) / 8,
  },
}

function firstRowProbe(selector) {
  const found = () => {
    if (window.__firstRowMs !== undefined) return
    if (!document.querySelector(selector)) return
    window.__firstRowMs = performance.now()
    window.__firstRowScripts = performance
      .getEntriesByType("resource")
      .filter((entry) => entry.name.split("?")[0].endsWith(".js"))
      .map((entry) => ({
        decoded: entry.decodedBodySize,
        transfer: entry.transferSize,
      }))
  }
  new MutationObserver(found).observe(document, { subtree: true, childList: true })
}

function signInLink(gateway) {
  const printed = spawnSync(
    gateway.executable,
    ["web", "link", "--credential-file", gateway.token],
    { env: gateway.environment, encoding: "utf8", timeout: 30_000 },
  )
  if (printed.status !== 0)
    throw new Error(`nessa web link failed: ${printed.stderr.trim() || printed.status}`)
  return printed.stdout.trim()
}

async function coldLoad(browser, gateway, { network, coding }) {
  const identity = coding === "identity"
  const context = await browser.newContext({
    viewport: { width: 1440, height: 900 },
    extraHTTPHeaders: identity ? { "Accept-Encoding": "identity" } : undefined,
  })
  try {
    const page = await context.newPage()
    await page.addInitScript(firstRowProbe, css.sessionRow)
    const cdp = await context.newCDPSession(page)
    await cdp.send("Performance.enable")
    await cdp.send("Network.enable")
    if (networks[network])
      await cdp.send("Network.emulateNetworkConditions", networks[network])
    const encodings = new Map()
    page.on("response", (response) => {
      if (!response.url().endsWith(".js")) return
      const encoding = response.headers()["content-encoding"] ?? "none"
      encodings.set(encoding, (encodings.get(encoding) ?? 0) + 1)
    })
    await page.goto(signInLink(gateway))
    await page.waitForFunction(() => window.__firstRowMs !== undefined, null, {
      timeout: 120_000,
    })
    const metrics = Object.fromEntries(
      (await cdp.send("Performance.getMetrics")).metrics.map(({ name, value }) => [
        name,
        value,
      ]),
    )
    const sample = await page.evaluate(() => ({
      firstContentfulPaintMs:
        performance.getEntriesByName("first-contentful-paint")[0]?.startTime ?? null,
      firstRowMs: window.__firstRowMs,
      scripts: window.__firstRowScripts,
    }))
    return {
      firstContentfulPaintMs: round(sample.firstContentfulPaintMs),
      firstRowMs: round(sample.firstRowMs),
      scriptFiles: sample.scripts.length,
      scriptBytes: sum(sample.scripts.map((script) => script.decoded)),
      scriptTransferBytes: sum(sample.scripts.map((script) => script.transfer)),
      scriptDurationMs: round(metrics.ScriptDuration * 1000),
      heapUsedBytes: metrics.JSHeapUsedSize,
      encodings: Object.fromEntries(encodings),
    }
  } finally {
    await context.close()
  }
}

const sum = (values) => values.reduce((total, value) => total + value, 0)
const round = (value) => (value == null ? null : Math.round(value))

function medians(samples) {
  const keys = Object.keys(samples[0]).filter(
    (key) => typeof samples[0][key] === "number",
  )
  return Object.fromEntries(
    keys.map((key) => [key, round(median(samples.map((s) => s[key])))]),
  )
}

async function run() {
  const { values } = parseArgs({
    options: {
      size: { type: "string", default: "large" },
      runs: { type: "string", default: "5" },
      web: { type: "string" },
      network: { type: "string", default: "local" },
      coding: { type: "string", default: "compressed" },
      channel: { type: "string", default: "bundled" },
      out: { type: "string" },
      help: { type: "boolean", default: false },
    },
  })
  if (values.help) {
    process.stdout.write(`${HELP}\n`)
    return
  }
  const list = (text) => text.split(",").map((item) => item.trim())
  const conditions = list(values.network).flatMap((network) =>
    list(values.coding).map((coding) => ({ network, coding })),
  )
  for (const { network, coding } of conditions) {
    if (!Object.hasOwn(networks, network))
      throw new Error(`--network takes ${Object.keys(networks).join(", ")}`)
    if (!["compressed", "identity"].includes(coding))
      throw new Error("--coding takes compressed or identity")
  }
  const runs = Number(values.runs)
  const spec = demoSpec({ size: values.size, seed: 1, agents: ["claude"], tasks: 0 })
  const folder = mkdtempSync(join(tmpdir(), "nessa-startup-load-"))
  const scenario = join(folder, "scenario.json")
  writeFileSync(scenario, JSON.stringify(demoScenario()))
  const stack = await startGatewayStack(
    { agent: "claude", mode: "dev", verbose: false },
    "startup-load",
    { as: "panel", scenario, web: values.web ?? true },
  )
  const browser = await launch("chromium", { channel: values.channel })
  try {
    const seeded = await seedDemo(stack.client, demoPlan(spec), {
      parallel: 4,
      report: (line) => process.stderr.write(`${line}\n`),
    })
    process.stderr.write(`seeded in ${Math.round(seeded.ms / 1000)} s\n`)
    const results = []
    for (const condition of conditions) {
      await coldLoad(browser, stack.gateway, condition)
      const samples = []
      for (let index = 0; index < runs; index += 1) {
        const sample = await coldLoad(browser, stack.gateway, condition)
        process.stderr.write(
          `${condition.network} ${condition.coding} run ${index + 1}: ${JSON.stringify(sample)}\n`,
        )
        samples.push(sample)
      }
      results.push({ ...condition, median: medians(samples), samples })
    }
    const result = { size: values.size, web: values.web ?? "this checkout", results }
    const text = `${JSON.stringify(result, null, 2)}\n`
    if (values.out) writeFileSync(values.out, text)
    process.stdout.write(text)
  } finally {
    await browser.close()
    await stack.close()
    rmSync(folder, { recursive: true, force: true })
  }
}

run().catch((error) => {
  process.stderr.write(`failed: ${error.stack ?? error.message}\n`)
  process.exit(1)
})
