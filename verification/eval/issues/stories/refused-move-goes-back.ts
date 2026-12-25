import assert from "node:assert/strict"
import type { Page, WebSocketRoute } from "playwright"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import {
  WITH_WINDOW,
  card,
  openProjectTasks,
  ownerWindow,
  settledIn,
  showBoard,
} from "../window/issues-view.ts"

const TITLE = "Moved while someone else changed it"
const RENAMED = "Renamed while it was being moved"

type HeldFeed = { hold(): void; release(): void }

async function holdableFeed(page: Page): Promise<HeldFeed> {
  let holding = false
  const held: Array<() => void> = []
  await page.routeWebSocket(/.*/, (socket: WebSocketRoute) => {
    const server = socket.connectToServer()
    server.onMessage((message) => {
      const deliver = () => socket.send(message)
      if (holding) held.push(deliver)
      else deliver()
    })
  })
  await page.reload()
  return {
    hold: () => {
      holding = true
    },
    release: () => {
      holding = false
      for (const deliver of held.splice(0)) deliver()
    },
  }
}

export default story(
  {
    rule: "IBOARD-004",
    scenario: "refused-move-goes-back",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people }) => {
    const projectId = await asApp(people, secondProject)
    const opened = await asApp(people, (client) =>
      client.issues.create({ projectId, title: TITLE }).then(({ issue }) => issue),
    )
    const window = await ownerWindow(people)
    const page = window.page
    const feed = await holdableFeed(page)
    await openProjectTasks(page)
    await showBoard(page)
    await settledIn(page, TITLE, "todo")
    await card(page, TITLE).focus()
    await page.keyboard.press("Space")
    await page.keyboard.press("ArrowRight")
    await page.keyboard.press("Space")
    const picker = page.getByRole("dialog", { name: "Hand it to an agent" })
    const codex = picker
      .getByRole("list", { name: "Start a new thread" })
      .getByRole("button", { name: /Codex/ })
    await codex.waitFor()
    feed.hold()
    const renamed = await asApp(people, (client) =>
      client.issues
        .update({ issueId: opened.issueId, ifRevision: opened.revision, title: RENAMED })
        .then(({ issue }) => issue),
    )
    await codex.click()
    feed.release()
    const notice = page.locator(".issues-notice")
    await notice.first().waitFor({ timeout: 10_000 })
    await settledIn(page, RENAMED, "todo")
    assert.equal(await notice.count(), 1, "the refusal is said more than once")
    assert.equal(await notice.getAttribute("data-notice"), "revision_moved")
    assert.equal(
      await notice.textContent(),
      "It changed since you moved it. It is back where it is now.",
    )
    const stored = await asApp(people, (client) =>
      client.issues.get({ issueId: opened.issueId }),
    )
    assert.equal(stored.issue.status, "todo")
    assert.equal(stored.issue.revision, renamed.revision)
    assert.equal(stored.issue.lead, undefined)
    assert.deepEqual(window.errors(), [])
  },
)
