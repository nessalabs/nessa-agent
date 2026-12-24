import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, openTasks, ownerWindow, row } from "../window/issues-view.ts"

export default story(
  {
    rule: "IBOARD-008",
    scenario: "issues-view-shows-no-right-panel",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people }) => {
    await asApp(people, (client) =>
      client.calls.issues
        .create({ projectId: "default", title: "In a quiet view" })
        .then(({ issue }) => issue),
    )
    const window = await ownerWindow(people)
    const page = window.page
    await openTasks(page)
    await row(page, "In a quiet view").waitFor({ timeout: 15_000 })
    const loud = await page.evaluate(() => {
      const view = document.querySelector(".issues-view")
      return {
        panelToggle: document.querySelectorAll(".workspace-titlebar-trailing").length,
        rightPanel: document.querySelectorAll(
          ".workspace-right-panel, [data-right-panel]",
        ).length,
        keyHints: Array.from(view?.querySelectorAll("kbd, [data-key-hint]") ?? []).filter(
          (each) => each.closest(".issues-tabs-row") === null,
        ).length,
        chips: /⌘\s*(↵|⏎|Enter)/.test(view?.textContent ?? "") ? 1 : 0,
      }
    })
    assert.deepEqual(loud, { panelToggle: 0, rightPanel: 0, keyHints: 0, chips: 0 })
    assert.deepEqual(window.errors(), [])
  },
)
