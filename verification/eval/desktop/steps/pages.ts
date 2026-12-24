import assert from "node:assert/strict"
import type { Page } from "playwright"
import { waitFor } from "../../src/index.ts"
import type { PersonClient } from "../../src/index.ts"
import { answerReviewCard } from "../../turns/pages/chat.ts"
import type { PagesCloud } from "../pages-cloud.ts"

export async function askToPublish({
  cloud,
  client,
  page,
  chat,
  text,
  answer,
  abort,
}: {
  readonly cloud: PagesCloud
  readonly client: PersonClient
  readonly page: Page
  readonly chat: string
  readonly text: string
  readonly answer: "allow" | "deny"
  readonly abort: AbortSignal
}): Promise<string> {
  const before = new Set(
    (await client.calls.sessions.get({ conversationId: chat })).messages.map(
      (each) => each.executionId,
    ),
  )
  const switches = cloud.switches.length
  const field = page.getByRole("textbox", { name: "Message" }).first()
  await field.fill(text)
  await page.getByRole("button", { name: "Send" }).first().click()
  await waitFor(
    async () =>
      (await client.calls.sessions.get({ conversationId: chat })).permissions?.length ??
      0,
    (open) => open === 1,
    abort,
    "the publish card to open",
  )
  assert.equal(cloud.switches.length, switches, "nothing goes live before the answer")
  await answerReviewCard(client, page, chat, answer, abort)
  const settled = await waitFor(
    () => client.calls.sessions.get({ conversationId: chat }),
    (view) =>
      view.messages.some(
        (each) => !before.has(each.executionId) && each.status === "completed",
      ),
    abort,
    `the turn "${text}" to complete`,
  )
  return settled.messages
    .filter((each) => !before.has(each.executionId))
    .flatMap((each) => each.parts ?? [])
    .map((part) => part.text ?? "")
    .join("")
}
