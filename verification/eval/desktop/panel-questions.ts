import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { permissionTargets } from "@nessa/client/internal"
import type { Page } from "playwright"
import { gatewayHost } from "../src/desktop-host.mjs"
import type { CheckContext } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { STEP_MS, replyText, seedConversation, waitForTurn } from "../turns/turns.ts"

const PANEL_MESSAGES = '[data-slot="chat-tabs-messages"]'
const PANEL_LIST_ROW = "[data-slot=conversation-history-item]"
const PANEL_COMPOSER = '.nessa-panel [data-slot="chat-composer-editor"]'

export async function allowInPanel(panel: Page, question: string): Promise<void> {
  const allow = panel
    .getByRole("group", { name: question })
    .getByRole("button", { name: "Allow", exact: true, disabled: false })
  await allow.waitFor({ timeout: STEP_MS })
  await allow.click({ timeout: STEP_MS })
}

export async function answersOneAtATimeAndTakesWords(
  { world, people, abort }: CheckContext,
  browser: "chromium" | "webkit",
): Promise<void> {
  const served = world.gateway
  assert.ok(served, "local gateway is running")
  const client = await people.owner.app()
  const claude = world.agent("claude")
  const { conversationId } = await seedConversation(
    client,
    (turn) => claude.queueTurn(turn),
    "claude",
    "seed panel questions chat",
    abort,
    "ask",
  )
  const title = "Panel questions chat"
  await client.sessions.rename({ sessionId: conversationId, title })

  const hostWindow = await people.owner.window(browser, { host: "desktop" })
  const credential = readFileSync(served.appTokenFile, "utf8").trim()
  const panel = await hostWindow.page.context().newPage()
  const errors: string[] = []
  panel.on("pageerror", (error) => errors.push(error.message))
  try {
    await panel.setViewportSize({ width: 420, height: 760 })
    await panel.addInitScript(gatewayHost, {
      endpoint: served.url.replace(/^http/, "ws"),
      credential,
      panel: true,
    })
    await panel.goto(`${new URL(hostWindow.page.url()).origin}/index.html`, {
      waitUntil: "domcontentloaded",
      timeout: 60_000,
    })
    await panel.locator(PANEL_MESSAGES).click({ timeout: STEP_MS })
    await panel
      .locator(PANEL_LIST_ROW)
      .filter({ hasText: title })
      .first()
      .click({ timeout: STEP_MS })

    const composer = panel.locator(PANEL_COMPOSER)
    const type = async (text: string) => {
      await composer.click({ timeout: STEP_MS })
      await panel.keyboard.type(text)
      await panel.keyboard.press("Enter")
    }
    const seen = async () => {
      const view = await client.sessions.get({ sessionId: conversationId })
      return new Set(view.messages.map((message) => message.turnId))
    }
    const questions = panel.locator(".question-dock")

    await claude.queueTurn({
      steps: [
        {
          do: "permission",
          title: "Edit the notes",
          kind: "edit",
          rawInput: { file_path: "notes.txt", old_string: "a", new_string: "b" },
          allow: [{ do: "text", chunks: ["Notes changed."] }],
          deny: [{ do: "text", chunks: ["Notes kept."] }],
        },
        {
          do: "permission",
          title: "Clear the build",
          kind: "execute",
          rawInput: { command: "rm -rf build", description: "Clear the build" },
          allow: [{ do: "text", chunks: ["Build cleared."] }],
          deny: [{ do: "text", chunks: ["Build kept."] }],
        },
        { do: "end" },
      ],
    })
    const asked = "tidy the project"
    const before = await seen()
    await type(asked)
    await allowInPanel(panel, "Change notes.txt?")

    const command = panel.getByLabel("Command", { exact: true })
    await command.filter({ hasText: "rm -rf build" }).waitFor({ timeout: STEP_MS })
    assert.equal(await questions.count(), 1, "one question is drawn at a time")
    await questions.getByRole("button", { name: "Details" }).click({ timeout: STEP_MS })
    await questions.getByLabel("Details").first().waitFor({ timeout: STEP_MS })

    const words = "keep the build and only list it"
    await type(words)
    await panel.getByText(`Steered: ${words}`).first().waitFor({ timeout: STEP_MS })
    const { turn } = await waitForTurn(
      client,
      conversationId,
      before,
      asked,
      abort,
      "the turn whose second question was answered in words to end",
    )
    const reply = replyText(turn)
    assert.ok(reply.includes("Notes changed."), "the allowed edit ran")
    assert.ok(reply.includes("Build kept."), "typed words turned the command down")
    assert.equal(reply.includes("Build cleared."), false)
    assert.ok(
      reply.indexOf("Build kept.") < reply.indexOf(`Steered: ${words}`),
      "the words reach the agent after the question they turn down",
    )
    await questions.waitFor({ state: "detached", timeout: STEP_MS })

    await claude.queueTurn({
      steps: [
        {
          do: "permission",
          title: "Edit the plan",
          kind: "edit",
          rawInput: { file_path: "plan.txt", old_string: "a", new_string: "b" },
          allow: [{ do: "text", chunks: ["Plan changed."] }],
          deny: [{ do: "text", chunks: ["Plan kept."] }],
        },
        { do: "end" },
      ],
    })
    await type("change the plan")
    await panel
      .getByRole("group", { name: "Change plan.txt?" })
      .waitFor({ timeout: STEP_MS })
    const { permissions } = await waitFor(
      () => client.sessions.get({ sessionId: conversationId }),
      (view) => view.permissions.length > 0,
      abort,
      "the plan's question to wait",
    )
    const review = await client.chat.readReview({
      sessionId: conversationId,
      reviewId: permissions[0].reviewId,
    })
    const [target] = permissionTargets({
      sessionId: conversationId,
      permissions: [review],
    })
    const deny = review.options.find(({ effect }) => effect === "deny")
    assert.ok(target && deny, "another client may turn it down")
    await client.chat.answerReview(target, deny.id)
    await questions.waitFor({ state: "detached", timeout: STEP_MS })
    await panel.getByText("Plan kept.").first().waitFor({ timeout: STEP_MS })
    assert.equal(await panel.locator('.nessa-panel [role="alert"]').count(), 0)
    assert.deepEqual(errors, [])
  } finally {
    await panel.close()
  }
}
