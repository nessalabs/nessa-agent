import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  artifactsNamed,
  openChat,
  readText,
  runTurn,
  openArtifactWithoutLiveText,
} from "../artifacts.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "ARTIFACT-005",
    scenario: "edit-done-new-version",
    needs: [
      "world.local",
      "world.window.chromium",
      "agent.mock",
      "artifacts.listVersions",
      "artifact.window",
    ],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const chat = await openChat(owner)
    await runTurn(
      owner,
      world.agent("codex"),
      chat,
      "publish the plan",
      [writeFile("outputs/plan.md", "# Plan\n\nOne.\n"), publish("outputs/plan.md")],
      "published",
      abort,
    )
    const window = await people.owner.window("chromium")
    const page = window.page
    await openArtifactWithoutLiveText(page, chat, "plan.md", abort)
    const artifact = page.locator("[data-artifact-view]")
    await artifact.locator('[data-artifact-action="edit"]').click()
    const body = artifact.locator('[data-slate-editor][contenteditable="true"]')
    await body.getByText("One.").click()
    await page.keyboard.press("End")
    await page.keyboard.type(" Two.")
    await artifact.locator('[data-artifact-action="edit"]').click()
    await waitFor(
      async () => (await artifactsNamed(owner, chat, "plan.md"))[0]?.version,
      (version) => version === 2,
      abort,
      "Done to record version 2",
    )
    assert.equal(await readText(owner, chat, "plan.md"), "# Plan\n\nOne. Two.\n")
    const [newest] = await artifactsNamed(owner, chat, "plan.md")
    assert.equal(newest?.source.kind, "person")
    assert.deepEqual(window.errors(), [])
  },
)
