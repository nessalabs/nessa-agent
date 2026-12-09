import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const PANE = "[data-pane-key]"
const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"

export default story(
  {
    rule: "TABLIFE-001",
    scenario: "local-pane-close-replace-and-identity-isolation",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const windowHandle = await people.owner.window("chromium", { host: "desktop" })
    const { page } = windowHandle

    await page.setViewportSize({ width: 1440, height: 900 })
    const firstId = await createChatInWindow(
      page,
      client,
      agent,
      "tab lifetime chat one",
      "tab lifetime reply one",
      abort,
    )
    await createChatInWindow(
      page,
      client,
      agent,
      "tab lifetime chat two",
      "tab lifetime reply two",
      abort,
    )

    const initialKeys = await page.evaluate(
      (sel) =>
        Array.from(document.querySelectorAll(sel)).map((el) =>
          el.getAttribute("data-pane-key"),
        ),
      PANE,
    )
    assert.equal(initialKeys.length, 1, "starts with one open pane")

    await page.keyboard.press("ControlOrMeta+Shift+KeyN")
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count === 2,
      abort,
      "second pane to open beside first",
    )
    const replacementKey = await page.evaluate(
      (sel) => document.querySelector(sel)?.getAttribute("data-pane-key") ?? "",
      FOCUSED_PANE,
    )
    assert.ok(replacementKey.length > 0 && replacementKey !== initialKeys[0])

    await chatRow(page, firstId).first().click()
    await waitFor(
      () =>
        page.evaluate(
          (sel) =>
            (document.querySelector(sel)?.textContent ?? "").includes(
              "tab lifetime reply one",
            ),
          FOCUSED_PANE,
        ),
      (shown) => shown,
      abort,
      "replacement pane to display first chat",
    )

    await page.keyboard.press("ControlOrMeta+KeyW")
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count === 1,
      abort,
      "closing focused pane to leave exactly one pane",
    )

    const remainingKey = await page.evaluate(
      (sel) => document.querySelector(sel)?.getAttribute("data-pane-key") ?? "",
      FOCUSED_PANE,
    )
    assert.equal(
      remainingKey,
      initialKeys[0],
      "closing replacement pane restores focus to original pane without resurrecting closed pane",
    )

    await chatRow(page, firstId).first().click()
    await waitFor(
      () => page.getByText("tab lifetime reply one").count(),
      (count) => count > 0,
      abort,
      "original pane switches to first chat after closing replacement",
    )

    assert.deepEqual(windowHandle.errors(), [])
  },
)
