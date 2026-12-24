import assert from "node:assert/strict"
import type { Page } from "playwright"
import { waitFor, type CheckContext } from "../../src/index.ts"
import { openLibrary } from "../pages/library.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const frames = (page: Page) =>
  page.evaluate(
    () =>
      new Promise<void>((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
      ),
  )

export async function pageOverDeletedChat(
  { world, people, abort }: CheckContext,
  engine: "chromium" | "webkit",
): Promise<void> {
  const client = await people.owner.app()
  const agent = world.agent("codex")
  const window = await people.owner.window(engine)
  const page = window.page
  await page.setViewportSize({ width: 1440, height: 900 })
  const chat = await createChatInWindow(
    page,
    client,
    agent,
    "chat behind the library",
    "ready",
    abort,
  )
  await openLibrary(page)
  const shown = () =>
    page.evaluate(
      () =>
        document
          .querySelector<HTMLElement>('[data-cover="place-view"]')
          ?.getAttribute("data-place") ?? null,
    )
  assert.equal(await shown(), "library")

  await client.calls.sessions.delete({ conversationId: chat })
  await waitFor(
    () => chatRow(page, chat).count(),
    (count) => count === 0,
    abort,
    "the deleted chat to leave the sidebar",
  )
  await frames(page)
  assert.equal(await shown(), "library", "the Library stays in front")
  assert.deepEqual(window.errors(), [])
}
