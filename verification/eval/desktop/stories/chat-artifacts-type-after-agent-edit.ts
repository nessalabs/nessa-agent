import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { realTimer } from "../../src/time.ts"
import {
  artifactsNamed,
  openChat,
  readText,
  runTurn,
  openArtifactWithoutLiveText,
} from "../artifacts.ts"
import { editArtifact, publish, writeFile } from "../steps/artifacts.ts"

const EDITOR_TAKES_CARET_MS = 150

export default story(
  {
    rule: "ARTIFACT-006",
    scenario: "typing-after-an-agents-edit-keeps-both",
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
    await body.getByText("Three.").waitFor()
    await runTurn(
      owner,
      agent,
      chat,
      "patch the plan underneath",
      [editArtifact(plan.artifactId, [{ old: "One.", new: "One, agent." }])],
      "patched",
      abort,
    )
    await page.locator('[data-published-file="plan.md"]').nth(1).waitFor()
    await body.getByText("Two.").click()
    await realTimer().sleep(EDITOR_TAKES_CARET_MS, abort)
    await page.keyboard.press("End")
    await waitFor(
      () =>
        page.evaluate(() => {
          const caret = getSelection()
          return `${caret?.anchorNode?.textContent}:${caret?.anchorOffset}`
        }),
      (caret) => caret === "Two.:4",
      abort,
      "the caret to stand behind the second line",
    )
    await page.keyboard.type(" mine")
    await body.getByText("Two. mine").waitFor()
    await artifact.locator('[data-artifact-action="edit"]').click()
    await waitFor(
      async () => (await artifactsNamed(owner, chat, "plan.md"))[0]?.version,
      (version) => version === 3,
      abort,
      "the merge to record version 3",
    )
    assert.equal(
      await readText(owner, chat, "plan.md"),
      "# Plan\n\nOne, agent.\n\nTwo. mine\n\nThree.\n",
      "the agent's edit made while the editor was open is still there",
    )
    assert.deepEqual(window.errors(), [])
  },
)
