import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import type { Locator, Page } from "playwright"
import { gatewayHost } from "../src/desktop-host.mjs"
import type { CheckContext } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { promptTexts } from "./apps.ts"
import { loadClient } from "../src/person.ts"
import {
  STEP_MS,
  replyText,
  seedConversation,
  setReviewWaitSeconds,
  waitForTurn,
} from "../turns/turns.ts"

const LONG_LINK = `https://customerservice.example.com/${"opening-hours/".repeat(8)}`

const PANEL_MESSAGES = '[data-slot="chat-tabs-messages"]'
const PANEL_LIST_ROW = "[data-slot=conversation-history-item]"
const PANEL_COMPOSER = '.nessa-panel [data-slot="chat-composer-editor"]'

export const asksToRun = (command: string, allowed: string, denied: string) => ({
  do: "permission",
  title: "mcp.nessa.shell",
  kind: "execute",
  rawInput: { server: "nessa", tool: "shell", arguments: { command } },
  allow: [{ do: "text", chunks: [allowed] }],
  deny: [{ do: "text", chunks: [denied] }],
})

async function readyToAllow(panel: Page, question: string): Promise<Locator> {
  const allow = panel
    .getByRole("group", { name: question })
    .getByRole("button", { name: /^Allow: /, disabled: false })
  await allow.waitFor({ timeout: STEP_MS })
  return allow
}

export async function allowInPanel(panel: Page, question: string): Promise<void> {
  await (await readyToAllow(panel, question)).click({ timeout: STEP_MS })
}

interface PanelChat {
  readonly client: Awaited<ReturnType<CheckContext["people"]["owner"]["app"]>>
  readonly agent: ReturnType<CheckContext["world"]["agent"]>
  readonly conversationId: string
  readonly panel: Page
  readonly type: (text: string) => Promise<void>
}

export async function inThePanel(
  { world, people, abort }: CheckContext,
  browser: "chromium" | "webkit",
  title: string,
  run: (chat: PanelChat) => Promise<void>,
  provider: "claude" | "codex" = "codex",
  projectId?: string,
): Promise<void> {
  const served = world.gateway
  assert.ok(served, "local gateway is running")
  const client = await people.owner.app()
  const agent = world.agent(provider)
  const { conversationId } = await seedConversation(
    client,
    (turn) => agent.queueTurn(turn),
    provider,
    `seed ${title}`,
    abort,
    "ask",
    projectId,
  )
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
    await run({ client, agent, conversationId, panel, type })
    assert.equal(await panel.locator('.nessa-panel [role="alert"]').count(), 0)
    assert.deepEqual(errors, [])
  } finally {
    await panel.close()
  }
}

