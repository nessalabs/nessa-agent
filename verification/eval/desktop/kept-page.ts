import assert from "node:assert/strict"
import type { CheckContext } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { STEP_MS } from "../turns/turns.ts"
import { openPageChat, showPage } from "./page-chat.ts"
import { openPanel } from "./panel.ts"
import { publish, say, writeFile } from "./steps/artifacts.ts"

const TITLE = "Tempo tapper"
const tapper = `<!doctype html>
<h1>Tempo</h1>
<button id="count" onclick="this.textContent = Number(this.textContent) + 1">0</button>`

export async function keepAPage(
  context: CheckContext,
  engine: "chromium" | "webkit",
  closeKeys: string,
) {
  const chat = await openPageChat(context, engine)
  const { client, conversationId, window, panel, errors, ask, view } = chat
  const card = panel.locator("[data-view]").filter({ hasText: TITLE })
  const keep = card.getByRole("button", { name: "Keep", exact: true })
  const dot = panel.getByRole("tab", { name: TITLE })
  const kept = panel.getByRole("tabpanel", { name: TITLE })
  const composer = panel.getByRole("textbox", { name: "Message" })
  const count = kept
    .locator("iframe")
    .contentFrame()
    .locator("iframe")
    .contentFrame()
    .locator("#count")
  const counts = (wanted: string) =>
    waitFor(
      () => count.textContent({ timeout: STEP_MS }),
      (text) => text === wanted,
      context.abort,
      `the kept page to count ${wanted}`,
    )
  const gone = { state: "hidden", timeout: STEP_MS } as const
  const there = { state: "visible", timeout: STEP_MS } as const

  try {
    await ask("make me a tempo tapper", [
      writeFile("outputs/tempo.html", tapper),
      publish("outputs/tempo.html"),
      say("Made it."),
    ])
    const artifactId = (await view()).artifacts[0]?.artifactId
    assert.ok(artifactId)
    await ask("show it", [showPage(artifactId, TITLE), say("There it is.")])

    await keep.click({ timeout: STEP_MS })
    await card.getByRole("button", { name: "Kept" }).waitFor(there)
    await dot.click({ timeout: STEP_MS })
    await counts("0")
    await count.click({ timeout: STEP_MS })
    await counts("1")
    assert.equal(await kept.getByRole("button", { name: "Done" }).count(), 0)
    assert.equal(await composer.isVisible(), false)
    const frame = await kept.locator("iframe").boundingBox()
    assert.ok((frame?.height ?? 0) > 500, JSON.stringify(frame))

    await panel.getByRole("tab", { selected: true }).focus()
    await panel.keyboard.press(closeKeys)
    await composer.waitFor(there)
    await keep.waitFor(gone)
    await card.getByRole("button", { name: "Kept" }).waitFor(there)
    for (const leave of ["Messages", "New conversation"]) {
      await dot.click({ timeout: STEP_MS })
      await kept.waitFor(there)
      await panel.getByRole("button", { name: leave }).click({ timeout: STEP_MS })
      await kept.waitFor(gone)
    }
    await panel
      .getByRole("tab", { name: chat.title })
      .press("Enter", { timeout: STEP_MS })
    await dot.click({ timeout: STEP_MS })
    await counts("0")

    const next = await openPanel(window, context.world.gateway, chat.title)
    await next.panel.getByRole("tab", { name: TITLE }).waitFor(there)
    await kept.waitFor(there)
    await panel.getByTitle(`Close ${TITLE} (Delete)`).click({ timeout: STEP_MS })
    await dot.waitFor(gone)
    await next.panel.getByRole("tab", { name: TITLE }).waitFor(gone)
    await next.panel.close()
    await composer.waitFor(there)

    await keep.click({ timeout: STEP_MS })
    await dot.click({ timeout: STEP_MS })
    await counts("0")
    await client.artifacts.delete({ artifactId })
    await dot.waitFor(gone)
    await composer.waitFor(there)
    const { messages } = await client.sessions.get({ sessionId: conversationId })
    assert.ok(messages.length > 0)
    assert.deepEqual([...errors, ...next.errors], [])
  } finally {
    await chat.close()
  }
}
