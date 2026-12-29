import assert from "node:assert/strict"
import type { Locator, Page } from "playwright"
import type { CheckContext } from "../src/index.ts"
import { asApp } from "./client.ts"
import { secondProject } from "./projects.ts"
import { PROJECT_TAB, openProject } from "./window/projects.ts"
import { everyProject } from "../src/client-steps.ts"
import { commandKey } from "../src/command-key.ts"

const RECENTS_ROW = ".issues-side .issues-side-row[data-space]"
const LONG_NAME = "Look into why the names of recent chats end so early"

interface Parts {
  readonly icon: string
  readonly label: string
  readonly close: string
}

const TAB: Parts = {
  icon: ".project-tab-icon",
  label: ".project-tab-label",
  close: ".project-tab-close",
}

const ROW: Parts = {
  icon: ".issues-side-slot > *",
  label: '[data-slot="sidebar-menu-item-label"]',
  close: ".issues-side-space-end .desktop-icon-button",
}

const PANEL_TAB = '.workspace-panel-tabs [data-slot="chat-tab"]'

const PANEL: Parts = {
  icon: '[role="tab"] svg',
  label: '[role="tab"] > span:last-child',
  close: '[data-slot="chat-tab-close"]',
}

async function openPanelTab(beside: Page): Promise<Page> {
  const page = await beside.context().newPage()
  await page.addInitScript(() =>
    window.localStorage.setItem("nessa.desktop.workspace-layout", "columns"),
  )
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(new URL("/desktop.html", beside.url()).href)
  await page.locator("[data-pane-key]").first().waitFor({ timeout: 15_000 })
  await page.keyboard.press(`${await commandKey(page)}+k`)
  await page.locator('[role="dialog"] input').fill("Widget hosts, every state")
  await page.keyboard.press("Enter")
  await page
    .locator("[data-sample-card]")
    .first()
    .getByRole("button", { name: "Open", exact: true })
    .click({ timeout: 15_000 })
  await page.locator(PANEL_TAB).waitFor({ timeout: 10_000 })
  await page.getByRole("button", { name: "Open Notes" }).first().click()
  await page.locator(PANEL_TAB).nth(1).waitFor({ timeout: 10_000 })
  await page.mouse.move(0, 0)
  return page
}

async function assertNameWholeAtRest(tab: Locator, parts: Parts) {
  const shown = await tab.evaluate((node, parts) => {
    const label = node.querySelector(parts.label)
    if (!label) throw new Error(`no ${parts.label} in the tab`)
    const style = getComputedStyle(label)
    const fade = /100% - ([\d.]+)px/.exec(style.maskImage)
    const words = document.createRange()
    words.selectNodeContents(label)
    const width = words.getBoundingClientRect().width
    return {
      selected: node.querySelector('[role="tab"]')?.getAttribute("aria-selected"),
      close: node.querySelector(parts.close)?.getBoundingClientRect().width ?? 0,
      width,
      room:
        label.getBoundingClientRect().right -
        words.getBoundingClientRect().left -
        Number(fade?.[1] ?? 0),
    }
  }, parts)
  assert.equal(shown.selected, "false", "the panel's first tab is still selected")
  assert.equal(shown.close, 0, "the panel's tab at rest keeps room for its close")
  assert.ok(
    shown.width <= shown.room,
    `the panel's tab at rest: its ${shown.width} wide name fades after ${shown.room}`,
  )
}

async function measure(tab: Locator, parts: Parts) {
  await tab.hover()
  return tab.evaluate((node, parts) => {
    const holder = node.closest('[data-slot="sidebar-menu-item-row"]') ?? node
    const find = (selector: string) => {
      const found = holder.querySelector(selector)
      if (!found) throw new Error(`no ${selector} in the tab`)
      return found
    }
    const box = node.getBoundingClientRect()
    const close = find(parts.close).getBoundingClientRect()
    const label = find(parts.label)
    const corner = (element: Element) =>
      parseFloat(getComputedStyle(element).borderTopLeftRadius)
    const words = document.createRange()
    words.selectNodeContents(label)
    return {
      height: box.height,
      corner: corner(node),
      icon: find(parts.icon).getBoundingClientRect().left - box.left,
      words: words.getBoundingClientRect().left - box.left,
      closeCorner: corner(find(parts.close)),
      closeSize: [close.width, close.height],
      closeInset: [
        close.top - box.top,
        box.right - close.right,
        box.bottom - close.bottom,
      ],
      beforeClose: close.left - label.getBoundingClientRect().right,
      ending: getComputedStyle(label).textOverflow,
      fades: getComputedStyle(label).maskImage.includes("gradient"),
    }
  }, parts)
}

export async function tabAndRowMatch(
  browser: "chromium" | "webkit",
  { people }: Pick<CheckContext, "people">,
) {
  const projectId = await asApp(people, (client) => secondProject(client))
  const name = await asApp(people, async (client) => {
    const listed = await everyProject(client)
    return listed.channels.find((each) => each.projectId === projectId)?.name ?? ""
  })
  const window = await people.owner.window(browser)
  const page = window.page
  await openProject(page, name)

  await page.keyboard.press(`${await commandKey(page)}+t`)
  const tab = page.locator(PROJECT_TAB).last()
  await tab.locator(TAB.close).waitFor({ timeout: 10_000 })
  const top = await measure(tab, TAB)

  await page.locator(".issues-side .issues-side-new").click({ timeout: 15_000 })
  await page
    .getByRole("combobox", { name: "Ask anything" })
    .fill(LONG_NAME, { timeout: 15_000 })
  await page
    .getByRole("option", { name: /Look into why.*Ask in a chat/ })
    .click({ timeout: 15_000 })
  const row = page.locator(RECENTS_ROW, { hasText: "Look into why" }).first()
  await row.waitFor({ timeout: 30_000 })
  const side = await measure(row, ROW)

  const sample = await openPanelTab(page)
  const panelTab = sample.locator(PANEL_TAB).first()
  await assertNameWholeAtRest(panelTab, PANEL)
  const panel = await measure(panelTab, PANEL)
  await sample.close()

  for (const [where, shown] of [
    ["the tab", top],
    ["the Recents row", side],
    ["the panel's tab", panel],
  ] as const) {
    const [above, beside, below] = shown.closeInset
    assert.ok(
      Math.abs(above - beside) <= 0.5 && Math.abs(above - below) <= 0.5,
      `${where}: its close stands ${shown.closeInset.join(", ")} from the edges`,
    )
    assert.equal(shown.closeSize[0], shown.closeSize[1], `${where}: close not square`)
    assert.equal(shown.corner, shown.closeCorner + above, `${where}: corners differ`)
    assert.ok(shown.beforeClose >= 0, `${where}: its name runs under the close`)
    assert.ok(shown.fades && shown.ending === "clip", `${where}: its name does not fade`)
  }
  for (const [where, shown] of [
    ["the Recents row", side],
    ["the panel's tab", panel],
  ] as const) {
    for (const part of ["height", "corner", "closeCorner"] as const)
      assert.equal(shown[part], top[part], `${where}: ${part} differs`)
    assert.deepEqual(shown.closeSize, top.closeSize, `${where}: close size differs`)
    assert.ok(
      Math.abs(shown.icon - top.icon) <= 0.5,
      `${where}: icon at ${shown.icon}, ${top.icon} in the tab`,
    )
  }
  assert.ok(
    Math.abs(side.words - top.words) <= 0.5,
    `the name starts at ${side.words} in Recents, ${top.words} in the tab`,
  )
  assert.deepEqual(window.errors(), [])
}
