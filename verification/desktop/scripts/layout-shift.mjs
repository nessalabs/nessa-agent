#!/usr/bin/env node
import { spawnSync } from "node:child_process"
import { mkdirSync, readdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"

import { launch, openPage, waitUntilSettled } from "./lib/browser.mjs"
import { log, parseOptions, UsageError } from "./lib/cli.mjs"
import {
  INPUT_PARDON_MS,
  SLOW_4G,
  approxShiftValue,
  cannotMeasure,
  classifyRun,
  controlMoves,
  exitStatus,
  markdownReport,
  msUntilLengthChange,
  pageScript,
  sessionScore,
} from "./lib/layout-shift.mjs"
import { repoRoot, target } from "./lib/server.mjs"
import { css, keys, names } from "./lib/selectors.mjs"
import { sessionRowById } from "./lib/selectors/desktop.mjs"

const WIDTHS = {
  phone: [390, 844],
  wide: [1440, 900],
  desktop: [1100, 760],
  panel: [420, 900],
  call: [336, 48],
  output: [960, 720],
}

const PAGES = [
  {
    name: "desktop",
    path: "/desktop.html",
    widths: ["phone", "wide", "desktop"],
    flows: true,
  },
  {
    name: "transcript-preview",
    path: "/transcript-preview.html",
    widths: ["phone", "wide", "panel"],
  },
  {
    name: "messages-preview",
    path: "/messages-preview.html",
    widths: ["phone", "wide", "panel"],
  },
  { name: "sign-in", path: "/index.html", widths: ["phone", "wide", "panel"] },
  {
    name: "setup",
    path: "/index.html?surface=setup",
    widths: ["phone", "wide", "panel"],
  },
  { name: "icon", path: "/icon.html", widths: ["phone", "wide", "panel"] },
  { name: "output", path: "/output.html", widths: ["phone", "wide", "output"] },
  { name: "call", path: "/call.html", widths: ["phone", "wide", "call"] },
]

const RUNS = join(repoRoot, "verification/desktop/evidence/layout-shift/runs")

const meta = {
  name: "layout-shift",
  summary:
    "record layout shifts on a cold slow load, at the phone, 1440, and the shipped window",
  options: {
    label: { type: "string", default: "run" },
    pages: {
      type: "string",
      default: PAGES.map((page) => page.name).join(","),
    },
    widths: { type: "string", default: "" },
    threshold: { type: "string", default: "0.1" },
    move: { type: "string", default: "8" },
    settle: { type: "string", default: "2500" },
    video: { type: "boolean", default: true },
    flows: { type: "boolean", default: true },
  },
  defaults: { engine: "chromium,webkit" },
  help: `
Records every layout shift on a Slow 4G load with the cache disabled.
Chromium uses the Layout Instability API. WebKit samples layout boxes.

  pnpm check:layout-shift
  pnpm check:layout-shift -- --label before --pages desktop --engine chromium
  node verification/desktop/scripts/layout-shift.mjs compare before after

--pages     Comma list. Default: every page the design names.
--widths    phone, wide, desktop, panel, call, output. Default: each page's own.
--threshold Unexpected session score that fails the run (default 0.1).
--move      Pixels an interactive element may move before the run fails (default 8).
--settle    Milliseconds to keep watching after the load (default 2500).
--no-video  Skip the recording.
--no-flows  Load only; do not click through the desktop.
--label     Directory name under verification/desktop/evidence/layout-shift/runs.`,
}

function pageUrl(base, path) {
  const url = new URL(base)
  const [pathname, search = ""] = path.split("?")
  url.pathname = pathname
  url.search = search
  return url.href
}

function runsDir(label) {
  return join(RUNS, label.replace(/[^a-z0-9-]+/gi, "-").toLowerCase() || "run")
}

async function prepareThrottle(page, context, { engine, phone, movePx }) {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]).catch(() => {})
  await page.addInitScript(pageScript(movePx))
  if (engine !== "chromium") {
    await page.route("**/*", async (route) => {
      await new Promise((resolve) => setTimeout(resolve, SLOW_4G.latency))
      await route.continue()
    })
    return
  }
  const cdp = await context.newCDPSession(page)
  await cdp.send("Network.enable")
  await cdp.send("Network.setCacheDisabled", { cacheDisabled: true })
  await cdp.send("Network.emulateNetworkConditions", { offline: false, ...SLOW_4G })
  if (phone) await cdp.send("Emulation.setCPUThrottlingRate", { rate: 4 })
}

