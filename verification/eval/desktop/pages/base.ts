import assert from "node:assert/strict"
import type { Locator, Page } from "playwright"
import {
  PROJECT_PAGE,
  openProject,
  openProjectTab,
} from "../../issues/window/projects.ts"
import type { PersonClient } from "../../src/api.ts"
import { waitFor } from "../../src/index.ts"
import { replyText } from "../../turns/turns.ts"

export async function newChatIn(page: Page, project: string): Promise<Locator> {
  await openProject(page, project)
  await openProjectTab(page, "New chat")
  const chat = page.locator(`${PROJECT_PAGE} .project-chat:visible`)
  await chat.locator("[data-composer-field]").waitFor()
  return chat
}

export const placeOf = (container: Locator): Locator =>
  container.locator(".desktop-composer-base")

export async function placeReads(
  container: Locator,
  label: string,
  abort: AbortSignal,
): Promise<void> {
  const chip = placeOf(container)
  await waitFor(
    async () => ((await chip.count()) === 1 ? chip.getAttribute("aria-label") : null),
    (said) => said === `Works in: ${label}`,
    AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
    `the place to read "${label}"`,
  )
}

export async function chooseOwnWorktree(page: Page, container: Locator): Promise<void> {
  await placeOf(container).click()
  await page.getByRole("menuitemradio", { name: /^Own worktree/ }).click()
}

export async function chooseProjectFolder(page: Page, container: Locator): Promise<void> {
  await placeOf(container).click()
  await page.getByRole("menuitemradio", { name: /^Project folder/ }).click()
}

export async function chooseBranch(
  page: Page,
  container: Locator,
  branch: string,
): Promise<void> {
  await placeOf(container).click()
  await page.getByRole("menuitem", { name: /^From / }).click()
  await page.getByRole("menuitemradio", { name: branch, exact: true }).click()
}

export async function folderOfTheNewChat(
  client: PersonClient,
  asked: string,
  abort: AbortSignal,
): Promise<string> {
  const said = await waitFor(
    async () => {
      const { items } = await client.sessions.list({})
      const views = await Promise.all(
        items.map(({ sessionId }) => client.sessions.get({ sessionId })),
      )
      const turn = views
        .flatMap((view) => view.messages)
        .find((each) => each.userText === asked && each.status === "completed")
      return turn && replyText(turn)
    },
    (text) => text !== undefined,
    AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
    "the agent to say its folder",
  )
  const folder = /cwd=(.+)/.exec(said ?? "")?.[1]
  assert.ok(folder, "the agent says its folder")
  return folder
}
