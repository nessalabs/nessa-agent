import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  artifactsNamed,
  openChat,
  readText,
  runTurn,
  openArtifactWithoutLiveText,
} from "../artifacts.ts"
import { editArtifact, publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "ARTIFACT-006",
    scenario: "stale-merges-and-shows-conflicts",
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
    const agent = world.agent("codex")
    const chat = await openChat(owner)
    await runTurn(
      owner,
      agent,
      chat,
      "publish the plan",
      [
        writeFile("outputs/plan.md", "# Plan\n\nOne.\n\nTwo.\n\nThree.\n"),
        publish("outputs/plan.md"),
      ],
      "published",
      abort,
    )
    const [plan] = await artifactsNamed(owner, chat, "plan.md")
    assert.ok(plan)
    const window = await people.owner.window("chromium")
    const page = window.page
    await openArtifactWithoutLiveText(page, chat, "plan.md", abort)
    const artifact = page.locator("[data-artifact-view]")
    await artifact.locator('[data-artifact-action="edit"]').click()
    const body = artifact.locator('[data-slate-editor][contenteditable="true"]')
    await body.getByText("Two.").click()
    await page.keyboard.press("End")
    await page.keyboard.type(" mine")

    await runTurn(
      owner,
      agent,
      chat,
      "patch the plan underneath",
      [
        editArtifact(plan.artifactId, [
          { old: "One.", new: "One, agent." },
          { old: "Two.", new: "Two, agent." },
        ]),
      ],
      "patched",
      abort,
    )
    await artifact.locator('[data-artifact-action="edit"]').click()
    const conflict = artifact.locator("[data-artifact-conflict]")
    await waitFor(
      () => conflict.count(),
      (count) => count === 1,
      abort,
      "one conflicting block",
    )
    await conflict.getByRole("button", { name: "Keep mine" }).click()
    await waitFor(
      async () => (await artifactsNamed(owner, chat, "plan.md"))[0]?.version,
      (version) => version === 3,
      abort,
      "the merge to record version 3",
    )
    assert.equal(
      await readText(owner, chat, "plan.md"),
      "# Plan\n\nOne, agent.\n\nTwo. mine\n\nThree.\n",
      "the clean block merged and Keep mine replaced only the conflicting one",
    )
    assert.deepEqual(window.errors(), [])
  },
)
