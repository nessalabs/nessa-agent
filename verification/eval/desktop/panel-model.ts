import assert from "node:assert/strict"
import type { CheckContext } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { listedModels, otherModel } from "../turns/pages/listed-models.ts"
import { STEP_MS, replyText, waitForTurn } from "../turns/turns.ts"
import { allowInPanel, asksToRun, inThePanel } from "./panel-questions.ts"

export async function picksAModelInThePanel(
  context: CheckContext,
  browser: "chromium" | "webkit",
): Promise<void> {
  const { abort } = context
  await inThePanel(context, browser, "Panel model chat", async (chat) => {
    const { client, agent, conversationId, panel, type } = chat
    const read = () => client.sessions.get({ sessionId: conversationId })
    const seen = async () =>
      new Set((await read()).messages.map((message) => message.turnId))
    const runs = async () => (await read()).runtime?.model
    const listed = await listedModels(client)
    const started = await runs()
    const current = listed.find(
      (model) => model.agent === "codex" && model.modelId === started,
    )
    const target = otherModel(listed, current)
    assert.ok(current && target, "the gateway must list two models for the agent")
    const tabs = panel.locator('.nessa-panel [role="tab"]')
    const openTabs = await tabs.count()
    const picker = panel.getByRole("button", { name: /^Model: / })

    await agent.queueTurn({
      steps: [asksToRun("ls build", "Build listed.", "Build unlisted."), { do: "end" }],
    })
    const first = "list the build"
    const beforeFirst = await seen()
    await type(first)
    await panel.locator(".question-dock").waitFor({ timeout: STEP_MS })

    await picker.click({ timeout: STEP_MS })
    await panel
      .getByRole("option", { name: target.displayName })
      .first()
      .click({ timeout: STEP_MS })
    await panel
      .getByRole("button", { name: `Model: ${target.displayName}`, exact: true })
      .waitFor({ timeout: STEP_MS })
    const pending = panel.locator("[data-pending-model-switch]")
    const pendingText = await pending.innerText({ timeout: STEP_MS })
    assert.ok(pendingText.includes(current.displayName), pendingText)
    assert.ok(pendingText.includes(target.displayName), pendingText)
    assert.equal(await tabs.count(), openTabs, "a pick opens no tab")
    assert.equal(await runs(), current.modelId, "a pick alone changes nothing")

    const second = "say which model this is"
    const waiting = panel.locator("[data-message-waiting]")
    await type(second)
    await waiting.waitFor({ timeout: STEP_MS })
    await waiting.getByRole("button", { name: "Take back" }).click({ timeout: STEP_MS })
    await waiting.waitFor({ state: "detached", timeout: STEP_MS })
    await panel.keyboard.press("Enter")
    await waiting.waitFor({ timeout: STEP_MS })
    assert.equal((await read()).pending.length, 0, "the message waits in the panel")

    await agent.queueTurn({
      steps: [
        { do: "text", chunks: ["Ran on model: ", "${configuration.model}"] },
        { do: "end" },
      ],
    })
    const beforeSecond = new Set([...(await seen())])
    await allowInPanel(panel, "Run this command?")
    await waitForTurn(
      client,
      conversationId,
      beforeFirst,
      first,
      abort,
      "the running turn to end",
    )
    const { turn } = await waitForTurn(
      client,
      conversationId,
      beforeSecond,
      second,
      abort,
      "the waiting message to run on the picked model",
    )
    assert.ok(replyText(turn).includes(`Ran on model: ${target.modelId}`))
    await waitFor(runs, (model) => model === target.modelId, abort, "the chat to move")
    await waiting.waitFor({ state: "detached", timeout: STEP_MS })
    await panel
      .getByText(`Ran on model: ${target.modelId}`)
      .first()
      .waitFor({ timeout: STEP_MS })
    await pending.waitFor({ state: "detached", timeout: STEP_MS })
    assert.equal(await tabs.count(), openTabs)
  })
}
