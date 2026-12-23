import assert from "node:assert/strict"
import type { FileChooser, Locator, Page } from "playwright"
import type { AgentHandle, PersonClient } from "../../src/api.ts"
import { macUserAgent } from "../../../../src/desktop/model/keyboard.ts"
import { waitFor } from "../../src/index.ts"
import { chatRow } from "./rows.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

export const LIGHTS_END = 76

export const MAC_USER_AGENT =
  "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36"

export async function commandKey(page: Page): Promise<"Meta" | "Control"> {
  return macUserAgent(await page.evaluate(() => navigator.userAgent)) ? "Meta" : "Control"
}

export async function titlebarStart(
  page: Page,
): Promise<{ readonly inset: number; readonly control: number }> {
  return page.evaluate(() => {
    const frame = document.querySelector(".workspace-window")
    if (!frame) return { inset: Number.NaN, control: Number.NaN }
    const probe = document.createElement("div")
    probe.style.cssText =
      "position:absolute;visibility:hidden;width:var(--desktop-window-controls-inset)"
    frame.append(probe)
    const inset = probe.getBoundingClientRect().width
    probe.remove()
    const control =
      document.querySelector(".workspace-titlebar button")?.getBoundingClientRect()
        .left ?? Number.NaN
    return { inset, control }
  })
}

export async function assertSidebarOnTheRow(page: Page, when: string): Promise<void> {
  const read = await page.evaluate(() => {
    const side = document.querySelector(".workspace-sidebar")
    if (!side) return null
    const probe = document.createElement("div")
    probe.style.cssText =
      "position:absolute;visibility:hidden;height:var(--desktop-row-height);" +
      "width:var(--desktop-row-icon);font-size:var(--desktop-row-text)"
    side.append(probe)
    const row = {
      height: probe.getBoundingClientRect().height,
      icon: probe.getBoundingClientRect().width,
      text: Number.parseFloat(getComputedStyle(probe).fontSize),
    }
    probe.remove()
    const shown = (element: Element) => element.getBoundingClientRect().height > 0
    const rows = Array.from(
      side.querySelectorAll(
        '[data-slot="sidebar-menu-item-row"] > [data-size], .workspace-section-head',
      ),
    ).filter(shown)
    const controls = Array.from(
      side.querySelectorAll('[data-slot="sidebar-menu-item-row"] > [data-size]'),
    ).filter(shown)
    const icons = Array.from(side.querySelectorAll(".workspace-row-icon svg")).filter(
      shown,
    )
    return {
      row,
      heights: [...new Set(rows.map((each) => each.getBoundingClientRect().height))],
      texts: [
        ...new Set(
          controls.map((each) => Number.parseFloat(getComputedStyle(each).fontSize)),
        ),
      ],
      icons: [
        ...new Set(
          icons.flatMap((each) => {
            const box = each.getBoundingClientRect()
            return [box.width, box.height]
          }),
        ),
      ],
    }
  })
  const only = (list: readonly number[], value: number) =>
    list.length > 0 && list.every((each) => Math.abs(each - value) <= 0.01)
  assert.ok(
    read !== null &&
      read.row.height >= 32 &&
      read.row.icon >= 16 &&
      read.row.text >= 14 &&
      only(read.heights, read.row.height) &&
      only(read.texts, read.row.text) &&
      only(read.icons, read.row.icon),
    `${when} the sidebar's rows are not the one row: ${JSON.stringify(read)}`,
  )
}

export async function createChatInWindow(
  page: Page,
  client: PersonClient,
  agent: AgentHandle,
  promptText: string,
  replyText: string,
  abort: AbortSignal,
): Promise<string> {
  await agent.queueTurn({
    steps: [{ do: "text", chunks: [replyText] }, { do: "end" }],
  })
  const created = await newChat(client, { agent: agent.kind })
  await sendText(client, created.conversationId, promptText)
  await waitFor(
    async () => {
      const view = await client.calls.sessions.get({
        conversationId: created.conversationId,
      })
      return (
        view.messages.at(-1)?.status === "completed" &&
        JSON.stringify(view.messages).includes(replyText)
      )
    },
    (done) => done,
    abort,
    `chat ${created.conversationId} to complete with ${replyText}`,
  )
  const row = chatRow(page, created.conversationId).first()
  await waitFor(
    () => row.count(),
    (count) => count > 0,
    abort,
    `chat row ${created.conversationId} to appear`,
  )
  await row.click()
  await waitFor(
    () => page.getByText(replyText).count(),
    (count) => count > 0,
    abort,
    `reply "${replyText}" to show in window`,
  )
  return created.conversationId
}

export async function sendAndExpectReply(
  page: Page,
  agent: AgentHandle,
  promptText: string,
  replyText: string,
  abort: AbortSignal,
): Promise<void> {
  await agent.queueTurn({
    steps: [{ do: "text", chunks: [replyText] }, { do: "end" }],
  })
  const field = page.getByRole("textbox", { name: "Message" }).first()
  await waitFor(
    () => field.isVisible(),
    (visible) => visible,
    abort,
    "composer field to be visible",
  )
  await field.fill(promptText)
  await page.getByRole("button", { name: "Send" }).first().click()
  await waitFor(
    () => page.getByText(replyText).count(),
    (count) => count > 0,
    abort,
    `reply "${replyText}" to appear in window`,
  )
}

export async function openFilePicker(
  page: Page,
  container: Locator,
): Promise<FileChooser> {
  const attachButton = container.getByRole("button", {
    name: "Attach files",
    exact: true,
  })
  if ((await attachButton.count()) > 0 && (await attachButton.first().isVisible())) {
    const [chooser] = await Promise.all([
      page.waitForEvent("filechooser"),
      attachButton.first().click(),
    ])
    return chooser
  }
  await container.getByRole("button", { name: "More", exact: true }).first().click()
  const [chooser] = await Promise.all([
    page.waitForEvent("filechooser"),
    page.getByRole("menuitem", { name: "Attach files", exact: true }).click(),
  ])
  return chooser
}
