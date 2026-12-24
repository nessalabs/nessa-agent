import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { artifactsNamed, openChat, runTurn, openArtifactInWindow } from "../artifacts.ts"
import {
  editArtifact,
  publish,
  readArtifact,
  say,
  writeFile,
} from "../steps/artifacts.ts"

export default story(
  {
    rule: "ARTIFACT-012",
    scenario: "ask-agent-with-quote",
    needs: [
      "world.local",
      "world.window.chromium",
      "agent.mock",
      "artifact.versions",
      "artifact.agent",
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
        writeFile("outputs/plan.md", "# Plan\n\nOne.\n\nThe quoted line.\n"),
        publish("outputs/plan.md"),
      ],
      "published",
      abort,
    )
    const [plan] = await artifactsNamed(owner, chat, "plan.md")
    assert.ok(plan)
    await agent.queueTurn({
      steps: [
        readArtifact(plan.artifactId, { version: 1 }, { save: "read" }),
        editArtifact(plan.artifactId, [{ old: "One.", new: "One, asked." }], {
          save: "edit",
        }),
        say("asked ${edit.version}"),
        { do: "end" },
      ],
    })
    const window = await people.owner.window("chromium")
    const page = window.page
    await openArtifactInWindow(page, chat, "plan.md", abort)
    const artifact = page.locator("[data-artifact-view]")
    const line = artifact.getByText("The quoted line.")
    const box = await line.boundingBox()
    assert.ok(box, "the quoted line is on screen")
    await page.mouse.move(box.x + 1, box.y + box.height / 2)
    await page.mouse.down()
    await page.mouse.move(box.x + box.width - 1, box.y + box.height / 2, { steps: 8 })
    await page.mouse.up()
    await artifact.getByRole("button", { name: "Ask agent" }).click()
    const rail = artifact.getByRole("complementary", { name: "Comments" })
    await rail.getByRole("textbox", { name: "Comment" }).fill("make it clearer")
    await rail.getByRole("button", { name: "Send" }).click()
    await waitFor(
      async () => (await artifactsNamed(owner, chat, "plan.md"))[0]?.version,
      (version) => version === 2,
      abort,
      "the agent's edit to show as version 2",
    )
    const sent = (await owner.calls.sessions.get({ conversationId: chat })).messages.at(
      -1,
    )
    assert.ok(sent?.userText?.includes("make it clearer"))
    const prompt = (await agent.frames()).find(
      (frame) =>
        JSON.stringify(frame.frame).includes("session/prompt") &&
        JSON.stringify(frame.frame).includes("make it clearer"),
    )
    assert.ok(prompt, "the agent was asked")
    const asked = JSON.stringify(prompt.frame)
    assert.ok(
      asked.includes(plan.artifactId) && asked.includes("The quoted line."),
      "the turn names the artifact and the quote",
    )
    assert.deepEqual(window.errors(), [])
  },
)
