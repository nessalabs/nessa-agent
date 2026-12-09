import type { Page } from "playwright"
import { chooseLayout } from "./issues-view.ts"

export const PROJECT_PAGE = ".project-page"
export const PROJECT_TAB = ".project-tabs [role='tab']"
export const ISSUES_PROJECT_ROW =
  ".issues-side [aria-labelledby='issues-side-projects'] [data-row]"

export async function openProject(page: Page, name: string): Promise<void> {
  await chooseLayout(page, "Issues")
  await page.locator(".issues-side").waitFor({ timeout: 15_000 })
  await page
    .locator(ISSUES_PROJECT_ROW, { has: page.getByText(name, { exact: true }) })
    .first()
    .click({ timeout: 15_000 })
  await page.locator(PROJECT_PAGE).waitFor({ timeout: 10_000 })
}

export async function openProjectTab(
  page: Page,
  item: "Tasks" | "Chats" | "New chat" | "Browser",
): Promise<void> {
  await page.getByRole("button", { name: "New tab", exact: true }).click()
  await page
    .locator(".project-new-tab-tile", {
      has: page.locator(".project-new-tab-tile-label", {
        hasText: new RegExp(`^${item}$`),
      }),
    })
    .click()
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
  timeout = 10_000,
): Promise<string> {
  const predicate = typeof want === "string" ? (at: string | null) => at === want : want
  await page.waitForFunction(
    ({ selector, expected }) => {
      const at = document.querySelector(selector)?.getAttribute("data-tab") ?? null
      if (expected === null) return at !== null
      if (expected.startsWith("prefix:"))
        return at?.startsWith(expected.slice(7)) ?? false
      return at === expected
    },
    {
      selector: `${PROJECT_TAB}[aria-selected="true"]`,
      expected: typeof want === "string" ? want : null,
    },
    { timeout },
  )
  if (typeof want === "function") {
    const deadline = { remaining: 50 }
    for (;;) {
      const current = await frontTab(page)
      if (predicate(current)) return current as string
      if (deadline.remaining <= 0)
        throw new Error(`front tab stayed ${JSON.stringify(current)}`)
      deadline.remaining -= 1
      await page.waitForTimeout(200)
    }
  }
  return want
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
        ':scope > .project-chat [data-pane-key][data-pane-focused="true"]',
      )
      const transcript = pane?.querySelector(".desktop-transcript[data-transcript-view]")
      if (!transcript) return false
      const bubbles = Array.from(
        transcript.querySelectorAll(
          '.desktop-message[data-role="user"] .workspace-bubble > p',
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
        ':scope > .project-chat [data-pane-key][data-pane-focused="true"]',
      )
      const transcript = pane?.querySelector(".desktop-transcript[data-transcript-view]")
      if (!selected || !sheet || !pane || !transcript)
        return { failures: ["chat tab DOM incomplete"], transcriptFound: false }
      const laidOut = (el: Element | null) => Boolean(el?.getClientRects().length)
      const sheetBox = sheet.getBoundingClientRect()
      const transcriptBox = transcript.getBoundingClientRect()
      const transcriptTop = transcriptBox.top - sheetBox.top
      const menu = pane
        .querySelector('[aria-label^="Pane Actions"]')
        ?.getBoundingClientRect()
      const tab = project
        .querySelector('.project-tabs [role="tab"]')
        ?.getBoundingClientRect()
      const failures: string[] = []
      if (selected.getAttribute("data-tab") !== openedTab)
        failures.push(`selected tab is ${selected.getAttribute("data-tab")}`)
      if (laidOut(pane.querySelector(".workspace-pane-name")))
        failures.push("a chat tab still shows its pane name")
      if (laidOut(pane.querySelector('[aria-label^="Close Pane"]')))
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