async function begin(page, name, region) {
  return page.evaluate(
    ({ name, region }) => {
      window.__shiftPhase = name
      window.__shiftWatch = { region, streaming: false, at: performance.now() }
      return performance.now()
    },
    { name, region },
  )
}

async function finish(page) {
  return page.evaluate(() => {
    const t = performance.now()
    window.__shiftWatch = { region: "", streaming: false, at: t }
    return t
  })
}

async function pardoned(page, steps, name, region, act) {
  const at = await begin(page, name, region)
  await act()
  await page.waitForTimeout(INPUT_PARDON_MS)
  const until = await finish(page)
  steps.push({ name, at, until, region, streaming: false })
}

async function miss(missed, name, error) {
  missed.push(`${name}: ${error.message.split("\n")[0]}`)
}

async function desktopFlows(page, steps, missed) {
  const row = (id) => page.locator(sessionRowById(id)).first()
  try {
    const open = page.locator(css.liveTime)
    if ((await open.count()) === 0) {
      await pardoned(page, steps, "open-running", css.pane, () =>
        row("split-panes").click({ timeout: 5000 }),
      )
    }
    await page.locator(css.liveTime).waitFor({ timeout: 5000 })
    const label = await page.locator(css.liveTime).first().innerText()
    const at = await begin(page, "live-time", "")
    await page.waitForTimeout(msUntilLengthChange(label.trim()))
    const until = await finish(page)
    steps.push({ name: "live-time", at, until, region: "", streaming: false })
  } catch (error) {
    await miss(missed, "live-time", error)
  }

  try {
    await pardoned(page, steps, "settings", css.settings, () =>
      page.keyboard.press(keys.settings),
    )
    await page.locator(css.settings).waitFor({ timeout: 5000 })
    const nav = page.getByRole("navigation", { name: "Settings categories" })
    for (const [category, tab] of [
      ["Workspace", "Layout"],
      ["Advanced", "Mode"],
    ]) {
      const categoryButton = nav.getByRole("button", { name: category, exact: true })
      if (!(await categoryButton.isVisible().catch(() => false))) {
        missed.push(
          `settings-${category}: the category list is not on screen at this width`,
        )
        continue
      }
      await pardoned(page, steps, `settings-${category}`, css.settings, async () => {
        await categoryButton.click()
        await page.getByRole("tab", { name: tab, exact: true }).click()
      })
    }
    await pardoned(page, steps, "settings-close", css.settings, async () => {
      await page.getByRole("button", { name: names.leaveSettings }).first().click()
      await page.locator(css.settings).waitFor({ state: "detached", timeout: 10_000 })
    })
  } catch (error) {
    await miss(missed, "settings", error)
    await page
      .getByRole("button", { name: names.leaveSettings })
      .first()
      .click()
      .catch(() => {})
  }

  try {
    const overviewRegion = `${css.overviewLayer}, ${css.workspaceContent}`
    await pardoned(page, steps, "overview", overviewRegion, () =>
      page.keyboard.press(keys.overview),
    )
    await page.locator(css.overview).waitFor({ timeout: 5000 })
    const rowRegion = overviewRegion
    const rowAt = await begin(page, "overview-row", rowRegion)
    await page.locator(`${css.overview} [data-overview-item]`).first().click()
    await page
      .locator(css.overview)
      .waitFor({ state: "detached", timeout: 2000 })
      .catch(() => {})
    const rowUntil = await finish(page)
    steps.push({
      name: "overview-row",
      at: rowAt,
      until: Math.max(rowUntil, rowAt + INPUT_PARDON_MS),
      region: rowRegion,
      streaming: true,
    })
    await pardoned(page, steps, "overview-close", overviewRegion, () =>
      page.keyboard.press(keys.escape),
    )
  } catch (error) {
    await miss(missed, "overview", error)
    await page.keyboard.press(keys.escape).catch(() => {})
  }

  const words = "layout shift"
  const field = page.locator(`${css.focusedPane} ${css.field}`)
  const transcript = `${css.focusedPane} ${css.transcript}`
  const streamRegion = `${transcript}, ${css.focusedPane} ${css.liveTime}`
  const composer = `${css.focusedPane} ${css.composerCard}`
  let streamAt
  try {
    await field.click({ timeout: 5000 })
    await pardoned(page, steps, "type", composer, () => field.fill(words))
    const at = await begin(page, "send", `${composer}, ${streamRegion}`)
    await page.keyboard.press(keys.enter)
    await page.waitForTimeout(INPUT_PARDON_MS)
    streamAt = await begin(page, "stream", streamRegion)
    steps.push({
      name: "send",
      at,
      until: streamAt,
      region: `${composer}, ${streamRegion}`,
      streaming: false,
    })
    await page.waitForFunction(
      ([selector, text]) => {
        const node = document.querySelector(selector)
        if (!node || !node.textContent.includes(text)) return false
        const mark = node.textContent.length
        const previous = window.__shiftTranscriptMark
        const now = performance.now()
        if (!previous || previous.mark !== mark) {
          window.__shiftTranscriptMark = { mark, at: now }
          return false
        }
        return now - previous.at > 800
      },
      [transcript, words],
      { timeout: 20000 },
    )
    const until = await finish(page)
    steps.push({
      name: "stream",
      at: streamAt,
      until,
      region: streamRegion,
      streaming: true,
    })
  } catch (error) {
    await miss(missed, "send", error)
    if (streamAt !== undefined && !steps.some((step) => step.name === "stream")) {
      const until = await finish(page).catch(() => streamAt)
      steps.push({
        name: "stream",
        at: streamAt,
        until,
        region: streamRegion,
        streaming: true,
      })
    }
  }

  try {
    const target = row("split-panes")
    await target.hover({ timeout: 5000 })
    await pardoned(
      page,
      steps,
      "session-menu",
      `${sessionRowById("split-panes")}, [role=menu]`,
      () => target.locator("[data-session-action=more]").click({ timeout: 5000 }),
    )
    await page.keyboard.press(keys.escape)
  } catch (error) {
    await miss(missed, "session-menu", error)
  }

  try {
    await pardoned(page, steps, "open-signing", css.pane, () =>
      row("signing").click({ timeout: 5000 }),
    )
    const at = await begin(page, "copy", "")
    await page.locator(css.approvalCopy).first().click({ timeout: 5000 })
    await page.waitForTimeout(400)
    const until = await finish(page)
    steps.push({ name: "copy", at, until, region: "", streaming: false })
  } catch (error) {
    await miss(missed, "copy", error)
  }

  try {
    await pardoned(page, steps, "switcher", "[role=dialog]", async () => {
      await page.keyboard.press(keys.switcher)
      await page.locator(css.switcherField).waitFor({ timeout: 5000 })
    })
    await page.keyboard.press(keys.escape)
  } catch (error) {
    await miss(missed, "switcher", error)
  }
}