export async function answersOneAtATimeAndTakesWords(
  context: CheckContext,
  browser: "chromium" | "webkit",
): Promise<void> {
  const { permissionTargets } = await loadClient()
  const { abort } = context
  await inThePanel(context, browser, "Panel questions chat", async (chat) => {
    const { client, agent, conversationId, panel, type } = chat
    const seen = async () => {
      const view = await client.sessions.get({ sessionId: conversationId })
      return new Set(view.messages.map((message) => message.turnId))
    }
    const questions = panel.locator(".question-dock")

    await agent.queueTurn({
      steps: [
        asksToRun("ls build", "Build listed.", "Build unlisted."),
        asksToRun("rm -rf build", "Build cleared.", "Build kept."),
        { do: "end" },
      ],
    })
    const asked = "tidy the project"
    const before = await seen()
    await type(asked)
    const command = panel.getByLabel("Command", { exact: true })
    await command.filter({ hasText: "ls build" }).waitFor({ timeout: STEP_MS })
    await allowInPanel(panel, "Run this command?")
    await command.filter({ hasText: "rm -rf build" }).waitFor({ timeout: STEP_MS })
    assert.equal(await questions.count(), 1, "one question is drawn at a time")
    await questions.getByRole("button", { name: "Details" }).click({ timeout: STEP_MS })
    await questions.getByLabel("Details").first().waitFor({ timeout: STEP_MS })

    await readyToAllow(panel, "Run this command?")
    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["Listed again."] }, { do: "end" }],
    })
    const words = "list it again after that"
    const beforeWords = await seen()
    await type(words)
    const { permissions: open } = await waitFor(
      () => client.sessions.get({ sessionId: conversationId }),
      (view) => view.pending.some((message) => message.text === words),
      abort,
      "the words to wait at the gateway",
    )
    assert.equal(open.length, 1, "typed words leave the question waiting")
    await command.filter({ hasText: "rm -rf build" }).waitFor({ timeout: STEP_MS })
    await questions.getByRole("button", { name: "Not now" }).click({ timeout: STEP_MS })
    const { turn } = await waitForTurn(
      client,
      conversationId,
      before,
      asked,
      abort,
      "the turn whose second question was turned down to end",
    )
    const reply = replyText(turn)
    assert.ok(reply.includes("Build listed."), "the allowed command ran")
    assert.ok(reply.includes("Build kept."), "the press turned the command down")
    assert.equal(reply.includes("Build cleared."), false)
    const { turn: next } = await waitForTurn(
      client,
      conversationId,
      beforeWords,
      words,
      abort,
      "the agent to answer the words",
    )
    assert.ok(replyText(next).includes("Listed again."))
    await questions.waitFor({ state: "detached", timeout: STEP_MS })

    await agent.queueTurn({
      steps: [asksToRun("npm test", "Tests ran.", "Tests skipped."), { do: "end" }],
    })
    await type("run the tests")
    await command.filter({ hasText: "npm test" }).waitFor({ timeout: STEP_MS })
    const { permissions } = await waitFor(
      () => client.sessions.get({ sessionId: conversationId }),
      (view) => view.permissions.length > 0,
      abort,
      "the last question to wait",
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
    await panel.getByText("Tests skipped.").first().waitFor({ timeout: STEP_MS })
  })
}

export async function asksAgainAfterAMissedQuestion(
  context: CheckContext,
  browser: "chromium" | "webkit",
): Promise<void> {
  assert.ok(context.world.gateway)
  setReviewWaitSeconds(context.world.gateway.namespace, 8)
  await context.world.server.restart()
  await inThePanel(context, browser, "Missed question chat", async (chat) => {
    const { client, agent, conversationId, panel, type } = chat
    await agent.queueTurn({
      steps: [asksToRun("npm test", "Tests ran.", "Tests skipped."), { do: "end" }],
    })
    await type(`run the tests of ${LONG_LINK}`)
    await panel.locator(".question-dock").waitFor({ timeout: STEP_MS })
    const skipped = panel.locator("[data-skipped-question]")
    await skipped.waitFor({ timeout: STEP_MS })
    assert.match(
      (await skipped.innerText()).replace(/\s+/g, " "),
      /^Not answered: npm test/,
    )
    await panel.locator(".question-dock").waitFor({ state: "detached", timeout: STEP_MS })

    await agent.queueTurn({
      steps: [asksToRun("npm test", "Tests ran.", "Tests skipped."), { do: "end" }],
    })
    const sent = panel.locator('[data-slot="chat-message"][data-tone="sent"]')
    const link = sent.last().getByRole("link")
    assert.ok(
      await link.evaluate((drawn) => {
        const edge = drawn.closest('[data-slot="chat-message"]')?.getBoundingClientRect()
        return !!edge && drawn.getBoundingClientRect().right <= edge.right
      }),
      "a long link stays inside its message",
    )
    const before = await sent.count()
    const again = skipped.getByRole("button", { name: "Ask again" })
    await again.click({ timeout: STEP_MS })
    await allowInPanel(panel, "Run this command?")
    await panel.getByText("Tests ran.").first().waitFor({ timeout: STEP_MS })
    assert.equal(await again.count(), 0, "an older missed question offers nothing")
    assert.equal(await sent.count(), before, "asking again shows no message")
    const { messages } = await client.sessions.get({ sessionId: conversationId })
    assert.equal(messages.at(-1)?.userText, "")
    const told = (await agent.frames())
      .flatMap(({ frame }) => promptTexts(frame))
      .filter((text) => text.includes("[Missed questions]"))
      .join("\n")
    assert.match(told, /did not see these permission questions/)
    assert.match(told, /npm test/)
  })
}

