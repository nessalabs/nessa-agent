import assert from "node:assert/strict"
import type { CheckContext } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { sendText } from "../src/client-steps.ts"
import { chat, openChat } from "../turns/pages/chat.ts"
import { STEP_MS, seedConversation, waitForTurn } from "../turns/turns.ts"

const ASK = {
  question: "Where should the rate limit be counted?",
  choices: [
    { label: "In the gateway", consequence: "One counter per client." },
    { label: "At the proxy", consequence: "The gateway never sees them." },
  ],
  recommended: 0,
  reason: "One place to change.",
}

export async function answersOnTheMessageBox(
  { world, people, abort }: CheckContext,
  browser: "chromium" | "webkit",
): Promise<void> {
  const client = await people.owner.app()
  const codex = world.agent("codex")
  const { conversationId } = await seedConversation(
    client,
    (turn) => codex.queueTurn(turn),
    "codex",
    "chat that asks where to count",
    abort,
  )
  const seen = async () =>
    new Set(
      (await client.sessions.get({ sessionId: conversationId })).messages.map(
        (each) => each.turnId,
      ),
    )
  await codex.queueTurn({
    steps: [
      {
        do: "tool",
        title: "Ask owner for a decision",
        call: { server: "nessa-agents", tool: "ask_owner", arguments: ASK },
        save: "asked",
      },
      { do: "text", chunks: ["Waiting on your decision."] },
      { do: "end" },
    ],
  })
  const before = await seen()
  const prompt = "ask where to count"
  await sendText(client, conversationId, prompt)
  await waitForTurn(client, conversationId, before, prompt, abort, "the ask turn")

  const window = await people.owner.window(browser, { host: "desktop" })
  try {
    const { page } = window
    await openChat(page, conversationId)
    const dock = page.locator(chat.dock)
    const card = dock.locator(".desktop-composer [data-owner-ask]")
    await card
      .locator('.ask-card-option[aria-disabled="false"]')
      .first()
      .waitFor({ state: "visible", timeout: STEP_MS })
    assert.ok((await card.innerText()).includes(ASK.question))

    await codex.queueTurn({
      steps: [{ do: "text", chunks: ["At the proxy, then."] }, { do: "end" }],
    })
    const asked = await seen()
    const field = dock.getByRole("textbox", { name: "Message" })
    await field.fill("b")
    await card
      .locator(".ask-card-option[data-named]", { hasText: "At the proxy" })
      .waitFor({ state: "visible", timeout: STEP_MS })
    await field.press("Enter")
    await waitForTurn(
      client,
      conversationId,
      asked,
      "At the proxy",
      abort,
      "the picked option to reach the agent",
    )
    await card.waitFor({ state: "detached", timeout: STEP_MS })
    const conversation = page.locator(".workspace-conversation")
    const answer = conversation.locator("[data-answer]")
    const picked = answer.locator("li[data-picked]", { hasText: "At the proxy" })
    await picked.waitFor({ state: "visible", timeout: STEP_MS })
    assert.equal(await answer.locator("li").count(), 1)
    assert.equal(
      await conversation
        .locator(".workspace-bubble", { hasText: "At the proxy" })
        .count(),
      0,
    )
    await answer.getByRole("button", { name: ASK.question }).click()
    await answer
      .locator("li", { hasText: "In the gateway" })
      .waitFor({ state: "visible", timeout: STEP_MS })
    const outcome = await waitFor(
      async () =>
        (await client.sessions.listDecisions({ sessionId: conversationId })).items[0]
          ?.outcome,
      (found) => found?.state === "decided",
      abort,
      "the decision to be settled",
    )
    assert.equal(outcome?.state === "decided" ? outcome.choice : undefined, 1)
    await page.reload()
    await openChat(page, conversationId)
    await picked.waitFor({ state: "visible", timeout: STEP_MS })
    assert.equal(await answer.count(), 1)
    assert.deepEqual(window.errors(), [])
  } finally {
    await window.close()
  }
}
