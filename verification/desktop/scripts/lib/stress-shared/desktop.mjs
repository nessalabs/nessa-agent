import { CODE_LINES } from "../../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { log } from "../cli.mjs"
import { join } from "node:path"
import { css, selectorFor } from "../selectors.mjs"
import { waitFor } from "../gateway-stack.mjs"
import { randomUUID } from "node:crypto"
import { INSTANCE, dock, fold } from "../stress-shared.mjs"

export const LIGHTS_END = 76

export async function sidebarParks(page, failures, open) {
  const read = () =>
    page.evaluate((selector) => {
      const aside = document.querySelector(selector)
      if (!aside) return null
      return {
        hidden: aside.getAttribute("aria-hidden") === "true",
        inert: aside.hasAttribute("inert"),
        parked: aside.hasAttribute("data-parked"),
        skipped: getComputedStyle(aside).contentVisibility === "hidden",
        visible: getComputedStyle(aside).visibility === "visible",
      }
    }, css.sidebar)
  if (open) {
    const now = await read()
    if (!now || now.hidden || now.inert || now.parked || now.skipped || !now.visible)
      failures.push(`the opened sidebar is not reachable: ${JSON.stringify(now)}`)
    return
  }

  let folding = await read()
  if (!(await waitFor(async () => (folding = await read())?.hidden === true, 1_000)))
    failures.push(
      `the folding sidebar is not hidden from assistive tech: ${JSON.stringify(folding)}`,
    )
  else if (folding.inert || folding.parked)
    failures.push(
      `the sidebar parked on the fold's key, not after its slide: ${JSON.stringify(folding)}`,
    )
  if (
    await page.evaluate(
      (selector) => document.querySelector(selector)?.contains(document.activeElement),
      css.sidebar,
    )
  )
    failures.push("focus stayed inside the folding sidebar")
  const parked = async () => {
    const now = await read()
    return Boolean(now?.inert && now.parked && now.skipped && !now.visible)
  }
  if (!(await waitFor(parked, 5_000)))
    failures.push(`the folded sidebar never parked: ${JSON.stringify(await read())}`)
}

export async function returnToLatest(run, failures) {
  const jump = run.page
    .locator(css.focusedPane)
    .getByRole("button", { name: "Jump to Latest" })
  if (!(await jump.isVisible().catch(() => false))) return
  await jump.click()
  const landed = await waitFor(
    () =>
      run.page
        .locator(css.focusedPane)
        .locator(css.transcript)
        .first()
        .evaluate(
          (element) =>
            element.scrollHeight - element.scrollTop - element.clientHeight < 2,
        )
        .catch(() => false),
    15_000,
  )
  if (!landed)
    failures.push("Jump to Latest did not bring the chat back to its newest turn")
}

export function titlebarStart(page) {
  return page.evaluate(
    ({ frame, control }) => {
      const length = (inside, token) => {
        const probe = document.createElement("div")
        probe.style.cssText = `position:absolute;visibility:hidden;width:var(${token})`
        inside.append(probe)
        const width = probe.getBoundingClientRect().width
        probe.remove()
        return width
      }
      return {
        inset: length(document.querySelector(frame), "--desktop-window-controls-inset"),
        control: document.querySelector(control)?.getBoundingClientRect().left ?? NaN,
      }
    },
    { frame: css.workspaceWindow, control: `${css.titlebar} button` },
  )
}

export async function liveShot(run, transcript, name) {
  const box = await transcript.boundingBox({ timeout: 1_000 }).catch(() => null)
  if (!box) return
  await run.page
    .screenshot({
      path: join(run.evidence, `trace-${run.engine ?? "window"}-${name}.png`),
      clip: box,
      timeout: 4_000,
    })
    .catch((error) => log(`trace ${name} screenshot: ${error.message.split("\n")[0]}`))
}

export async function terminalsBuilt(run, failures) {
  try {
    await run.client.terminals.list()
    return true
  } catch (error) {
    failures.push(
      `the gateway has no terminals (${error.code ?? error.message}; it logged ${JSON.stringify(terminalLog(run))}): build it with eval "$(scripts/terminal/ghostty.sh)" && cargo build -p nessa-terminal-helper --features engine && cargo build -p nessa-server --features nessa-server/terminals`,
    )
    return false
  }
}