async function measure(browser, base, pageSpec, widthName, engine, options, dir) {
  const [width, height] = WIDTHS[widthName]
  const route = pageUrl(base, pageSpec.path)
  const videoDir = join(dir, ".tmp")
  mkdirSync(videoDir, { recursive: true })
  const missed = []
  const steps = []
  let opened
  let error = null
  try {
    opened = await openPage(browser, {
      url: route,
      width,
      height,
      dsf: 1,
      layout: "columns",
      readySelector: "#root > *",
      readyTimeout: 360_000,
      settle: false,
      videoDir: options.video ? videoDir : undefined,
      preparePage: (page, context) =>
        prepareThrottle(page, context, {
          engine,
          phone: widthName === "phone",
          movePx: Number(options.move),
        }),
    })
    const page = opened.page
    await waitUntilSettled(page, 180_000).catch(() => {})
    await page.waitForTimeout(Number(options.settle))
    if (pageSpec.flows && options.flows) await desktopFlows(page, steps, missed)
    await page
      .screenshot({ path: join(dir, `${pageSpec.name}-${widthName}-${engine}.png`) })
      .catch(() => {})
  } catch (cause) {
    error = cause.message.split("\n")[0]
  }
  let raw = { shifts: [], boxes: [] }
  if (opened) {
    raw = await opened.page
      .evaluate(() => ({
        shifts: window.__shifts || [],
        boxes: window.__boxes || [],
        truncated: Boolean(window.__boxesTruncated),
      }))
      .catch(() => raw)
    const video = opened.page.video()
    await opened.close()
    if (video) {
      await video
        .saveAs(join(dir, `${pageSpec.name}-${widthName}-${engine}.webm`))
        .catch(() => {})
    }
  }
  const viewport = { w: width, h: height }
  const boxes = raw.boxes.map((shift) => ({
    ...shift,
    value: Number(
      approxShiftValue(shift.sources[0]?.from, shift.sources[0]?.to, viewport).toFixed(4),
    ),
  }))
  const classified = classifyRun(
    engine,
    engine === "chromium" ? raw.shifts : boxes,
    boxes,
    steps,
  )
  const movePx = Number(options.move)
  return {
    name: pageSpec.name,
    route: pageSpec.path,
    width: widthName,
    viewport: [width, height],
    engine,
    error,
    cannotRun: cannotMeasure(engine, raw.truncated, error),
    missed,
    truncated: Boolean(raw.truncated),
    note:
      engine === "webkit"
        ? "WebKit score is the layout-box approximation. Throughput was not limited; each request waited 562.5 ms." +
          (raw.truncated
            ? " Position changes under the movement limit were dropped after 400, so this score is incomplete."
            : "")
        : raw.truncated
          ? "Position changes under the movement limit were dropped after 400. A change at or above that limit is still recorded."
          : "",
    video: options.video ? `${pageSpec.name}-${widthName}-${engine}.webm` : "",
    unexpectedCls: sessionScore(classified.scored),
    shifts: classified.scored,
    moves: controlMoves(engine, classified.sampled, classified.scored, movePx),
    boxes: engine === "chromium" ? boxes.length : undefined,
  }
}

