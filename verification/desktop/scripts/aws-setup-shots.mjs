#!/usr/bin/env node
import { existsSync, mkdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { attempt } from "./lib/cli.mjs"
import { openPage, withEngines } from "./lib/browser.mjs"
import { main } from "./lib/run.mjs"
import { css, names } from "./lib/selectors.mjs"
import { openPlace } from "./lib/stress-conversation.mjs"

const meta = {
  name: "aws-setup-shots",
  summary: "Devices › Add a cloud › AWS: each page of the setup, shot beside the mock",
  defaults: { engine: "chromium" },
  options: {
    mock: { type: "string" },
    only: { type: "string" },
  },
  help: `
Usage: node verification/desktop/scripts/aws-setup-shots.mjs --shots <dir> [--mock <dir>]

Shoots each state of fixtures/aws-setup/ at 1280×860: the real window's
Devices view over a stand-in for the gateway's AWS setup. With --mock naming
a folder of the mock's shots (mock-<state>.png), each is put beside its
build shot.

  cloud profiles looking foreign create refused review working verifying
  ready update review-update undone removable not-serving`,
}

const fixture = "verification/desktop/fixtures/aws-setup/index.html"
const size = { width: 1280, height: 860 }
const states = {
  cloud: { state: "profiles", stop: "add-cloud" },
  profiles: { page: "profiles" },
  looking: { page: "looking" },
  foreign: { page: "foreign" },
  create: {
    page: "create",
    fill: { "gateway-address": "team.example.com", "admin-email": "sam@example.com" },
  },
  refused: { page: "create" },
  review: { page: "review" },
  working: { page: "working" },
  verifying: { page: "working" },
  ready: { page: "ready", address: true },
  update: { page: "update" },
  "review-update": { page: "review" },
  undone: { page: "undone" },
  removable: { page: "removable" },
  "not-serving": { page: "not-serving" },
}

async function appShot(browser, url, name, state, path) {
  const opened = await openPage(browser, {
    url: `${new URL(fixture, url).href}?state=${state.state ?? name}`,
    width: size.width,
    height: size.height,
    dsf: 2,
  })
  try {
    const p = opened.page
    await openPlace(p, names.devicesPlace)
    await p.locator(css.devicesAddAction).click()
    await p.locator('[data-devices-add="cloud"]').click()
    await p.locator('[data-devices-add-cloud="aws"]').waitFor()
    if (state.stop !== "add-cloud") {
      await p.locator('[data-devices-add-cloud="aws"]').click()
      await p
        .locator(`[data-devices-page="add-aws"][data-aws-page="${state.page}"]`)
        .waitFor()
      if (state.page === "profiles")
        await p.locator("[data-aws-profile]").first().waitFor()
      for (const [field, value] of Object.entries(state.fill ?? {}))
        await p.locator(`[data-aws-field="${field}"]`).fill(value)
      await p.locator('[data-devices-page="add-aws"]').evaluate((page) => {
        document.activeElement?.blur()
        for (let each = page; each; each = each.parentElement) each.scrollTop = 0
      })
      if (state.address)
        await p.locator("[data-aws-address]", { hasText: "team.example.com" }).waitFor()
    }
    await p.mouse.move(4, 4)
    await p.waitForTimeout(500)
    await p.screenshot({ path })
  } finally {
    await opened.close()
  }
}

async function beside(browser, left, right, path) {
  const context = await browser.newContext({
    viewport: { width: size.width * 2 + 24, height: size.height + 40 },
    deviceScaleFactor: 1,
  })
  try {
    const p = await context.newPage()
    const img = (file) => `data:image/png;base64,${readFileSync(file).toString("base64")}`
    await p.setContent(`<body style="margin:0;background:#222;color:#ddd;font:14px system-ui">
      <div style="display:flex;gap:24px"><figure style="margin:0"><figcaption style="height:40px;line-height:40px">Mock</figcaption><img width="${size.width}" src="${img(left)}"></figure>
      <figure style="margin:0"><figcaption style="height:40px;line-height:40px">Build</figcaption><img width="${size.width}" src="${img(right)}"></figure></div></body>`)
    await p.screenshot({ path, fullPage: true })
  } finally {
    await context.close()
  }
}

await main(meta, async ({ options, rep, url }) => {
  const shots = options.shots
  if (!shots) throw new Error("--shots <dir> is required")
  mkdirSync(shots, { recursive: true })
  const only = options.only?.split(",")
  await withEngines(options, rep, async (engine, browser) => {
    for (const [name, state] of Object.entries(states).filter(
      ([each]) => !only || only.includes(each),
    ))
      await attempt(rep, { engine, name }, async () => {
        const app = join(shots, `${name}.png`)
        await appShot(browser, url, name, state, app)
        const mocked = options.mock && join(options.mock, `mock-${name}.png`)
        if (mocked && existsSync(mocked))
          await beside(browser, mocked, app, join(shots, `beside-${name}.png`))
        return { shot: app }
      })
  })
})