export function terminalLog(run) {
  return run.stack.gateway
    .log()
    .split("\n")
    .filter((line) => /terminal|pty/i.test(line))
    .slice(-4)
}

export async function gridRows(grid) {
  return grid
    .locator('[data-slot="terminal-row"]')
    .evaluateAll((rows) => rows.map((row) => row.textContent ?? ""))
    .catch(() => [])
}

export async function showMainAgain(run, failures) {
  const row = run.page.locator(selectorFor.sessionListRowFor(run.main.id))
  await row.click({ timeout: 10_000 }).catch(() => {})
  const shown = await dock(run.page)
    .locator("textarea")
    .waitFor({ timeout: 10_000 })
    .then(
      () => true,
      () => false,
    )
  if (!shown) failures.push("the main conversation did not show again after the terminal")
}

export function chatTabs(page) {
  return page.evaluate(
    ({ pane, paneHeader }) =>
      [...document.querySelectorAll('[role="tablist"], [role="tab"]')].filter(
        (tab) =>
          tab.getClientRects().length > 0 &&
          !tab.closest("[inert], #workspace-panel") &&
          (!tab.closest(pane) || tab.closest(paneHeader)),
      ).length,
    { pane: css.pane, paneHeader: css.paneHeader },
  )
}

export async function noHistoryButtons(page, failures, where) {
  const titlebar = page.locator(".workspace-titlebar, .settings-titlebar")
  if (!(await titlebar.count())) {
    failures.push(`${where} has no titlebar to look at`)
    return
  }
  const named = await titlebar.evaluateAll((bars) =>
    bars.flatMap((bar) =>
      [...bar.querySelectorAll("button")]
        .map((button) => button.getAttribute("aria-label") ?? "")
        .filter((label) => /^Go (Back|Forward)\b/.test(label)),
    ),
  )
  if (named.length) failures.push(`${where}'s titlebar shows ${JSON.stringify(named)}`)
}

export function fencedCode() {
  const fences = []
  let open = null
  for (const line of CODE_LINES) {
    if (line.startsWith("```")) {
      if (open === null) open = { language: line.slice(3), lines: [] }
      else {
        if (open.language !== "mermaid") fences.push(open.lines.join("\n"))
        open = null
      }
    } else if (open !== null) open.lines.push(line)
  }
  return fences
}

export async function codeBlocksShowTheirCode(message, failures) {
  const want = fencedCode()
  const read = () =>
    message.evaluate((element) =>
      [...element.querySelectorAll('[data-slot="code-block"]')].map((block) => ({
        text: [...block.querySelectorAll("*")]
          .map((each) => each.shadowRoot?.textContent ?? "")
          .join(""),
        height: block.getBoundingClientRect().height,
      })),
    )
  const shows = (blocks) =>
    blocks.length === want.length &&
    blocks.every(
      (block, index) =>
        block.height > 0 &&
        want[index].split("\n").every((line) => block.text.includes(line)),
    )
  if (await waitFor(async () => shows(await read()), 20_000)) return
  const blocks = await read()
  if (blocks.length !== want.length)
    failures.push(`the answer has ${blocks.length} code blocks, not ${want.length}`)
  for (const [index, block] of blocks.entries()) {
    const missing = (want[index] ?? "")
      .split("\n")
      .filter((line) => !block.text.includes(line))
    if (missing.length > 0 || block.height <= 0)
      failures.push(
        `code block ${index + 1} does not show its code (${Math.round(block.height)} px high, missing ${JSON.stringify(missing)})`,
      )
  }
}

export function stackConfigPath(run) {
  return join(run.stack.gateway.directory, "ci", "instances", INSTANCE, "config.json")
}

