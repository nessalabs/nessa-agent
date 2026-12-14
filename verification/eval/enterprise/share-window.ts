import type { Locator, Page } from "playwright"
import { waitFor } from "../src/wait.ts"

const UI_TIMEOUT_MS = 30_000

export const lookAgain = (page: Page) =>
  page.evaluate(() => window.dispatchEvent(new Event("focus")))

export async function clickSharedWithYou(
  page: Page,
  timeout = 5_000,
): Promise<string | null> {
  const landed = await page
    .locator(".shared-with-you-entry")
    .click({ timeout })
    .then(
      () => true,
      () => false,
    )
  if (landed) return null
  const dialog = page.locator('[data-slot="dialog"]').first()
  const text = (await dialog.isVisible()) ? await dialog.innerText().catch(() => "") : ""
  return text
    ? `a dialog covers Shared with you: ${JSON.stringify(text)}`
    : "Shared with you cannot be clicked"
}

export async function openSharedChat(
  page: Page,
  conversationId: string,
  access: "read" | "comment" | "use",
  abort: AbortSignal,
): Promise<Locator> {
  await lookAgain(page)
  const entry = page.locator(".shared-with-you-entry")
  await entry.waitFor({ timeout: UI_TIMEOUT_MS })
  const chat = page.locator("[data-pane-key][data-pane-focused] .workspace-conversation")
  const at = page.locator(
    `[data-pane-key][data-pane-focused] .workspace-conversation[data-viewer="${access}"]`,
  )
  const list = page.locator("[data-shared-with-you]")
  await waitFor(
    async () => {
      if ((await at.count()) > 0 && !(await list.isVisible())) return true
      await lookAgain(page)
      const blocked = await clickSharedWithYou(page)
      if (blocked) return false
      await page
        .locator(`[data-shared-row="conversation:${conversationId}"]`)
        .click({ timeout: 5_000 })
        .catch(() => {})
      return (await at.count()) > 0 && !(await list.isVisible())
    },
    (shown) => shown,
    AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
    `shared chat ${conversationId} to open as ${access}`,
  )
  return chat
}

async function openShareDialog(
  page: Page,
  conversationId: string,
  abort: AbortSignal,
): Promise<Locator> {
  const row = page.locator(`[data-session-row="${conversationId}"]`).first()
  const dialog = page.locator(".shares-dialog")
  await waitFor(
    async () => {
      await row.click({ button: "right", timeout: 15_000 })
      await page
        .locator("[data-share-people]")
        .click({ timeout: 3_000 })
        .catch(() => page.keyboard.press("Escape"))
      return dialog.waitFor({ timeout: 2_000 }).then(
        () => true,
        () => false,
      )
    },
    (opened) => opened,
    AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
    "Share… dialog to open from conversation menu",
  )
  return dialog
}

export async function shareFromWindow(
  page: Page,
  conversationId: string,
  principalId: string,
  access: "read" | "comment" | "use",
  abort: AbortSignal,
  offered = `person:${principalId}`,
): Promise<void> {
  const dialog = await openShareDialog(page, conversationId, abort)
  const searchField = dialog.locator("[data-share-find]")
  await searchField.fill(principalId)
  const offer = dialog.locator(`[data-share-offer="${offered}"]`)
  await offer.waitFor({ timeout: 15_000 })
  await offer.dispatchEvent("mousedown")
  await searchField.blur()
  await waitFor(
    async () => {
      const item = page.locator(`[role="menuitemradio"][data-access="${access}"]`)
      if (!(await item.isVisible().catch(() => false))) {
        const opened = await dialog
          .locator("[data-share-access-field]")
          .click({ timeout: 3_000 })
          .then(
            () => true,
            () => false,
          )
        if (!opened) return false
      }
      return item.click({ timeout: 3_000 }).then(
        () => true,
        () => false,
      )
    },
    (picked) => picked,
    AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
    `share access option "${access}" to be selected`,
  )
  await dialog.getByRole("button", { name: "Share", exact: true }).click()
  await dialog.waitFor({ state: "detached", timeout: 15_000 })
}

export async function changeShareFromWindow(
  page: Page,
  conversationId: string,
  subjectKey: string,
  next: "read" | "comment" | "use" | "remove",
  abort: AbortSignal,
): Promise<void> {
  const dialog = await openShareDialog(page, conversationId, abort)
  try {
    const shareRow = dialog.locator(`[data-share-row="${subjectKey}"]`)
    await shareRow.waitFor({ timeout: UI_TIMEOUT_MS })
    const trigger = shareRow.locator("button.shares-row-status")
    const item =
      next === "remove"
        ? page.locator("[data-remove-share]")
        : page.locator(`[role="menuitemradio"][data-access="${next}"]`)
    await waitFor(
      async () => {
        if (!(await item.isVisible().catch(() => false))) {
          const opened = await trigger.click({ timeout: 3_000 }).then(
            () => true,
            () => false,
          )
          if (!opened) return false
        }
        return item.click({ timeout: 3_000 }).then(
          () => true,
          () => false,
        )
      },
      (changed) => changed,
      AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
      `share row ${subjectKey} to change to ${next}`,
    )
    if (next === "remove") {
      await shareRow.waitFor({ state: "detached", timeout: UI_TIMEOUT_MS })
    } else {
      await waitFor(
        async () => {
          const disabled = await trigger.isDisabled().catch(() => true)
          if (disabled) return false
          const label = ((await trigger.textContent()) ?? "").toLowerCase()
          return label.includes(next)
        },
        (updated) => updated,
        AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
        `share row ${subjectKey} status to settle on ${next}`,
      )
    }
  } finally {
    await dialog
      .getByRole("button", { name: "Cancel", exact: true })
      .click()
      .catch(() => {
        return page.keyboard.press("Escape")
      })
    await dialog.waitFor({ state: "detached", timeout: 15_000 }).catch(() => undefined)
  }
}
