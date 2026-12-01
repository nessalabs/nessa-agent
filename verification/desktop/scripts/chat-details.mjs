#!/usr/bin/env node
import { mkdirSync } from "node:fs"
import { join } from "node:path"
import { attempt } from "./lib/cli.mjs"
import { openPage, withEngines } from "./lib/browser.mjs"
import { main } from "./lib/run.mjs"
import { selectorFor } from "./lib/selectors.mjs"

const meta = {
  name: "chat-details",
  summary:
    "chat details card and the Outputs view: placed, focused, tabs and previews by number",
  defaults: { engine: "chromium,webkit" },
  options: { only: { type: "string" }, shots: { type: "string" } },
  help: `
Usage: node verification/desktop/scripts/chat-details.mjs [options]

Checks, per engine, at 1440×900 and 1000×600 (fixtures/chat-details/):
  card     the card opens under the pane's header and ends at least 12px
           above the composer, inside its pane; Escape closes it and focus
           is back on its button
  outputs  View all opens Outputs on the newest file: its tab is the one
           selected and its Markdown is drawn; a picture picked in the tree
           opens a second tab, in front, decoded at 640 × 400; Delete on that
           tab closes it and puts the first back in front; Save… is a focusable button;
           focus stays in the view, which is inside the window; the card
           has left the page and ⌥⌘I opens no card while the view is open
  menu     the ⋯ menu on an HTML file lists Open in new window, Pin to
           sidebar, Install as app (Beta), Refresh and Delete in that order;
           Pin puts the file under Agents and the menu then offers Unpin;
           the pinned row opens Outputs on that file; Refresh keeps it open;
           Open in new window opens output.html, which draws the file;
           Install as app builds a page the gateway accepts (no error
           notice; the host's confirm is desktop-only); Delete asks first,
           then the file leaves the tree and its pin leaves the sidebar
  chat     Show chat puts the chat beside Outputs without overlap and both
           inside the window; Hide chat takes it away; Escape closes Outputs
  console  no console.error / pageerror`,
}

const page = "verification/desktop/fixtures/chat-details/index.html"
const sizes = [
  { width: 1440, height: 900 },
  { width: 1000, height: 600 },
]

const within = (inner, outer, slack = 0.5) =>
  inner.left >= outer.left - slack &&
  inner.top >= outer.top - slack &&
  inner.right <= outer.right + slack &&
  inner.bottom <= outer.bottom + slack

async function opened(browser, url, size, chat) {
  const handle = await openPage(browser, {
    url: new URL(page, url).href,
    width: size.width,
    height: size.height,
    readySelector: "[data-pane-key]",
  })
  const p = handle.page
  const { chats } = await p.evaluate(() => window.__chatDetails)
  await p.locator(selectorFor.sessionListRowFor(chats[chat])).click()
  await p
    .locator("[data-pane-key][data-pane-focused] [data-chat-context-button]")
    .waitFor()
  return handle
}

const box = (locator) =>
  locator.evaluate((element) => element.getBoundingClientRect().toJSON())

