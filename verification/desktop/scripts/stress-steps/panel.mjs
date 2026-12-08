import { css, keys } from "../lib/selectors.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { chatTabs } from "../lib/stress-shared/desktop.mjs"
import replyStep from "./reply.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "panels",
  default: 1,
  what: "times the right panel is opened with ⌥⌘B beside a conversation, a message sent, expanded for that chat alone (its own tabs or note, no chat tabs; ⌘N docks it and the new session opens in sight), left with Escape, then closed",
  shuffled: 290,
}

export default async function panelStep(run, step, failures) {
  await run.exclusive(async () => {
    const page = run.page
    const panel = page.locator("#workspace-panel")
    const grid = () =>
      page.evaluate(
        () =>
          document.querySelector(".split-panes-grid")?.getBoundingClientRect().right ?? 0,
      )
    const before = await grid()
    await page.keyboard.press("Meta+Alt+KeyB")
    const opened = await waitFor(
      async () => (await panel.getAttribute("aria-hidden")) === null,
      3000,
    )
    if (!opened) {
      failures.push("⌥⌘B did not open the right panel")
      return
    }
    await page.waitForTimeout(500)
    // The panes give the panel its room; the conversation still takes a message.
    const beside = await grid()
    if (!(beside < before - 100))
      failures.push(`the panes did not make room for the panel: ${before} → ${beside}`)
    await replyStep(run, step, failures)
    await page.getByRole("button", { name: "Expand Panel" }).click()
    if (
      !(await waitFor(
        async () => (await panel.getAttribute("data-maximized")) !== null,
        2000,
      ))
    )
      failures.push("Expand Panel did not maximize it")
    await expandedForItsChat(run, failures)
    await page.getByRole("button", { name: "Expand Panel" }).click()
    if (
      !(await waitFor(
        async () => (await panel.getAttribute("data-maximized")) !== null,
        2000,
      ))
    )
      failures.push("Expand Panel did not maximize it again")
    await page.keyboard.press("Escape")
    if (
      !(await waitFor(
        async () => (await panel.getAttribute("data-maximized")) === null,
        2000,
      ))
    )
      failures.push("Escape did not restore the maximized panel")
    await page.keyboard.press("Meta+Alt+KeyB")
    if (
      !(await waitFor(
        async () => (await panel.getAttribute("aria-hidden")) === "true",
        3000,
      ))
    )
      failures.push("⌥⌘B did not close the right panel")
    await page.waitForTimeout(500)
    const after = await grid()
    if (Math.abs(after - before) > 1)
      failures.push(`the panes did not take the panel's room back: ${before} → ${after}`)
  })
}

/**
 * The expanded right panel is the chat in front's: its own tabs, or with
 * nothing open its note, no tab strip for the chats and no toggles for the
 * columns it covers. ⌘N docks it before the new session opens, so the
 * session is in front, in sight — never under the panel. The chat is
 * brought back, docked.
 */
async function expandedForItsChat(run, failures) {
  const page = run.page
  if (await chatTabs(page)) failures.push("the window draws a tab strip for the chats")
  const panel = page.locator("#workspace-panel")
  if (
    !(await panel.locator("[data-panel-empty], .workspace-panel-tabs").count()) ||
    ((await panel.locator("[data-panel-empty]").count()) &&
      (await panel.innerText()).trim() !== "Nothing open")
  )
    failures.push(
      `the expanded panel shows neither its tabs nor its note: "${await panel.innerText()}"`,
    )
  if (await page.locator(`${css.titlebar} [aria-controls="workspace-sidebar"]`).count())
    failures.push("the expanded panel's titlebar offers the sidebar it covers")
  await page.keyboard.press(keys.newSession)
  const docked = await waitFor(
    async () => (await page.locator("#workspace-panel[data-maximized]").count()) === 0,
    2000,
  )
  if (!docked) failures.push("⌘N left the panel expanded over the new session")
  const home = page.locator(`${css.focusedPane} ${css.paneHome}`)
  await home.locator(css.field).waitFor({ timeout: 15_000 })
  if (await home.evaluate((node) => node.closest("[inert]") !== null))
    failures.push("the new session opened under the panel")
  await openStressConversation(page, run.main.id, run.main.title)
}
