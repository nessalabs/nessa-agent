import assert from "node:assert/strict"
import type { BookmarkStep } from "@nessa/client/internal"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../../turns/pages/chat.ts"
import { seedConversation, sendFromDock, waitForTurn } from "../../turns/turns.ts"
import { bookmarksShown, showBookmarks } from "../bookmarks-page.ts"
import { loadAgain, openPage, openWindow } from "../browser-bookmark.ts"

const change = (steps: readonly object[], save: string) => ({
  do: "tool",
  title: "Sort the bookmarks",
  call: { server: "nessa-bookmarks", tool: "change_bookmarks", arguments: { steps } },
  save,
  keepErrors: true,
})

const page = (itemId: string, name: string): BookmarkStep => ({
  kind: "add",
  itemId,
  name,
  url: `https://${itemId}.test/`,
})

export default story(
  {
    rule: "BOOKMARKS-013",
    scenario: "filed-by-an-agent-seen-in-the-window-and-after-a-restart",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async (context) => {
    const { world, people, abort } = context
    const owner = await people.owner.app()
    const codex = world.agent("codex")
    await owner.window.changeBookmark({
      steps: [page("news", "News"), page("rust", "Rust"), page("blog", "Blog")],
    })
    const { conversationId: sessionId } = await seedConversation(
      owner,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed bookmarks chat",
      abort,
    )
    const chats = await people.owner.window("chromium")
    const dock = await openChat(chats.page, sessionId)
    const ask = async (prompt: string, step: object) => {
      await codex.queueTurn({ steps: [step, { do: "end" }] })
      const before = await sendFromDock(owner, sessionId, dock, prompt)
      await waitForTurn(owner, sessionId, before, prompt, abort, `"${prompt}" to end`)
    }
    const opened = await openWindow("chromium", context)
    await openPage(opened.page, "one.test/start")
    await showBookmarks(opened.page)
    const show = (want: readonly string[], what: string) =>
      waitFor(
        () => bookmarksShown(opened.page),
        (now) => now.join() === want.join(),
        AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
        what,
      )
    await show(["News", "Rust", "Blog"], "the person's three bookmarks")

    const file = change(
      [
        { kind: "add", itemId: "reading", name: "Reading" },
        { kind: "move", itemId: "rust", folderId: "reading" },
        { kind: "move", itemId: "blog", folderId: "reading", beforeId: "rust" },
      ],
      "filed",
    )
    await ask("Sort them.", file)
    const filed = ["News", "Reading", "> Blog", "> Rust"]
    await show(filed, "the folder the agent made, with both in it")

    const wrong = change(
      [
        { kind: "delete", itemId: "news" },
        { kind: "move", itemId: "rust", folderId: "nowhere" },
      ],
      "refused",
    )
    await ask("Once more.", wrong)
    const told = JSON.stringify(await owner.sessions.get({ sessionId }))
    assert.match(told, /bookmark_folder_not_found/)
    assert.match(told, /step\W+1\b/)
    await show(filed, "nothing of a refused change")

    await world.server.restart()
    await loadAgain(opened.page)
    await openPage(opened.page, "one.test/start")
    await showBookmarks(opened.page)
    await show(filed, "the same after a restart")
  },
)
