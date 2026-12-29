import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  emit,
  pressInPage,
  projectChatInWindow,
  shownPage,
  stripTabs,
  yieldedPages,
} from "../../desktop/linked-pages.ts"
import { MAC_USER_AGENT } from "../../desktop/pages/workspace.ts"

const frontTab = (page: Page): Promise<string | null> =>
  page
    .locator('.project-tabs [role="tab"][aria-selected="true"]')
    .getAttribute("data-tab")

const caretIn = (page: Page, selector: string): Promise<boolean> =>
  page.evaluate((within) => document.activeElement?.closest(within) != null, selector)

const pressInMenu = (page: Page, digit: number): Promise<void> =>
  emit(page, "nessa://menu-shortcut", { code: `Digit${digit}`, key: String(digit) })

export default story(
  {
    rule: "PROJ-020",
    scenario: "number-key-picks-the-tab-in-that-place",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort: run }) => {
    const abort = AbortSignal.any([run, AbortSignal.timeout(60_000)])
    const owner = await people.owner.app()
    const { page } = await people.owner.window("chromium", {
      host: "desktop",
      userAgent: MAC_USER_AGENT,
    })
    await projectChatInWindow(page, owner, world.agent("codex"), "In the notes.", abort)

    await page.locator(".project-tabs .issues-add").click()
    await page.locator(".project-new-tab-field input").fill("notes.test")
    await page.keyboard.press("Enter")
    const shown = await shownPage(page, "https://notes.test/", abort)
    await page.keyboard.press("Meta+KeyJ")
    await page.locator('.project-tabs [data-tab^="terminal:"]').waitFor()
    const tabs = await stripTabs(page)
    assert.deepEqual(
      tabs.map((tab) => tab.split(":")[0]),
      ["lead", "chat", "web", "terminal"],
    )
    const reach = (digit: number, from: string) =>
      waitFor(
        () => frontTab(page),
        (front) => front === tabs[digit - 1],
        abort,
        `Command-${digit} ${from} to bring tab ${digit} forward`,
      )
    const caret = (selector: string, where: string) =>
      waitFor(
        () => caretIn(page, selector),
        (held) => held,
        abort,
        `the caret to be in ${where}`,
      )

    const terminal = page.locator(
      '.project-page .workspace-terminal-pane [data-slot="terminal-row"]',
    )
    await terminal.first().click()
    await caret(".workspace-terminal-pane", "the terminal")
    const given = (await yieldedPages(page)).length
    await page.keyboard.press("Meta+Digit3")
    await reach(3, "in a terminal")
    await caret('.project-tabs [aria-selected="true"]', "the browser's tab")
    await waitFor(
      () => yieldedPages(page),
      (pages) => pages.length > given,
      abort,
      "the web page to give up the keyboard for that press",
    )

    await pressInPage(page, shown.key)
    const yields = (await yieldedPages(page)).length
    await pressInMenu(page, 9)
    await pressInMenu(page, 3)
    await page.evaluate(
      () =>
        new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))),
    )
    assert.equal(
      (await yieldedPages(page)).length,
      yields,
      "a number that changes nothing leaves the keyboard in the web page",
    )
    await pressInMenu(page, 2)
    await reach(2, "from the app menu, as a web page with the keyboard sends it,")
    await caret("[data-composer-field]", "the chat's message box")
    assert.deepEqual(
      (await yieldedPages(page)).slice(yields),
      [shown.key],
      "the web page gives the keyboard up once",
    )

    await page.keyboard.type("half a thought")
    await page.keyboard.press("Meta+Digit4")
    await reach(4, "in the message box")
    await page.keyboard.press("Meta+Digit9")
    await page.keyboard.press("Meta+Digit5")
    assert.equal(await frontTab(page), tabs[3], "a number with no tab changes nothing")
    await page.keyboard.press("Meta+Digit2")
    await reach(2, "in a terminal")
    assert.equal(
      (await page.locator("[data-composer-field]").first().innerText()).trim(),
      "half a thought",
      "the number is not typed and the draft stays",
    )
    await page.keyboard.press("Meta+Digit1")
    await reach(1, "in the message box")
    assert.deepEqual(await stripTabs(page), tabs, "no tab opened, closed or moved")
  },
)
