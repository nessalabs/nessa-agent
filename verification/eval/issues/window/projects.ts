import type { Page } from "playwright"
import { waitFor } from "../../src/index.ts"
import { chooseLayout } from "./issues-view.ts"
import { commandKey } from "../../src/command-key.ts"

export const PROJECT_PAGE = ".project-page"
export const PROJECT_TAB = ".project-tabs [role='tab']"
export const ISSUES_PROJECT_ROW =
  ".issues-side :is([aria-labelledby^='issues-side-projects'], [aria-label='Projects']) [data-row]:not([aria-label='Projects'])"

export const PROJECTS_PLACE = ".issues-side .issues-side-row[aria-label='Projects']"
export const PROJECT_CARD = ".projects-card"

export async function openProject(page: Page, name: string): Promise<void> {
  await chooseLayout(page, "Issues")
  await page.locator(".issues-side").waitFor({ timeout: 15_000 })
  await clickProject(page, name)
  await page.locator(PROJECT_PAGE).waitFor({ timeout: 10_000 })
}

export async function clickProject(page: Page, name: string): Promise<void> {
  const row = page
    .locator(ISSUES_PROJECT_ROW, { has: page.getByText(name, { exact: true }) })
    .first()
  if (await row.isVisible().catch(() => false)) await row.click({ timeout: 15_000 })
  else await openFromProjects(page, name)
}

export async function openFromProjects(page: Page, name: string): Promise<void> {
  await page.locator(PROJECTS_PLACE).click({ timeout: 15_000 })
  await page
    .locator(PROJECT_CARD, { has: page.getByText(name, { exact: true }) })
    .locator(".projects-card-open")
    .click({ timeout: 15_000 })
}

export async function openProjectTab(
  page: Page,
  item: "Tasks" | "Chats" | "New chat" | "Browser",
): Promise<void> {
  await page.locator(".issues-add").first().click({ timeout: 15_000 })
  await page
    .locator(".project-new-tab-tile", {
      has: page.locator(".project-new-tab-tile-label", {
        hasText: new RegExp(`^${item}$`),
      }),
    })
    .click({ timeout: 15_000 })
}

export async function frontTab(page: Page): Promise<string | null> {
  return page
    .locator(`${PROJECT_TAB}[aria-selected="true"]`)
    .getAttribute("data-tab", { timeout: 2_000 })
    .catch(() => null)
}

export async function tabIds(page: Page): Promise<readonly (string | null)[]> {
  return page
    .locator(PROJECT_TAB)
    .evaluateAll((tabs) => tabs.map((each) => each.getAttribute("data-tab")))
}

export async function waitForFront(
  page: Page,
  want: string | ((tab: string | null) => boolean),
  abort: AbortSignal,
  timeout = 10_000,
): Promise<string> {
  const predicate = typeof want === "string" ? (at: string | null) => at === want : want
  const signal = AbortSignal.any([abort, AbortSignal.timeout(timeout)])
  const matched = await waitFor(
    () => frontTab(page),
    (current) => current !== null && predicate(current),
    signal,
    typeof want === "string"
      ? `front tab to be ${JSON.stringify(want)}`
      : "front tab to match",
  )
  return matched as string
}

export type ChatTabGeometry = {
  readonly failures: readonly string[]
  readonly transcriptFound: boolean
}

export async function checkChatTabGeometry(
  page: Page,
  projectSelector: string,
  openedTab: string,
  said: string,
): Promise<ChatTabGeometry> {
  await page.waitForFunction(
    ({ projectSelector, openedTab, said }) => {
      const project = document.querySelector(projectSelector)
      if (!project) return false
      const selected = project.querySelector(
        '.project-tabs [role="tab"][aria-selected="true"]',
      )
      if (!selected?.id || selected.getAttribute("data-tab") !== openedTab) return false
      const sheet = project.querySelector(":scope > .project-tab-body")
      if (!sheet?.id || sheet.getAttribute("role") !== "tabpanel") return false
      const pane = sheet.querySelector(
        ":scope > .project-chat [data-pane-key][data-pane-focused]",
      )
      const transcript = pane?.querySelector(
        ".workspace-transcript[data-transcript-view]",
      )
      if (!transcript) return false
      const bubbles = Array.from(
        transcript.querySelectorAll(
          '.workspace-message[data-role="user"] .workspace-bubble > p',
        ),
      )
      return bubbles.some((each) => each.textContent?.trim() === said)
    },
    { projectSelector, openedTab, said },
    { timeout: 15_000 },
  )
  return page.evaluate(
    ({ projectSelector, openedTab }) => {
      const project = document.querySelector(projectSelector)
      if (!project) return { failures: ["project page missing"], transcriptFound: false }
      const selected = project.querySelector(
        '.project-tabs [role="tab"][aria-selected="true"]',
      )
      const sheet = project.querySelector(":scope > .project-tab-body")
      const pane = sheet?.querySelector(
        ":scope > .project-chat [data-pane-key][data-pane-focused]",
      )
      const transcript = pane?.querySelector(
        ".workspace-transcript[data-transcript-view]",
      )
      if (!selected || !sheet || !pane || !transcript)
        return { failures: ["chat tab DOM incomplete"], transcriptFound: false }
      const laidOut = (el: Element | null) => Boolean(el?.getClientRects().length)
      const sheetBox = sheet.getBoundingClientRect()
      const transcriptBox = transcript.getBoundingClientRect()
      const transcriptTop = transcriptBox.top - sheetBox.top
      const menu = pane
        .querySelector('[aria-label^="Pane actions"]')
        ?.getBoundingClientRect()
      const tab = project
        .querySelector('.project-tabs [role="tab"]')
        ?.getBoundingClientRect()
      const failures: string[] = []
      if (selected.getAttribute("data-tab") !== openedTab)
        failures.push(`selected tab is ${selected.getAttribute("data-tab")}`)
      if (laidOut(pane.querySelector(".workspace-pane-name")))
        failures.push("a chat tab still shows its pane name")
      if (laidOut(pane.querySelector('[aria-label^="Close pane"]')))
        failures.push("a chat tab still shows the pane ×")
      if (!menu || sheetBox.right - menu.right > 64 || menu.top - sheetBox.top > 32)
        failures.push("the pane menu is not in the sheet's top-right corner")
      if (transcriptBox.width <= 0 || transcriptBox.height <= 0)
        failures.push(
          `the transcript's box collapsed to ${transcriptBox.width} × ${transcriptBox.height} px`,
        )
      if (transcriptTop > 24)
        failures.push(
          `the transcript starts ${Math.round(transcriptTop)} px below the sheet's top`,
        )
      if (!tab || Math.abs(tab.left - sheetBox.left) > 1)
        failures.push(
          `the first tab starts at ${tab?.left}, the sheet at ${sheetBox.left}`,
        )
      return { failures, transcriptFound: true }
    },
    { projectSelector, openedTab },
  )
}

export async function openBrowserAddress(
  page: Page,
  address: string,
  abort: AbortSignal,
): Promise<string> {
  await page.keyboard.press(`${await commandKey(page)}+t`)
  await waitForFront(page, (at) => at?.startsWith("new:") ?? false, abort)
  const field = page.locator(".project-new-tab-field input")
  await field.waitFor({ timeout: 5_000 })
  await field.fill(address)
  await page.getByRole("option", { name: new RegExp(`Open ${address}`) }).waitFor({
    timeout: 5_000,
  })
  await page.keyboard.press("Enter")
  return waitForFront(page, (at) => at?.startsWith("web:") ?? false, abort)
}