export async function openWhereItRuns(page, project) {
  await page
    .locator(`${css.sidebar} nav`)
    .getByText(project.name, { exact: true })
    .first()
    .hover({ timeout: 60_000 })
  await page
    .locator(`${css.channelSettingsOpen}[data-channel-settings-open="${project.id}"]`)
    .click({ timeout: 10_000 })
  const sheet = page.locator(css.channelSettingsDialog)
  await sheet.locator('[data-channel-settings-tab="where"]').click({ timeout: 10_000 })
  await sheet.locator('[data-channel-place="here"]').waitFor({ timeout: 10_000 })
  return sheet
}

export async function approveBoatHandOff(page, boat, act, ms = 30_000) {
  await page.evaluate((base) => {
    window.__boatHanded = null
    window.__boatClick ??= HTMLAnchorElement.prototype.click
    const click = window.__boatClick
    HTMLAnchorElement.prototype.click = function () {
      if (this.href.startsWith(base)) window.__boatHanded = this.href
      else click.call(this)
    }
  }, boat.base)
  try {
    await act()
    let url = null
    await waitFor(async () => (url = await page.evaluate(() => window.__boatHanded)), ms)
    if (!url) return null
    const browser = await page.context().newPage()
    try {
      await browser.goto(url, { waitUntil: "domcontentloaded", timeout: 60_000 })
      return await browser.locator("h1").textContent({ timeout: 30_000 })
    } finally {
      await browser.close().catch(() => {})
    }
  } finally {
    await page
      .evaluate(() => {
        HTMLAnchorElement.prototype.click = window.__boatClick
      })
      .catch(() => {})
  }
}

export async function switchPlace(
  run,
  project,
  to,
  failures,
  { working, shot = async () => {} } = {},
) {
  const page = run.page
  const sheet = await openWhereItRuns(page, project)
  try {
    const confirm = page.locator("[data-place-confirm]")
    let boatSaid = null
    const pick = async () => {
      await sheet.locator(`[data-channel-place="${to}"]`).click({ timeout: 10_000 })
      if (working) {
        if (
          !(await confirm.waitFor({ timeout: 15_000 }).then(
            () => true,
            () => false,
          ))
        ) {
          failures.push(`switching to ${to} with sessions working asked nothing`)
          return
        }
        const said = fold(await confirm.innerText())
        if (!working.test(said))
          failures.push(`the switch dialog says ${JSON.stringify(said)}`)
        await shot("confirm")
        await confirm.locator('[data-place-action="confirm"]').click({ timeout: 10_000 })
      }
    }
    if (to === "cloud" && run.stack.boat) {
      boatSaid = await approveBoatHandOff(page, run.stack.boat, pick, 15_000)
      if (boatSaid !== null && boatSaid !== "Nessa is connected to Boat")
        failures.push(`Boat's page during the switch says ${JSON.stringify(boatSaid)}`)
    } else await pick()
    if (failures.length) return { boatSaid }
    if (!working && (await confirm.count()) > 0)
      failures.push(`switching to ${to} asked though nothing works elsewhere`)
    const where = sheet.locator(".channel-settings-rows[data-channel-where]")
    const note = sheet.locator("[data-channel-place-note]")

    if (to === "cloud" && (await note.count()) > 0) await shot("switching")
    const settled = await waitFor(
      async () =>
        (await where.getAttribute("data-channel-where")) === to &&
        (await where.getAttribute("data-channel-place-phase")) === "settled",
      240_000,
    )
    if (!settled)
      failures.push(
        `switching to ${to} did not settle: ${await where.getAttribute("data-channel-where")} ${await where.getAttribute("data-channel-place-phase")}: ${fold(await note.innerText().catch(() => ""))}`,
      )
    else await shot(`on-${to}`)
    return { boatSaid }
  } finally {
    await page.keyboard.press("Escape")
    await sheet.waitFor({ state: "detached", timeout: 10_000 }).catch(() => {})
  }
}

export async function connectBox(url, credential) {
  const { register } = await import("tsx/esm/api")
  register()
  const { NessaClient } = await import("@nessa/client")
  return NessaClient.connect({
    stage: "ci",
    url,
    role: "surface",
    surface: { kind: "panel", instance: `cloudbox-${randomUUID()}` },
    client: { id: "nessa-stress-cloudbox", version: "0.1.0", platform: "node" },
    profile: "product",
    auth: { credential },
  })
}
