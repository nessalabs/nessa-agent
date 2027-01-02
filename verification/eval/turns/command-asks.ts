import type { Locator, Page } from "playwright"
import type { PersonClient } from "../src/index.ts"
import { waitFor } from "../src/index.ts"
import { chat } from "./pages/chat.ts"
import { STEP_MS } from "./turns.ts"

export const asksToRun = (command: string) => ({
  do: "permission",
  title: command,
  kind: "execute",
  rawInput: { command },
  allow: [{ do: "text", chunks: [`Ran ${command}. `] }],
  deny: [{ do: "text", chunks: [`Skipped ${command}. `] }],
})

export async function answerOnCard(
  client: PersonClient,
  page: Page,
  sessionId: string,
  answer: string | { readonly more: string },
  abort: AbortSignal,
  look: (card: Locator, reviewId: string) => Promise<void> = async () => {},
): Promise<void> {
  const name = typeof answer === "string" ? answer : answer.more
  const open = async () =>
    (await client.sessions.get({ sessionId })).permissions?.[0]?.reviewId
  const reviewId = await waitFor(
    open,
    (found) => found !== undefined,
    abort,
    `the question to answer with ${name}`,
  )
  const card = page.locator(chat.reviewCard(reviewId!)).first()
  const button = card.getByRole("button", {
    name: typeof answer === "string" ? name : "More answers",
    exact: true,
  })
  await button.waitFor({ state: "visible", timeout: STEP_MS })
  await look(card, reviewId!)
  await button.click({ timeout: STEP_MS })
  if (typeof answer !== "string")
    await page.getByRole("menuitem", { name, exact: true }).click({ timeout: STEP_MS })
  await waitFor(
    open,
    (found) => found !== reviewId,
    abort,
    `the question to close after ${name}`,
  )
}
