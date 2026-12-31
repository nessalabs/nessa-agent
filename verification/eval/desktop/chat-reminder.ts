import assert from "node:assert/strict"
import type { Page } from "playwright"
import { newChat, sendText } from "../src/client-steps.ts"
import { waitFor, type CheckContext } from "../src/index.ts"
import { loadAgain, openWindow, type Engine } from "./browser-bookmark.ts"

const ASIDE = "Fix the sign-in page"
const OTHER = "Write the release notes"

const groups = (page: Page) =>
  page.locator(".project-chats-group").evaluateAll((all) =>
    all.map((group) => {
      const titles = [...group.querySelectorAll(".desktop-list-row-label")]
      return [group.ariaLabel, ...titles.map((each) => each.textContent)].join(": ")
    }),
  )

const rowOf = (page: Page, title: string) =>
  page
    .locator(".project-chats-item")
    .filter({ has: page.getByText(title, { exact: true }) })

async function remindOf(page: Page, title: string): Promise<void> {
  await rowOf(page, title).hover()
  await rowOf(page, title).getByRole("button", { name: "Remind me" }).click()
}

async function showChats(page: Page): Promise<void> {
  await page.locator(".issues-side .issues-side-new").click()
  await page
    .locator(".project-new-tab")
    .getByRole("button", { name: /^Chats/ })
    .click()
  await page.getByRole("heading", { name: "Chats", exact: true }).waitFor()
}

export async function chatReminder(engine: Engine, context: CheckContext): Promise<void> {
  const { people, world, abort } = context
  const client = await people.owner.app()
  const agent = world.agent("codex")
  const chats: string[] = []
  for (const said of [ASIDE, OTHER]) {
    const { sessionId } = await newChat(client, { agent: agent.kind })
    await sendText(client, sessionId, said)
    chats.push(sessionId)
  }
  const opened = await openWindow(engine, context)
  const { page } = opened
  const kept = async () => (await client.window.listReminders({})).items
  const show = (want: readonly string[], what: string) =>
    waitFor(
      () => groups(page),
      (now) => now.join() === want.join(),
      AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
      `${what}: ${want.join(" | ")}`,
    )

  await showChats(page)
  await show([`Earlier: ${OTHER}: ${ASIDE}`], "both chats")

  await remindOf(page, ASIDE)
  await page.getByRole("menuitem", { name: /^Tomorrow/ }).click()
  await show([`Set aside: ${ASIDE}`, `Earlier: ${OTHER}`], "a chat set aside")
  await page.getByText(/^Set aside until Tomorrow, 9:00/).waitFor()
  const [first] = await kept()
  assert.equal(first?.sessionId, chats[0])
  assert.ok(first.untilMs)
  await page.getByRole("button", { name: "Undo" }).click()
  await show([`Earlier: ${OTHER}: ${ASIDE}`], "Undo brings it back")
  await waitFor(kept, (items) => items.length === 0, abort, "the gateway to forget it")

  await remindOf(page, ASIDE)
  await page.getByRole("menuitem", { name: "Pick a time…" }).click()
  const dialog = page.getByRole("dialog", { name: "Remind me" })
  await dialog.getByRole("button", { name: "Next month" }).click()
  const month = await dialog.getByText(/^[A-Z][a-z]+ \d{4}$/).textContent()
  await dialog.getByRole("button", { name: /\b15$/ }).first().click()
  const time = dialog.getByRole("textbox", { name: "Time" })
  await time.fill("soon")
  await dialog.getByText("Type a time such as 9:30 am").waitFor()
  assert.ok(await dialog.getByRole("button", { name: "Set reminder" }).isDisabled())
  await time.fill("5:45 pm")
  await dialog.getByRole("button", { name: "Set reminder" }).click()
  await dialog.waitFor({ state: "detached" })
  await show([`Set aside: ${ASIDE}`, `Earlier: ${OTHER}`], "a picked time")
  const picked = new Date(`15 ${month} 17:45`)
  assert.equal((await kept())[0]?.untilMs, picked.getTime())

  await loadAgain(page)
  await showChats(page)
  await show([`Set aside: ${ASIDE}`, `Earlier: ${OTHER}`], "still so after a reload")

  await client.window.setReminder({ sessionId: chats[0], untilMs: 1 })
  await show([`Reminders: ${ASIDE}`, `Earlier: ${OTHER}`], "due, set by another device")
  await page.getByRole("button", { name: "Open", exact: true }).click()
  await page.getByText("Mock reply.").last().waitFor()
  assert.equal(await page.locator(".project-chats").count(), 0, "the chat is in front")
  assert.equal((await kept()).length, 1, "opening it is not an answer")

  await sendText(client, chats[0], "carry on")
  await waitFor(kept, (items) => items.length === 0, abort, "the message to clear it")
  await showChats(page)
  await show([`Earlier: ${ASIDE}: ${OTHER}`], "an answered chat is back")
  assert.deepEqual(opened.errors(), [])
}
