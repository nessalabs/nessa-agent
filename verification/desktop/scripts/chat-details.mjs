#!/usr/bin/env node
import { attempt } from "./lib/cli.mjs"
import { openPage, withEngines } from "./lib/browser.mjs"
import { main } from "./lib/run.mjs"
import { selectorFor } from "./lib/selectors.mjs"

const meta = {
  name: "chat-details",
  summary:
    "chat details card and the Outputs view: placed, focused, tabs and previews by number",
  defaults: { engine: "chromium,webkit" },
  options: { only: { type: "string" } },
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

const chatFor = { card: "full", outputs: "long", chat: "long" }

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
              const detail = await check(handle.page, failures)
              return { ...detail, failures }
            } finally {
              await handle.close()
            }
          },
        )
      }
  })
})
