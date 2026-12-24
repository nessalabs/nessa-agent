import assert from "node:assert/strict"
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const FILE_INPUT = '.workspace-dock input[type="file"]'
const COMPOSER_TILE = ".desktop-composer-file, .desktop-composer-image"

export default story(
  {
    rule: "ATTACH-001",
    scenario: "composer-attachment-isolation-and-retention",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const opened = await people.owner.window("chromium")
    const { page } = opened

    const fileA = join(world.server.directory, "owner-a.txt")
    const fileB = join(world.server.directory, "owner-b.txt")
    writeFileSync(fileA, "attachment payload for chat A\n")
    writeFileSync(fileB, "attachment payload for chat B\n")

    const chatA = await createChatInWindow(
      page,
      client,
      agent,
      "seed chat A for attachment race isolation",
      "chat A ready",
      abort,
    )
    const chatB = await createChatInWindow(
      page,
      client,
      agent,
      "seed chat B for attachment race isolation",
      "chat B ready",
      abort,
    )

    const input = page.locator(FILE_INPUT).first()
    await waitFor(
      () => input.count(),
      (count) => count === 1,
      abort,
      "composer file input to be attached",
    )
    await input.setInputFiles(fileB)
    await waitFor(
      () => page.locator(COMPOSER_TILE).count(),
      (count) => count === 1,
      abort,
      "owner-b.txt attachment tile to appear in chat B draft",
    )

    const rowA = chatRow(page, chatA).first()
    await waitFor(
      () => rowA.count(),
      (count) => count === 1,
      abort,
      "chat A sidebar row to exist",
    )
    await rowA.click()
    await waitFor(
      () => page.locator(COMPOSER_TILE).count(),
      (count) => count === 0,
      abort,
      "switching to chat A must not inherit chat B's staged attachment",
    )

    await input.setInputFiles(fileA)
    await waitFor(
      () => page.locator(COMPOSER_TILE).count(),
      (count) => count === 1,
      abort,
      "owner-a.txt attachment tile to appear in chat A draft",
    )

    const beforeView = await client.calls.sessions.get({ conversationId: chatA })
    const seen = new Set(beforeView.messages.map((message) => message.executionId))
    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["Received owner-a.txt cleanly."] }, { do: "end" }],
    })
    await page.getByRole("textbox", { name: "Message" }).first().fill("send owner A file")
    await page.getByRole("button", { name: "Send", exact: true }).first().click()
    const afterView = await waitFor(
      () => client.calls.sessions.get({ conversationId: chatA }),
      (view) =>
        view.messages.some(
          (message) => !seen.has(message.executionId) && message.status === "completed",
        ),
      abort,
      "chat A attachment turn to complete",
    )
    const sentA = afterView.messages.find((message) => !seen.has(message.executionId))
    assert.ok(sentA, "chat A sent message recorded")
    assert.ok(
      (sentA.uploads ?? []).some((each) => each.name === "owner-a.txt") ||
        sentA.files.some((each) => each.path.endsWith("owner-a.txt")),
      `chat A turn must carry owner-a.txt: uploads=${JSON.stringify(sentA.uploads)} files=${JSON.stringify(sentA.files)}`,
    )

    const rowB = chatRow(page, chatB).first()
    await rowB.click()
    await waitFor(
      () => page.locator(COMPOSER_TILE).count(),
      (count) => count === 1,
      abort,
      "returning to chat B must retain its own staged attachment",
    )
    assert.ok(
      ((await page.locator(".workspace-dock").first().textContent()) ?? "").includes(
        "owner-b.txt",
      ),
      "chat B retained owner-b.txt independently of chat A's send",
    )

    assert.deepEqual(opened.errors(), [])
  },
)
