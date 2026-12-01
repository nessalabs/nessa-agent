#!/usr/bin/env node
import { mkdirSync, existsSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { attempt } from "./lib/cli.mjs"
import { openPage, withEngines } from "./lib/browser.mjs"
import { main } from "./lib/run.mjs"
import { selectorFor } from "./lib/selectors.mjs"

const meta = {
  name: "chat-details-shots",
  summary: "chat details card and focus views: the mock's states, shot beside the mock",
  defaults: { engine: "chromium" },
  options: {
    mock: { type: "string" },
    themes: { type: "string" },
    only: { type: "string" },
  },
  help: `
Usage: node verification/desktop/scripts/chat-details-shots.mjs --shots <dir> [--mock <dir>] [--themes dark,light]

Shoots each of the mock's states (fixtures/chat-details/) at 1440×900 and
1000×600. With --mock naming the mock's folder (wide.html, narrow.html), the
mock's own shot of each state is taken too, and the two are put side by side.

  closed waiting empty long open decisions outputs outputs-menu outputs-chat`,
}

const page = "verification/desktop/fixtures/chat-details/index.html"
const sizes = { wide: { width: 1440, height: 900 }, narrow: { width: 1000, height: 600 } }
const states = {
  closed: { chat: "full", mock: ["closed", "full"] },
  open: { chat: "full", card: true, mock: ["open", "full"] },
  waiting: { chat: "waiting", card: true, mock: ["open", "waiting"] },
  empty: { chat: "empty", card: true, mock: ["open", "empty"] },
  long: { chat: "long", card: true, mock: ["open", "long"] },
  decisions: {
    chat: "full",
    view: "decisions",
    mock: ["closed", "full", "decisions", false],
  },
  outputs: { chat: "long", view: "outputs", mock: ["closed", "long", "outputs", false] },
  "outputs-menu": {
    chat: "long",
    view: "outputs",
    file: "benchmarks.html",
    menu: true,
    mock: ["closed", "long", "outputs", false],
  },
  "outputs-chat": {
    chat: "long",
    view: "outputs",
    sideChat: true,
    mock: ["closed", "long", "outputs", true],
  },
}

async function appShot(browser, url, state, size, theme, path) {
  const opened = await openPage(browser, {
    url: `${new URL(page, url).href}?theme=${theme}`,
    width: size.width,
    height: size.height,
    dsf: 1,
    readySelector: "[data-pane-key]",
  })
  try {
    const p = opened.page
    const { chats } = await p.evaluate(() => window.__chatDetails)
    const id = chats[state.chat]
    await p.locator(selectorFor.sessionListRowFor(id)).click()
    const pane = p.locator("[data-pane-key][data-pane-focused]")
    await pane
      .locator(".workspace-pane-title")
      .filter({ hasNotText: "" })
      .first()
      .waitFor()
    await p.waitForTimeout(400)
    if (state.card || state.view) {
      await pane.locator("[data-chat-context-button]").click()
      await p.locator('[data-chat-details-card][data-state="open"]').waitFor()
      await p.waitForTimeout(400)
    }
    if (state.view === "decisions") {
      await p.locator('[data-chat-context-open="decisions"]').click()
      await p.locator("[data-decisions-dialog]").waitFor()
    }
    if (state.view === "outputs") {
      await p.locator('[data-chat-context-open="outputs"]').click()
      await p.locator("[data-outputs-view]").waitFor()
    }
    if (state.file) {
      const view = p.locator("[data-outputs-view]")
      const row = view.getByRole("treeitem", { name: state.file })
      if (!(await row.isVisible()))
        await view.getByRole("treeitem", { name: "data" }).click()
      await row.click()
      await p.locator('[data-outputs-view][data-file-kind="html"]').waitFor()
    }
    if (state.menu) {
      await p.locator('[data-slot="focus-view-menu-trigger"]').click()
      await p.locator("[data-output-action]").first().waitFor()
      await p.waitForTimeout(300)
    }
    if (state.sideChat) {
      await p.getByRole("button", { name: "Show chat" }).click()
      await p.locator("[data-chat-views-side]").waitFor()
    }
    await p.waitForTimeout(800)
    await p.screenshot({ path })
  } finally {
    await opened.close()
  }
}

async function mockShot(browser, mock, state, which, size, path) {
  const context = await browser.newContext({ viewport: size, deviceScaleFactor: 1 })
  try {
    const p = await context.newPage()
    await p.goto(`file://${join(mock, `${which}.html`)}`)
    await p.waitForTimeout(1500)
    const [st, variant, view, chat] = state.mock
    await p.evaluate((message) => window.postMessage(message, "*"), {
      cd: "state",
      state: st,
      variant,
      view,
      chat,
      instant: true,
    })
    await p.waitForTimeout(1200)
    if (state.file) {
      const row = p.locator(".cd-node", { hasText: state.file })
      if (!(await row.isVisible())) await p.locator('.cd-dir[data-dir="data"]').click()
      await row.click()
      await p.waitForTimeout(300)
    }
    if (state.menu) {
      await p.locator(".cd-more").click()
      await p.waitForTimeout(300)
    }
    await p.screenshot({ path })
  } finally {
    await context.close()
  }
}

async function beside(browser, left, right, path, size) {
  const context = await browser.newContext({
    viewport: { width: size.width * 2 + 24, height: size.height + 40 },
    deviceScaleFactor: 1,
  })
  try {
    const p = await context.newPage()
    const img = (file) => `data:image/png;base64,${readFileSync(file).toString("base64")}`
    await p.setContent(`<body style="margin:0;background:#222;color:#ddd;font:14px system-ui">
      <div style="display:flex;gap:24px"><figure style="margin:0"><figcaption style="height:40px;line-height:40px">Mock</figcaption><img src="${img(left)}"></figure>
      <figure style="margin:0"><figcaption style="height:40px;line-height:40px">Build</figcaption><img src="${img(right)}"></figure></div></body>`)
    await p.screenshot({ path, fullPage: true })
  } finally {
    await context.close()
  }
}

await main(meta, async ({ options, rep, url }) => {
  const shots = options.shots
  if (!shots) throw new Error("--shots <dir> is required")
  mkdirSync(shots, { recursive: true })
  const themes = (options.themes ?? "dark,light").split(",")
  await withEngines(options, rep, async (engine, browser) => {
    const only = options.only?.split(",")
    for (const [name, state] of Object.entries(states).filter(
      ([name]) => !only || only.includes(name),
    ))
      for (const [which, size] of Object.entries(sizes))
        for (const theme of themes)
          await attempt(rep, { engine, name: `${name}-${which}-${theme}` }, async () => {
            const app = join(shots, `${name}-${which}-${theme}.png`)
            await appShot(browser, url, state, size, theme, app)
            if (
              options.mock &&
              theme === "dark" &&
              existsSync(join(options.mock, `${which}.html`))
            ) {
              const mocked = join(shots, `mock-${name}-${which}.png`)
              await mockShot(browser, options.mock, state, which, size, mocked)
              await beside(
                browser,
                mocked,
                app,
                join(shots, `beside-${name}-${which}.png`),
                size,
              )
            }
            return { shot: app }
          })
  })
})
