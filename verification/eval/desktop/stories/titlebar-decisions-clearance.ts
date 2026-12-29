import type { Locator } from "playwright"
import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { MAC_USER_AGENT } from "../pages/workspace.ts"
import { closeDecisions, openDecisions } from "../steps/decision-helper.ts"

const CONTROLS_END = 76
const CONTROLS_CENTRE = 24

function reachedAt(
  button: Locator,
): Promise<{ left: number; centre: number } | undefined> {
  return button.evaluateAll((buttons) => {
    const box = buttons[0]?.getBoundingClientRect()
    if (!box) return undefined
    const top = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2)
    return buttons[0]?.contains(top)
      ? { left: box.x, centre: box.y + box.height / 2 }
      : undefined
  })
}

export default story(
  {
    rule: "TITLEBAR-004",
    scenario: "decisions-clear-the-window-controls",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const windows = [
      {
        where: "the app",
        native: true,
        opened: await people.owner.window("chromium", {
          host: "desktop",
          userAgent: MAC_USER_AGENT,
        }),
      },
      {
        where: "a browser",
        native: false,
        opened: await people.owner.window("chromium", { userAgent: MAC_USER_AGENT }),
      },
    ]
    for (const { where, native, opened } of windows) {
      const view = await openDecisions(opened.page)
      const hide = view.getByRole("button", { name: /^Hide the list/ })
      const show = view.getByRole("button", { name: /^Show the list/ })
      const placed = (button: Locator, list: string) =>
        waitFor(
          () => reachedAt(button),
          (at) =>
            at !== undefined &&
            at.left >= CONTROLS_END === native &&
            (!native || Math.abs(at.centre - CONTROLS_CENTRE) <= 0.5),
          abort,
          `with the list ${list} in ${where}, the button to start ${native ? "after" : "at the edge, not after"} the window's controls`,
        )
      await placed(hide, "open")
      await hide.click()
      await placed(show, "closed")
      await show.click()
      await closeDecisions(view)
      assert.deepEqual(opened.errors(), [])
    }
  },
)
