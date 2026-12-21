import assert from "node:assert/strict"
import { mock, story } from "../../src/index.ts"
import { AGENT, appWorld } from "../apps.ts"
import { openChat, runTurn } from "../artifacts.ts"
import { saveStudySheetInWindow } from "../mounted-app.ts"
import { chooseFilter, openLibrary, waitForCards } from "../pages/library.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "PLUGIN-010",
    scenario: "library-filters-by-app",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "records.read",
      "agent.mock",
    ],
    world: { ...appWorld(), agents: { [AGENT]: mock.claude(), codex: mock.codex() } },
  },
  async (context) => {
    const { world, people, abort } = context
    const setup = await people.owner.app()
    const chat = await openChat(setup)
    await runTurn(
      setup,
      world.agent("codex"),
      chat,
      "publish a plan",
      [writeFile("outputs/plan.md", "# Plan\n"), publish("outputs/plan.md")],
      "published the plan",
      abort,
    )

    const { opened, sheet } = await saveStudySheetInWindow(context)
    const { page } = opened
    await openLibrary(page)
    await waitForCards(
      page,
      [sheet.name, "plan.md"],
      abort,
      "PLUGIN-010 library-filters-by-app: Any app lists the sheet and the agent's plan",
    )
    await chooseFilter(page, "app", "Student workspace")
    await waitForCards(
      page,
      [sheet.name],
      abort,
      "PLUGIN-010 library-filters-by-app: the app lists only what it saved",
    )
    await chooseFilter(page, "app", "Any app")
    await waitForCards(
      page,
      [sheet.name, "plan.md"],
      abort,
      "PLUGIN-010 library-filters-by-app: Any app lists both again",
    )
    assert.deepEqual(opened.errors(), [])
  },
)
