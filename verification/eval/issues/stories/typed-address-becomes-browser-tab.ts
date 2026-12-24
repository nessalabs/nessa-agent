import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_HOST_WINDOW, ownerWindow } from "../window/issues-view.ts"
import {
  PROJECT_PAGE,
  PROJECT_TAB,
  frontTab,
  openProject,
  tabIds,
  waitForFront,
} from "../window/projects.ts"
import { everyProject } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PROJ-002",
    scenario: "typed-address-becomes-a-browser-tab",
    needs: WITH_HOST_WINDOW,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    const projectId = await asApp(people, (client) => secondProject(client))
    const name = await asApp(people, async (client) => {
      const listed = await everyProject(client)
      return listed.channels.find((each) => each.channelId === projectId)?.name ?? ""
    })
    const window = await ownerWindow(people, { host: "desktop" })
    const page = window.page
    await openProject(page, name)

    const before = await tabIds(page)
    await page.keyboard.press("ControlOrMeta+t")
    const fresh = await waitForFront(page, (at) => at?.startsWith("new:") ?? false, abort)
    const field = page
      .locator(
        `${PROJECT_PAGE} .project-new-tab-field input, ${PROJECT_PAGE} input.project-new-tab-field`,
      )
      .first()
    await page.waitForFunction(
      (sel) => document.activeElement === document.querySelector(sel),
      `${PROJECT_PAGE} .project-new-tab-field input, ${PROJECT_PAGE} input.project-new-tab-field`,
      { timeout: 5_000 },
    )

    await page.keyboard.type("example.com")
    await page
      .getByRole("option", { name: /Open example\.com/ })
      .waitFor({ timeout: 5_000 })

    await page.locator(`${PROJECT_TAB}[data-tab="lead"]`).click()
    assert.equal(await waitForFront(page, "lead", abort), "lead")
    await page.locator(`${PROJECT_TAB}[data-tab="${fresh}"]`).click()
    assert.equal(await waitForFront(page, fresh, abort), fresh)
    assert.equal(await field.inputValue(), "example.com")

    await field.focus()
    await page.evaluate(() =>
      document.activeElement?.dispatchEvent(
        new KeyboardEvent("keydown", { key: "Enter", isComposing: true, bubbles: true }),
      ),
    )
    await page.waitForTimeout(150)
    assert.equal(await frontTab(page), fresh, "IME composing Enter must not choose")

    await page.keyboard.press("Enter")
    const became = await waitForFront(
      page,
      (at) => at?.startsWith("web:") ?? false,
      abort,
    )
    const after = await tabIds(page)
    assert.ok(!after.includes(fresh), "New tab was not replaced")
    const place = before.length > 0 ? before.length : after.indexOf("lead") + 1
    assert.equal(after.indexOf(became), place, "browser tab not in New tab's place")
    assert.deepEqual(window.errors(), [])
  },
)
