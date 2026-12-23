import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { installFakeBrowser } from "../window/fake-browser.ts"
import { WITH_HOST_WINDOW, ownerWindow } from "../window/issues-view.ts"
import {
  PROJECT_PAGE,
  PROJECT_TAB,
  frontTab,
  openProject,
  openProjectTab,
  waitForFront,
} from "../window/projects.ts"
import { everyProject } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PROJ-004",
    scenario: "address-key-selects-the-browser-address",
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
    await installFakeBrowser(page, { loadMs: 500 })

    await openProjectTab(page, "Browser")
    const browserTab = await waitForFront(
      page,
      (at) => at?.startsWith("web:") ?? false,
      abort,
    )
    const address = page.locator(
      `${PROJECT_PAGE} .project-tab-body .workspace-browser:not([hidden]) input[aria-label="Web address"]`,
    )
    await address.waitFor({ timeout: 10_000 })
    await address.fill("example.test")
    await address.press("Enter")
    await page.locator(`${PROJECT_TAB}[data-tab="${browserTab}"]`).focus()
    await page.keyboard.press("ControlOrMeta+l")
    await page.waitForFunction(
      (sel) => {
        const input = document.querySelector<HTMLInputElement>(sel)
        return (
          input !== null &&
          document.activeElement === input &&
          input.value.length > 0 &&
          input.selectionStart === 0 &&
          input.selectionEnd === input.value.length
        )
      },
      `${PROJECT_PAGE} .project-tab-body .workspace-browser:not([hidden]) input[aria-label="Web address"]`,
      { timeout: 5_000 },
    )

    await page.locator(`${PROJECT_TAB}[data-tab="lead"]`).click()
    assert.equal(await waitForFront(page, "lead", abort), "lead")
    await page.keyboard.press("ControlOrMeta+l")
    assert.equal(await frontTab(page), "lead", "Cmd+L on lead must not move the front")
    assert.deepEqual(window.errors(), [])
  },
)
