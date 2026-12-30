import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { reloadSettled } from "../pages/reload.ts"

const ASKED = "How much is two and two?"

type Call = { kind: string; url?: string }

export default story(
  {
    rule: "PROJ-023",
    scenario: "tabs-come-back-after-a-restart",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, world, abort }) => {
    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["Four."] }, { do: "end" }],
    })
    await page.addInitScript(() => {
      const calls: Call[] = []
      const urls = new Map<string, string>()
      const win = window as unknown as Record<string, unknown>
      win.__pageCalls = calls
      win.__fakeBrowser = (key: string, action: Call) => {
        if (action.kind === "show" || action.kind === "navigate") {
          calls.push({ kind: action.kind, url: action.url })
          urls.set(key, action.url ?? "")
        }
        const url = urls.get(key)
        if (action.kind !== "read" || !url) return Promise.resolve(null)
        return Promise.resolve({
          url,
          title: `Page at ${new URL(url).hostname}`,
          favicon: null,
          faviconSettled: true,
          color: null,
          audible: false,
          snapshot: null,
          canGoBack: false,
          canGoForward: false,
          passkeyAsks: 0,
        })
      }
    })
    await page.evaluate(() =>
      window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
    )
    await reloadSettled(page)
    const row = (name: string) =>
      page.locator(".issues-side [data-space]").filter({ hasText: name })
    const address = page.locator(".project-new-tab-field input")
    const answer = page.locator('[data-role="agent"]').getByText("Four.").first()
    const pagesAsked = () =>
      page.evaluate(() =>
        (window as unknown as { __pageCalls: Call[] }).__pageCalls.map(({ url }) => url),
      )
    const visit = async (host: string) => {
      await page.locator(".issues-side .issues-side-new").click()
      await address.fill(`${host}/`)
      await page.keyboard.press("Enter")
      await row(`Page at ${host}`).waitFor()
    }

    await page.locator(".issues-side .issues-side-new").click()
    await address.fill(ASKED)
    await page
      .locator(".project-new-tab")
      .getByText(ASKED, { exact: true })
      .first()
      .click()
    await answer.waitFor()
    await row(ASKED).waitFor()

    await visit("one.test")
    await visit("two.test")
    await visit("closed.test")
    await row("Page at closed.test").hover()
    await page
      .locator(".issues-side li")
      .filter({ hasText: "Page at closed.test" })
      .getByRole("button", { name: "Close", exact: true })
      .click()
    await row("Page at closed.test").waitFor({ state: "detached" })

    await reloadSettled(page)
    await row("Page at one.test").waitFor()
    await row(ASKED).waitFor()
    await page.waitForLoadState("networkidle")
    assert.deepEqual(
      await page.locator(".issues-side [data-space]").allInnerTexts(),
      [ASKED, "Page at one.test", "Page at two.test"],
      "the open pages come back in their order, and the closed one does not",
    )
    assert.deepEqual(await pagesAsked(), [], "no page loads before it is opened")

    await row("Page at two.test").click()
    await waitFor(
      pagesAsked,
      (asked) => asked.length > 0,
      abort,
      "the page that was opened to load",
    )
    assert.deepEqual(await pagesAsked(), ["https://two.test/"])

    await row(ASKED).click()
    await answer.waitFor()
    assert.deepEqual(opened.errors(), [])
  },
)