const checks = {
  async card(p, failures) {
    const pane = p.locator("[data-pane-key][data-pane-focused]")
    const button = pane.locator("[data-chat-context-button]")
    await button.click()
    const card = pane.locator('[data-chat-details-card][data-state="open"]')
    await card.waitFor()
    await p.waitForTimeout(300)
    const [cardBox, header, composer, paneBox] = await Promise.all([
      box(card),
      box(pane.locator(".workspace-pane-header")),
      box(pane.locator(".workspace-dock")),
      box(pane),
    ])
    if (cardBox.top < header.bottom - 0.5)
      failures.push(`card top ${cardBox.top} is above the header's foot ${header.bottom}`)
    if (cardBox.bottom > composer.top - 12 + 0.5)
      failures.push(
        `card ends at ${cardBox.bottom}, less than 12px above the composer at ${composer.top}`,
      )
    if (!within(cardBox, paneBox)) failures.push("the card runs out of its pane")
    if ((await button.getAttribute("aria-expanded")) !== "true")
      failures.push("the button does not say the card is open")
    await p.keyboard.press("Escape")
    await p.locator("[data-chat-details-card]").waitFor({ state: "detached" })
    if (!(await button.evaluate((element) => element === document.activeElement)))
      failures.push("focus is not back on the button after Escape")
    return { card: cardBox, composerTop: composer.top }
  },

  async outputs(p, failures) {
    const pane = p.locator("[data-pane-key][data-pane-focused]")
    await pane.locator("[data-chat-context-button]").click()
    await p.locator('[data-chat-context-open="outputs"]').click()
    const view = p.locator("[data-outputs-view]")
    await view.waitFor()
    const selected = view.getByRole("tab", { selected: true })
    await selected.waitFor()
    const first = (await selected.textContent())?.trim()
    if (first !== "pane-layout-plan.md")
      failures.push(`View all opened ${JSON.stringify(first)}, not the newest file`)
    const heading = view.getByRole("heading", { name: "Pane layout plan" })
    if (
      !(await heading.waitFor({ timeout: 10_000 }).then(
        () => true,
        () => false,
      ))
    )
      failures.push("the Markdown preview did not draw its heading")
    await view.getByRole("treeitem").filter({ hasText: "drop-target" }).first().click()
    const second = (await view.getByRole("tab", { selected: true }).textContent())?.trim()
    if (second !== "drop-target.png")
      failures.push(`picking a picture left ${second} in front`)
    if ((await view.getByRole("tab").count()) !== 2)
      failures.push("picking a picture did not open a second tab")
    const picture = await p
      .waitForFunction(
        () => {
          const image = document.querySelector("[data-outputs-view] img")
          return image && image.complete && image.naturalWidth > 0
            ? { width: image.naturalWidth, height: image.naturalHeight }
            : null
        },
        null,
        { timeout: 10_000 },
      )
      .then(
        (handle) => handle.jsonValue(),
        () => null,
      )
    if (!picture || picture.width !== 640 || picture.height !== 400)
      failures.push(`the picture decoded at ${JSON.stringify(picture)}, not 640 × 400`)
    await view.getByRole("tab", { selected: true }).focus()
    await p.keyboard.press("Delete")
    await view.getByRole("tab").nth(1).waitFor({ state: "detached" })
    const back = (await view.getByRole("tab", { selected: true }).textContent())?.trim()
    if (back !== "pane-layout-plan.md")
      failures.push(`closing the tab put ${back} in front`)
    if (
      !(await heading.waitFor({ timeout: 10_000 }).then(
        () => true,
        () => false,
      ))
    )
      failures.push("the Markdown preview did not come back with its tab")
    const save = view.locator("[data-output-save]")
    await save.focus()
    const focused = await p
      .waitForFunction(
        () =>
          document.activeElement?.matches("[data-outputs-view] [data-output-save]") ??
          false,
        null,
        { timeout: 5_000 },
      )
      .then(
        () => true,
        () => false,
      )
    if (!focused) failures.push("Save… cannot take focus")
    if (!(await view.evaluate((element) => element.contains(document.activeElement))))
      failures.push("focus left the view")
    const viewBox = await box(view)
    const viewport = p.viewportSize()
    if (
      !within(viewBox, {
        left: 0,
        top: 0,
        right: viewport.width,
        bottom: viewport.height,
      })
    )
      failures.push(`the view runs out of the window: ${JSON.stringify(viewBox)}`)
    if (
      !(await p
        .locator("[data-chat-details-card]")
        .waitFor({ state: "detached", timeout: 2_000 })
        .then(
          () => true,
          () => false,
        ))
    )
      failures.push("the card stayed in the page after Outputs opened")
    await p.keyboard.press("Meta+Alt+KeyI")
    await p.waitForTimeout(300)
    if (await p.locator("[data-chat-details-card]").count())
      failures.push("⌥⌘I opened a card while Outputs was open")
    return { first, second, picture, view: viewBox }
  },

  async menu(p, failures, shot) {
    const name = "benchmarks.html"
    const pane = p.locator("[data-pane-key][data-pane-focused]")
    const view = p.locator("[data-outputs-view]")
    const openOutputs = async () => {
      await pane.locator("[data-chat-context-button]").click()
      await p.locator('[data-chat-context-open="outputs"]').click()
      await view.waitFor()
    }
    const pick = async () => {
      const row = view.getByRole("treeitem", { name })
      if (!(await row.isVisible()))
        await view.getByRole("treeitem", { name: "data" }).click()
      await row.click()
      await p.locator('[data-outputs-view][data-file-kind="html"]').waitFor()
    }
    const menu = async () => {
      await p.locator('[data-slot="focus-view-menu-trigger"]').click()
      await p.locator("[data-output-action]").first().waitFor()
    }
    const choose = async (action) => {
      await menu()
      await p.locator(`[data-output-action="${action}"]`).click()
    }
    const listed = () =>
      p
        .locator("[data-output-action]")
        .evaluateAll((items) =>
          items.map((item) => item.getAttribute("data-output-action")),
        )
    await openOutputs()
    await pick()

    await menu()
    const actions = await listed()
    const expected = ["openWindow", "pin", "installApp", "refresh", "delete"]
    if (JSON.stringify(actions) !== JSON.stringify(expected))
      failures.push(`the menu lists ${JSON.stringify(actions)}`)
    const beta = await p
      .locator('[data-output-action="installApp"] .outputs-menu-tag')
      .textContent()
    if (beta?.trim() !== "Beta") failures.push("Install as app has no Beta tag")
    await p.locator('[data-output-action="pin"]').click()

    const pinned = p.locator("[data-pinned-output]", { hasText: name })
    if (
      !(await pinned.waitFor({ timeout: 5_000 }).then(
        () => true,
        () => false,
      ))
    )
      failures.push("Pin to sidebar put no row under Agents")
    await menu()
    const unpin = (await p.locator('[data-output-action="pin"]').textContent())?.trim()
    if (unpin !== "Unpin from sidebar")
      failures.push(`a pinned file's menu says ${unpin}`)
    await p.keyboard.press("Escape")
    await p.locator("[data-output-action]").first().waitFor({ state: "detached" })
    if (!(await view.evaluate((node) => node.contains(document.activeElement))))
      failures.push("closing the menu left focus outside Outputs")

    for (let press = 0; press < 3 && (await view.count()) > 0; press += 1) {
      await p.keyboard.press("Escape")
      await view.waitFor({ state: "detached", timeout: 1_000 }).catch(() => {})
    }
    await view.waitFor({ state: "detached" })
    await shot(p, "pinned")
    await pinned.click()
    await view.waitFor()
    const front = (await view.getByRole("tab", { selected: true }).textContent())?.trim()
    if (front !== name) failures.push(`the pinned row opened ${front}`)

    await choose("refresh")
    await p.waitForTimeout(300)
    if ((await view.getByRole("tab", { selected: true }).textContent())?.trim() !== name)
      failures.push("Refresh lost the open file")

    const popup = p.context().waitForEvent("page", { timeout: 10_000 })
    await choose("openWindow")
    const opened = await popup.then(
      (page) => page,
      () => null,
    )
    if (!opened) failures.push("Open in new window opened no window")
    else {
      if (!new URL(opened.url()).pathname.endsWith("/output.html"))
        failures.push(`Open in new window opened ${opened.url()}`)
      const shown = await opened
        .locator('[data-output-window="shown"]')
        .waitFor({ timeout: 10_000 })
        .then(
          () => true,
          () => false,
        )
      if (!shown) failures.push("the new window did not draw the file")
      else {
        await opened.waitForTimeout(1500)
        await shot(opened, "window")
      }
      await opened.close()
    }

    await choose("installApp")
    await p.waitForTimeout(800)
    if (await p.locator("[data-output-notice]").count())
      failures.push(
        `Install as app answered: ${await p.locator("[data-output-notice]").textContent()}`,
      )

    await choose("delete")
    const ask = p.locator("[data-delete-output]")
    await ask.waitFor()
    await shot(p, "delete-ask")
    await p.locator('[data-delete-output-action="confirm"]').click()
    if (
      !(await ask.waitFor({ state: "detached", timeout: 5_000 }).then(
        () => true,
        () => false,
      ))
    )
      failures.push("the delete dialog stayed open")
    if (
      !(await view
        .getByRole("treeitem", { name })
        .waitFor({ state: "detached", timeout: 5_000 })
        .then(
          () => true,
          () => false,
        ))
    )
      failures.push("the deleted file is still in the tree")
    if (
      !(await pinned.waitFor({ state: "detached", timeout: 5_000 }).then(
        () => true,
        () => false,
      ))
    )
      failures.push("the deleted file's pin is still in the sidebar")
    return { actions }
  },

  async chat(p, failures) {
    const pane = p.locator("[data-pane-key][data-pane-focused]")
    await pane.locator("[data-chat-context-button]").click()
    await p.locator('[data-chat-context-open="outputs"]').click()
    const view = p.locator("[data-outputs-view]")
    await view.waitFor()
    await p.getByRole("button", { name: "Show chat" }).click()
    const side = p.locator("[data-chat-views-side]")
    await side.waitFor()
    await p.waitForTimeout(400)
    const [viewBox, sideBox] = await Promise.all([
      box(view.locator('[data-slot="focus-view-surface"]').first()),
      box(view.locator('[data-slot="focus-view-side-chat"]').first()),
    ])
    const viewport = p.viewportSize()
    const window = { left: 0, top: 0, right: viewport.width, bottom: viewport.height }
    if (!within(sideBox, window))
      failures.push(`the chat runs out of the window: ${JSON.stringify(sideBox)}`)
    if (!within(viewBox, window))
      failures.push(`the view runs out of the window: ${JSON.stringify(viewBox)}`)
    if (sideBox.left < viewBox.right - 0.5 && sideBox.right > viewBox.left + 0.5)
      failures.push("the chat overlaps the view")
    await view.getByRole("button", { name: "Hide chat" }).first().click()
    await side.waitFor({ state: "detached" })
    await p.keyboard.press("Escape")
    if (
      !(await view.waitFor({ state: "detached", timeout: 5_000 }).then(
        () => true,
        () => false,
      ))
    )
      failures.push("Escape did not close Outputs")
    return { view: viewBox, chat: sideBox }
  },
}

const chatFor = { card: "full", outputs: "long", menu: "long", chat: "long" }

await main(meta, async ({ options, rep, url }) => {
  const only = options.only?.split(",")
  await withEngines(options, rep, async (engine, browser) => {
    for (const size of sizes)
      for (const [name, check] of Object.entries(checks)) {
        if (only && !only.includes(name)) continue
        await attempt(
          rep,
          { engine, name, size: `${size.width}x${size.height}` },
          async () => {
            const handle = await opened(browser, url, size, chatFor[name])
            try {
              const failures = []
              const shot = async (page, what) => {
                if (!options.shots) return
                mkdirSync(options.shots, { recursive: true })
                await page.screenshot({
                  path: join(
                    options.shots,
                    `${name}-${what}-${engine}-${size.width}x${size.height}.png`,
                  ),
                })
              }
              const detail = await check(handle.page, failures, shot)
              return { ...detail, failures }
            } finally {
              await handle.close()
            }
          },
        )
      }
  })
})
