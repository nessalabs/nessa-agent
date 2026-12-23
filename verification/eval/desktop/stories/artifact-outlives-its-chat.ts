import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chooseLayout } from "../../issues/window/issues-view.ts"
import { artifactsNamed, openChat, runTurn, sha256 } from "../artifacts.ts"
import { refusal } from "../conversations.ts"
import { libraryRows } from "../library.ts"
import { waitForCards } from "../pages/library.ts"
import { chatBeside, openCard, openLibraryPlace } from "../pages/library-tabs.ts"
import { editArtifact, end, publish, say, writeFile } from "../steps/artifacts.ts"
import { sameAsk } from "../../src/client-steps.ts"

const PLAN = "# The plan\n\nOne.\n"

export default story(
  {
    rule: "ARTSTORE-011",
    scenario: "kept-artifact-in-the-window",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "artifact.comments",
      "artifact.library",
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
      [writeFile("outputs/plan.md", PLAN), publish("outputs/plan.md")],
      "published",
      abort,
    )
    const [plan] = await artifactsNamed(owner, chat, "plan.md")
    assert.ok(plan)
    const { artifactId } = plan
    await owner.calls.sessions.delete({ conversationId: chat })

    const file = { digest: sha256(PLAN), mimeType: "text/markdown", size: plan.size }
    const bytes = await owner.files.read({ artifactId, ...file })
    assert.equal(await bytes.text(), PLAN, "its file is read without a chat")
    assert.deepEqual((await owner.calls.artifacts.listSessions({ artifactId })).chats, [])

    const window = await people.owner.window("chromium", { host: "desktop" })
    const { page } = window
    await chooseLayout(page, "Issues")
    await openLibraryPlace(page)
    await waitForCards(page, ["plan.md"], abort, "the kept plan")
    await openCard(page, "plan.md")
    const tab = page.locator(".artifact-tab")
    await tab.getByRole("heading", { name: "The plan" }).waitFor()

    await page.getByRole("button", { name: "Comments" }).click()
    const rail = page.getByRole("complementary", { name: "Comments" })
    assert.equal(await rail.getByRole("button", { name: "Ask agent" }).count(), 0)
    await rail.getByRole("textbox", { name: "Comment" }).fill("Too short")
    await rail.getByRole("button", { name: "Send" }).click()
    await rail.locator("[data-thread]").getByText("Too short").waitFor()

    await page.getByRole("button", { name: "Edit", exact: true }).click()
    await tab.locator('[contenteditable="true"]').getByText("One.").click()
    await page.keyboard.press("End")
    await page.keyboard.type(" Mine.")
    await tab.getByText("One. Mine.").waitFor()
    await page.getByRole("button", { name: "Done editing" }).click()

    await agent.queueTurn({
      steps: [
        editArtifact(artifactId, [{ old: "One.", new: "One, and two." }], {
          save: "edit",
        }),
        say("made version ${edit.version}"),
        end,
      ],
    })
    await page.getByRole("button", { name: "Show chat" }).click()
    const beside = chatBeside(page)
    await beside.getByText("Its first chat was deleted.").waitFor()
    await beside.locator("textarea").fill("make it longer")
    await beside.getByRole("button", { name: "Send", exact: true }).click()
    await beside.getByText("made version 3").waitFor()
    await tab.getByText("One, and two. Mine.").waitFor()
    const prompt = (await agent.frames())
      .map((frame) => JSON.stringify(frame.frame))
      .find((frame) => frame.includes("make it longer"))
    assert.ok(prompt?.includes(artifactId), "the new chat is asked about the plan")
    const { chats } = await owner.calls.artifacts.listSessions({ artifactId })
    assert.equal(chats.length, 1, "asking links the new chat")
    assert.equal(chats[0]?.made, false)
    await page.getByRole("button", { name: "Edit", exact: true }).waitFor()

    const removal = { requestId: randomUUID(), artifactId }
    await owner.calls.artifacts.delete(...sameAsk(removal))
    await tab.getByText("This was deleted.", { exact: true }).waitFor()
    assert.equal(
      (await owner.calls.artifacts.delete(...sameAsk(removal))).applied,
      true,
      "a lost answer",
    )
    assert.equal(
      await refusal(
        owner.calls.artifacts.delete({ artifactId }, { requestId: randomUUID() }),
      ),
      "artifact_not_found",
    )
    await waitFor(
      () => libraryRows(owner),
      (read) => read.whole && read.rows.length === 0,
      abort,
      "the plan to leave the Library",
    )
    assert.deepEqual(window.errors(), [])
  },
)
