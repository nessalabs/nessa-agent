import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat, runTurn } from "../artifacts.ts"
import { chatRow } from "../pages/rows.ts"

async function reloadWithout(
  page: Page,
  lost: (file: string) => boolean,
  abort: AbortSignal,
): Promise<void> {
  let refused = 0
  await page.unrouteAll()
  await page.route("**/assets/*.js", (route) => {
    const file = new URL(route.request().url()).pathname
    if (!lost(file.slice(file.lastIndexOf("/") + 1))) return route.continue()
    refused += 1
    return route.abort("connectionrefused")
  })
  await page.reload({ waitUntil: "domcontentloaded" })
  await waitFor(
    () => refused,
    (count) => count > 0,
    abort,
    "a part of the window to be kept from loading",
  )
}

export default story(
  {
    rule: "ACCOUNTKEY-017",
    scenario: "parts-that-do-not-load",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const chat = await openChat(owner)
    await runTurn(owner, world.agent("codex"), chat, "Chat", [], "Ready.", abort)
    const { page } = await people.owner.window("chromium", { host: "desktop" })
    const html = await (await page.request.get(page.url())).text()

    await reloadWithout(page, (file) => !html.includes(`/${file}`), abort)
    await page.getByText("Library", { exact: true }).first().click()
    await waitFor(
      () => page.locator("[data-surface-place]").allInnerTexts(),
      (cards) => cards.length > 0,
      abort,
      "the Library to say it did not load",
    )
    assert.equal(
      await page.locator("[data-surface-place]").count(),
      1,
      "only the part that was opened says it did not load",
    )

    const failures: string[] = []
    page.on("console", (message) => failures.push(message.text()))
    await reloadWithout(page, (file) => file.startsWith("night-scene-"), abort)
    await chatRow(page, chat).first().click()
    await waitFor(
      () => failures.filter((text) => text.includes("Night scene did not load")),
      (logged) => logged.length > 0,
      abort,
      "the background picture's failure to be handled",
    )
    await page
      .locator(".workspace-conversation .workspace-dock [data-composer-field]")
      .waitFor()
    assert.equal(
      await page.locator("[data-surface-place]").count(),
      0,
      "a background picture that does not load says nothing",
    )
  },
)