function compare(before, after) {
  const left = runsDir(before)
  const right = runsDir(after)
  const out = join(RUNS, "compare")
  mkdirSync(out, { recursive: true })
  let failed = false
  for (const file of readdirSync(left).filter((name) => name.endsWith(".webm"))) {
    const other = join(right, file)
    if (!readdirSync(right).includes(file)) continue
    const dest = join(out, file.replace(/\.webm$/, ".mp4"))
    const result = spawnSync(
      "ffmpeg",
      [
        "-y",
        "-loglevel",
        "error",
        "-i",
        join(left, file),
        "-i",
        other,
        "-filter_complex",
        "[0:v]pad=iw+24:ih:0:0:white[l];[l][1:v]hstack=inputs=2,pad=ceil(iw/2)*2:ceil(ih/2)*2",
        "-c:v",
        "libx264",
        "-crf",
        "18",
        "-pix_fmt",
        "yuv420p",
        "-movflags",
        "+faststart",
        dest,
      ],
      { stdio: "inherit" },
    )
    if (result.status !== 0) failed = true
    else log(dest)
  }
  process.exit(failed ? 1 : 0)
}

const argv = process.argv.slice(2)
if (argv[0] === "compare") compare(argv[1], argv[2])

let options
try {
  options = parseOptions(meta, argv)
} catch (error) {
  if (!(error instanceof UsageError)) throw error
  process.stderr.write(`${error.message}\n`)
  process.exit(2)
}
if (options.help) {
  process.stdout.write(`${meta.summary}\n${meta.help}\n`)
  process.exit(0)
}

const threshold = Number(options.threshold)
const chosen = new Set(options.list(options.pages))
const widthFilter = new Set(options.list(options.widths))
const pages = PAGES.filter((page) => chosen.has(page.name))
const dir = runsDir(options.label)
mkdirSync(dir, { recursive: true })

const server = await target(options)
const results = []
try {
  for (const engine of options.engines) {
    const browser = await launch(engine, options)
    try {
      for (const pageSpec of pages) {
        const widths = pageSpec.widths.filter(
          (name) => widthFilter.size === 0 || widthFilter.has(name),
        )
        for (const widthName of widths) {
          log(`${engine} ${pageSpec.name} ${widthName}`)
          const result = await measure(
            browser,
            server.url,
            pageSpec,
            widthName,
            engine,
            options,
            dir,
          )
          results.push(result)
          log(
            `${result.error ? "!" : result.unexpectedCls > threshold || result.moves.length ? "×" : "✓"} ${result.name} ${result.width} ${engine}: score ${result.unexpectedCls}, ${result.shifts.length} shifts${result.error ? ` (${result.error})` : ""}`,
          )
        }
      }
    } finally {
      await browser.close()
    }
  }
} finally {
  await server.close()
}

const report = {
  label: options.label,
  threshold,
  movePx: Number(options.move),
  notExercised: [
    "Signed-in panel, a real gateway transcript, and a host-backed call picture or output file. The script does not ask for or type a credential.",
    "WebKit does not emulate throughput. Chromium does, with the cache disabled.",
  ],
  targets: results,
}
writeFileSync(join(dir, "report.json"), JSON.stringify(report, null, 2))
writeFileSync(
  join(dir, "report.md"),
  markdownReport(options.label, results, threshold, Number(options.move)),
)
process.stdout.write(
  JSON.stringify(
    {
      label: options.label,
      dir,
      exit: exitStatus(results, threshold),
      targets: results.map((result) => ({
        name: result.name,
        width: result.width,
        engine: result.engine,
        unexpectedCls: result.unexpectedCls,
        shifts: result.shifts.length,
        moves: result.moves.length,
        missed: result.missed,
        error: result.error,
      })),
    },
    null,
    2,
  ) + "\n",
)
log(join(dir, "report.md"))
process.exit(exitStatus(results, threshold))
