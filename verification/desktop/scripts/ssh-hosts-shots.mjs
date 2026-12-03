#!/usr/bin/env node
import { existsSync, mkdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { attempt } from "./lib/cli.mjs"
import { openPage, withEngines } from "./lib/browser.mjs"
import { main } from "./lib/run.mjs"
import { openGateways } from "./lib/stress-shared.mjs"

const meta = {
  name: "ssh-hosts-shots",
  summary: "Settings › Gateways › SSH hosts: the mock's states, shot beside the mock",
  defaults: { engine: "chromium" },
  options: {
    mock: { type: "string" },
    only: { type: "string" },
  },
  help: `
Usage: node verification/desktop/scripts/ssh-hosts-shots.mjs --shots <dir> [--mock <dir>]

Shoots each state of fixtures/ssh-hosts/ at 1200×800: the real window's
Gateways tab over stand-ins for this Mac's gateway, the app's forwards and
\`nessa host\`. With --mock naming a folder of the mock's shots
(mock-<state>-dark.png), each is put beside its build shot.

  list busy refused empty`,
}

const page = "verification/desktop/fixtures/ssh-hosts/index.html"
const size = { width: 1200, height: 800 }
const states = {
  list: { rows: 6, hover: { alias: "build-box", action: "update" } },
  busy: {
    rows: 4,
    press: [
      ["update", "build-box"],
      ["add", "staging"],
      ["add", "pi"],
    ],
  },
  refused: { rows: 2 },
  empty: { rows: 0 },
}

async function appShot(browser, url, name, state, path) {
  const opened = await openPage(browser, {
    url: `${new URL(page, url).href}?state=${name}`,
    width: size.width,
    height: size.height,
    dsf: 2,
  })
  try {
    const p = opened.page
    await openGateways(p)
    if (state.rows > 0)
      await p.waitForFunction(
        (count) => document.querySelectorAll("[data-ssh-host]").length === count,
        state.rows,
      )
    else await p.getByText("No hosts in your ~/.ssh/config").waitFor()
    await p.waitForFunction(
      () =>
        !Array.from(document.querySelectorAll("[data-ssh-host]")).some((row) =>
          /Connecting…/.test(row.textContent ?? ""),
        ) || location.search.includes("refused"),
    )
    for (const [button, alias] of state.press ?? [])
      await p.evaluate(([b, a]) => window.__sshHosts.press(b, a), [button, alias])
    if (state.press)
      await p.locator('[data-ssh-host="pi"]', { hasText: "Could not add" }).waitFor()
    if (state.hover) {
      await p
        .locator(
          `[data-ssh-host="${state.hover.alias}"] [data-ssh-host-action="${state.hover.action}"]`,
        )
        .hover()
      await p.getByRole("tooltip").waitFor()
    }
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
        const mocked = options.mock && join(options.mock, `mock-${name}-dark.png`)
        if (mocked && existsSync(mocked))
          await beside(browser, mocked, app, join(shots, `beside-${name}.png`))
        return { shot: app }
      })
  })
})
