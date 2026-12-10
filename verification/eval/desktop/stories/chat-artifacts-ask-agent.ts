import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { artifactsNamed, openChat, runTurn } from "../artifacts.ts"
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
      [writeFile("outputs/plan.md", "# Plan\n\nOne.\n"), publish("outputs/plan.md")],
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
    await page.locator('[data-published-file="plan.md"]').click()
    const artifact = page.locator("[data-artifact-view]")
    await artifact.getByText("One.").selectText()
    await artifact.getByRole("button", { name: "Ask agent" }).click()
    const field = page.getByRole("textbox", { name: "Message" }).first()
    await field.fill("make it clearer")
    await page.getByRole("button", { name: "Send" }).first().click()
    await waitFor(
      async () => (await artifactsNamed(owner, chat, "plan.md"))[0]?.version,
      (version) => version === 2,
      abort,
      "the agent's edit to show as version 2",
    )
    const sent = (await owner.conversation.read(chat)).messages.at(-1)
    assert.ok(sent?.userText?.includes("make it clearer"))
    const calls = await agent.calls()
    assert.ok(
      JSON.stringify(calls.at(-1)).includes(plan.artifactId) &&
        JSON.stringify(calls.at(-1)).includes("One."),
      "the turn names the artifact and the quote",
    )
    assert.deepEqual(window.errors(), [])
  },
)