const choice = (panel: Page, name: string) =>
  panel.locator(".ask-card").getByRole("button", { name, disabled: false })

export async function answersQuestionsOnTheMessageBox(
  context: CheckContext,
  browser: "chromium" | "webkit",
): Promise<void> {
  const { abort } = context
  await inThePanel(
    context,
    browser,
    "Agent questions chat",
    async ({ client, agent, conversationId, panel, type }) => {
      const seen = async () => {
        const view = await client.sessions.get({ sessionId: conversationId })
        return new Set(view.messages.map((message) => message.turnId))
      }
      const card = panel.locator(".ask-card")
      const waiting = panel.getByText("Waiting for your answer")
      const working = panel.locator('[data-slot="chat-typing-indicator"]')

      await agent.queueTurn({
        steps: [
          {
            do: "question",
            message: "Three things before I plan it",
            fields: [
              {
                key: "day",
                prompt: "Which day?",
                options: [
                  { value: "sat", label: "Saturday" },
                  { value: "sun", label: "Sunday" },
                ],
              },
              {
                key: "place",
                prompt: "Where to?",
                options: [
                  { value: "sea", label: "The sea" },
                  { value: "hills", label: "The hills" },
                ],
              },
              {
                key: "food",
                prompt: "What to eat?",
                options: [
                  { value: "soup", label: "Soup" },
                  { value: "pie", label: "Pie" },
                ],
              },
            ],
            save: "asked",
          },
          { do: "text", chunks: ["You chose: ", "${asked}"] },
          { do: "end" },
        ],
      })
      const asking = "plan the weekend"
      const before = await seen()
      await type(asking)
      await choice(panel, "Saturday").waitFor({ timeout: STEP_MS })
      await waiting.waitFor({ timeout: STEP_MS })
      assert.equal(await working.count(), 0, "nothing looks at work while it waits")
      assert.equal(await panel.locator(".ask-deck-behind").count(), 2)
      await choice(panel, "Sunday").click({ timeout: STEP_MS })
      await choice(panel, "The hills").waitFor({ timeout: STEP_MS })
      await panel.locator(`${PANEL_COMPOSER}:focus`).waitFor({ timeout: STEP_MS })
      await choice(panel, "The hills").focus({ timeout: STEP_MS })
      await panel.keyboard.press("Enter")
      await choice(panel, "Pie").waitFor({ timeout: STEP_MS })
      await type("b")
      await choice(panel, "Send").waitFor({ timeout: STEP_MS })
      await panel.keyboard.press("Enter")
      const { turn } = await waitForTurn(
        client,
        conversationId,
        before,
        asking,
        abort,
        "the three answered questions to reach the agent",
      )
      const reply = replyText(turn)
      assert.match(reply, /sun/)
      assert.match(reply, /hills/)
      assert.match(reply, /pie/)
      await card.waitFor({ state: "detached", timeout: STEP_MS })
      await waiting.waitFor({ state: "detached", timeout: STEP_MS })
      const kept = panel.locator("[data-answered-question]")
      const picks = ["BSunday, picked", "BThe hills, picked", "BPie, picked"]
      await kept.waitFor({ timeout: STEP_MS })
      assert.deepEqual(await kept.locator("li").allTextContents(), picks)
      await kept.getByRole("button").click({ timeout: STEP_MS })
      assert.deepEqual(
        await kept.locator("li").allTextContents(),
        ["ASaturday", "AThe sea", "ASoup"].flatMap((other, at) => [other, picks[at]]),
      )

      await context.world.server.restart()
      const saved = await waitFor(
        async () =>
          (await context.people.owner.app()).sessions.get({
            sessionId: conversationId,
          }),
        (view) =>
          view.messages.some((message) =>
            message.parts.some((part) => part.answered?.choices.length === 3),
          ),
        abort,
        "the answered questions to be read back after a restart",
      )
      assert.ok(saved)
      await kept.waitFor({ timeout: STEP_MS })
      assert.equal((await panel.locator(PANEL_COMPOSER).innerText()).trim(), "")
    },
    "claude",
  )
}
