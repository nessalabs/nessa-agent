import assert from "node:assert/strict"
import { createHash } from "node:crypto"
import { basename } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const PUBLISHED_PATH = "outputs/report.txt"

function sha256(bytes: string): string {
  return `sha256:${createHash("sha256").update(bytes).digest("hex")}`
}

export default story(
  {
    rule: "PUBLISH-001",
    scenario: "publish-replace-refuse-outside-and-delete-output",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const window = await people.owner.window("chromium")
    const page = window.page

    const chatId = await createChatInWindow(
      page,
      client,
      agent,
      "open chat for publish check",
      "publish check ready",
      abort,
    )

    const beforeView = await client.calls.sessions.get({ conversationId: chatId })
    const seen = new Set(beforeView.messages.map((message) => message.executionId))
    const promptText = "publish report twice"
    const firstBytes = `first ${promptText}\n`
    const secondBytes = `second ${promptText}\n`
    const firstDigest = sha256(firstBytes)
    const secondDigest = sha256(secondBytes)

    await agent.queueTurn({
      steps: [
        { do: "write", path: PUBLISHED_PATH, text: firstBytes },
        {
          do: "tool",
          title: "publish_file",
          call: {
            server: "nessa-agents",
            tool: "publish_file",
            arguments: { path: PUBLISHED_PATH },
          },
          save: "first",
        },
        { do: "write", path: PUBLISHED_PATH, text: secondBytes },
        {
          do: "tool",
          title: "publish_file",
          call: {
            server: "nessa-agents",
            tool: "publish_file",
            arguments: { path: PUBLISHED_PATH },
          },
          save: "second",
        },
        {
          do: "tool",
          title: "publish_file",
          call: {
            server: "nessa-agents",
            tool: "publish_file",
            arguments: { path: "/etc/hosts" },
          },
          save: "outside",
          keepErrors: true,
        },
        {
          do: "text",
          chunks: ["Published: ${first.digest} | ${second.digest} | ${outside.error}"],
        },
        { do: "end" },
      ],
    })

    const field = page.getByRole("textbox", { name: "Message" }).first()
    await field.fill(promptText)
    await page.getByRole("button", { name: "Send" }).first().click()

    const settledView = await waitFor(
      () => client.calls.sessions.get({ conversationId: chatId }),
      (view) =>
        view.messages.some(
          (message) => !seen.has(message.executionId) && message.status === "completed",
        ),
      abort,
      "publish_file turn to complete",
    )
    const turn = settledView.messages.find(
      (message) => !seen.has(message.executionId) && message.status === "completed",
    )
    assert.ok(turn, "publish_file turn completed")
    const said = (turn.parts ?? []).map((part) => part.text ?? "").join("")
    const expected = `Published: ${firstDigest} | ${secondDigest} | outside_folder`
    assert.ok(said.includes(expected), `publish turn said ${said}, expected ${expected}`)

    const name = basename(PUBLISHED_PATH)
    const kept = (settledView.artifacts ?? []).filter((each) => each.name === name)
    assert.equal(kept.length, 1, "gateway keeps one artifact under the published name")
    assert.equal(kept[0]?.digest, secondDigest, "gateway keeps the second publish digest")

    const card = page.locator(`[data-published-file="${name}"]`)
    await waitFor(
      () => card.count(),
      (count) => count === 1,
      abort,
      `published card for ${name} to show in transcript`,
    )

    await chatRow(page, chatId).first().click()
    await page.locator(`${FOCUSED_PANE} [data-chat-context-button]`).click()
    const outputsRow = page
      .locator("[data-chat-details-card] .chat-context-output")
      .filter({ hasText: name })
      .locator(".chat-context-output-open")
    await waitFor(
      () => outputsRow.count(),
      (count) => count > 0,
      abort,
      `details card Outputs to list ${name}`,
    )
    await outputsRow.click()

    const outputs = page.locator("[data-outputs-view]")
    const row = outputs.locator(`[data-output-row="${name}"]`)
    await waitFor(
      () => row.count(),
      (count) => count > 0,
      abort,
      `Outputs list to show ${name}`,
    )
    await row.click()
    await page.locator('[data-slot="focus-view-menu-trigger"]').click()
    await page.locator('[data-output-action="delete"]').click()
    const confirm = page.locator('[data-delete-output-action="confirm"]')
    await waitFor(
      () => confirm.count(),
      (count) => count > 0,
      abort,
      "Delete output confirmation button to appear",
    )
    await confirm.click()

    await waitFor(
      () => row.count(),
      (count) => count === 0,
      abort,
      `${name} to disappear from Outputs after Delete`,
    )
    await waitFor(
      async () => {
        const after = await client.calls.sessions.get({ conversationId: chatId })
        return !(after.artifacts ?? []).some((each) => each.name === name)
      },
      (removed) => removed,
      abort,
      `gateway artifacts to remove ${name} after Delete`,
    )

    await waitFor(
      async () => {
        if ((await outputs.count()) === 0) return true
        await page.keyboard.press("Escape")
        return (await outputs.count()) === 0
      },
      (closed) => closed,
      abort,
      "Escape to close Outputs view",
    )
    await waitFor(
      () => card.count(),
      (count) => count === 0,
      abort,
      `published card for ${name} to leave chat after Delete`,
    )

    assert.deepEqual(window.errors(), [])
  },
)
