import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { artifactsNamed, openArtifactInWindow, openChat, runTurn } from "../artifacts.ts"
import {
  editArtifact,
  publish,
  replyToComment,
  say,
  writeFile,
} from "../steps/artifacts.ts"
import { everyVersion } from "../../src/client-steps.ts"

export default story(
  {
    rule: "ARTIFACT-019",
    scenario: "ask-from-reply-folds-in-chat",
    needs: [
      "world.local",
      "world.window.chromium",
      "agent.mock",
      "artifact.versions",
      "artifact.comments",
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
    for (let n = 0; n < 12; n += 1)
      await owner.calls.artifacts.addComment(
        {
          conversationId: chat,
          artifactId: plan.artifactId,
          version: 1,
          text: `Earlier note ${n}. ${"More words to fill the panel. ".repeat(6)}`,
        },
        { requestId: randomUUID() },
      )
    const { comment } = await owner.calls.artifacts.addComment(
      {
        conversationId: chat,
        artifactId: plan.artifactId,
        version: 1,
        text: "Say more here",
      },
      { requestId: randomUUID() },
    )
    const thread = comment.commentId
    await agent.queueTurn({
      steps: [
        editArtifact(
          plan.artifactId,
          [{ old: "One.", new: "One, said more." }],
          { save: "edit" },
          thread,
        ),
        replyToComment(plan.artifactId, thread, "Said more in version ${edit.version}."),
        say("Said more in the plan."),
        { do: "end" },
      ],
    })

    const window = await people.owner.window("chromium")
    const page = window.page
    await openArtifactInWindow(page, chat, "plan.md", abort)
    const artifact = page.locator("[data-artifact-view]")
    await artifact.getByRole("button", { name: "Comments", exact: true }).click()
    const rail = artifact.getByRole("complementary", { name: "Comments" })
    const row = rail.locator(`[data-thread="${thread}"]`)
    await row.getByRole("button", { name: "Reply", exact: true }).click()
    await rail.getByRole("button", { name: "Ask agent", exact: true }).click()
    assert.equal(
      await rail
        .getByRole("button", { name: "Ask agent", exact: true })
        .getAttribute("aria-pressed"),
      "true",
      "Ask stays on while replying",
    )
    await rail.getByRole("textbox", { name: "Comment" }).fill("expand the first line")
    await rail.getByRole("button", { name: "Send" }).click()

    await waitFor(
      async () => (await artifactsNamed(owner, chat, "plan.md"))[0]?.version,
      (version) => version === 2,
      abort,
      "the agent's edit to show as version 2",
    )
    const versions = await everyVersion(owner, {
      conversationId: chat,
      artifactId: plan.artifactId,
    })
    assert.equal(versions.versions.at(-1)?.commentId, thread, "the edit names the thread")
    const sent = (await owner.calls.sessions.get({ conversationId: chat })).messages.find(
      (message) => message.userText?.includes("expand the first line"),
    )
    assert.equal(sent?.artifact?.commentId, thread, "the send names the thread")

    await waitFor(
      async () =>
        (
          await owner.calls.artifacts.listComments({
            conversationId: chat,
            artifactId: plan.artifactId,
          })
        ).comments
          .find((each) => each.commentId === thread)
          ?.replies.map((reply) => reply.text)
          .join(" | ") ?? "",
      (replies) => replies.includes("Said more in version 2."),
      abort,
      "the agent's reply to be written in the thread",
    )
    await row.getByText("Edited · v2").waitFor()
    await row.getByText("Said more in version 2.").waitFor()
    assert.equal(
      await row.getByText("expand the first line").count(),
      1,
      "the ask is a reply in the thread",
    )

    await page.keyboard.press("Escape")
    await rail.waitFor({ state: "detached" })
    await page.keyboard.press("Escape")
    await artifact.waitFor({ state: "detached" })
    const folded = page
      .getByRole("main", { name: "Conversations" })
      .locator(`[data-thread-ask="${thread}"]`)
    await folded.getByRole("button", { name: "Comment on ‘Plan’" }).waitFor()
    assert.equal(
      await folded.getByText("expand the first line").count(),
      0,
      "the ask's words stay folded",
    )
    await folded.getByRole("button", { name: "Comment on ‘Plan’" }).click()
    await folded.getByText("expand the first line").waitFor()
    await page.getByText("Said more in the plan.").first().waitFor()

    await folded.getByRole("button", { name: "Open the thread" }).click()
    const target = rail.locator(`[data-thread="${thread}"][data-active]`)
    await target.waitFor()
    await waitFor(
      async () => {
        const list = await rail.locator(".artifact-comments-list").boundingBox()
        const row = await target.boundingBox()
        return Boolean(
          list && row && row.y >= list.y - 1 && row.y + 12 <= list.y + list.height,
        )
      },
      (seen) => seen,
      abort,
      "the opened thread to be scrolled into the panel",
    )

    await target.getByRole("button", { name: "Resolve", exact: true }).click()
    await target.getByRole("button", { name: "Reopen", exact: true }).waitFor()
    await page.keyboard.press("Escape")
    await rail.waitFor({ state: "detached" })
    await page.keyboard.press("Escape")
    await artifact.waitFor({ state: "detached" })
    await folded.getByRole("button", { name: "Open the thread" }).click()
    await target.getByRole("button", { name: "Reopen", exact: true }).waitFor()
    await target.getByText("Said more in version 2.").waitFor()
    assert.deepEqual(window.errors(), [])
  },
)
