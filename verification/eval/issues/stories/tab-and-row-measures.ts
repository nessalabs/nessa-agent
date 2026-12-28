import assert from "node:assert/strict"
import type { Locator } from "playwright"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, ownerWindow } from "../window/issues-view.ts"
import { PROJECT_TAB, openProject } from "../window/projects.ts"
import { everyProject } from "../../src/client-steps.ts"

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

export default story(
  {
    rule: "PROJ-021",
    scenario: "tab-and-recents-row-share-their-measures",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people }) => {
    const projectId = await asApp(people, (client) => secondProject(client))
    const name = await asApp(people, async (client) => {
      const listed = await everyProject(client)
      return listed.channels.find((each) => each.projectId === projectId)?.name ?? ""
    })
    const window = await ownerWindow(people)
    const page = window.page
    await openProject(page, name)

    await page.keyboard.press("ControlOrMeta+t")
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

    for (const [where, shown] of [
      ["the tab", top],
      ["the Recents row", side],
    ] as const) {
      const [above, beside, below] = shown.closeInset
      assert.ok(
        Math.abs(above - beside) <= 0.5 && Math.abs(above - below) <= 0.5,
        `${where}: its close stands ${shown.closeInset.join(", ")} from the edges`,
      )
      assert.equal(shown.closeSize[0], shown.closeSize[1], `${where}: close not square`)
      assert.equal(shown.corner, shown.closeCorner + above, `${where}: corners differ`)
      assert.ok(shown.beforeClose >= 0, `${where}: its name runs under the close`)
      assert.ok(
        shown.fades && shown.ending === "clip",
        `${where}: its name does not fade`,
      )
    }
    for (const part of ["height", "corner", "closeCorner"] as const)
      assert.equal(side[part], top[part], `${part} differs`)
    for (const part of ["icon", "words"] as const)
      assert.ok(
        Math.abs(side[part] - top[part]) <= 0.5,
        `${part}: ${side[part]} in Recents, ${top[part]} in the tab`,
      )
    assert.deepEqual(window.errors(), [])
  },
)
