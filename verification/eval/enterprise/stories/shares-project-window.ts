import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { Locator, Page } from "playwright"
import {
  advancedMode,
  closeSettings,
  gateway,
  mock,
  person,
  story,
  waitFor,
} from "../../src/index.ts"
import { defaultModelOf, replyTurn } from "../group-turns.ts"
import { newChat } from "../../src/client-steps.ts"

const UI_TIMEOUT_MS = 45_000
const ELEMENT_TIMEOUT_MS = 30_000

const sorted = (ids: readonly string[]) => [...ids].sort()

const lookAgain = (page: Page) =>
  page.evaluate(() => window.dispatchEvent(new Event("focus")))

async function openSharedProject(
  page: Page,
  channelId: string,
  abort: AbortSignal,
): Promise<Locator> {
  const entry = page.locator(".shared-with-you-entry")
  const row = page.locator(`[data-shared-row="channel:${channelId}"]`)
  const project = page.locator(`[data-shared-project="${channelId}"]`)
  await waitFor(
    async () => {
      if (await project.isVisible()) return true
      await lookAgain(page)
      if (!(await entry.isVisible())) return false
      await entry.click({ timeout: 5_000 }).catch(() => {})
      if ((await row.count()) > 0 && (await row.isVisible())) {
        await row.click({ timeout: 5_000 }).catch(() => {})
      }
      return project.isVisible()
    },
    (opened) => opened,
    AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
    `shared project ${channelId} to open from Shared with you`,
  )
  return project
}

export default story(
  {
    rule: "SHARE-010",
    scenario: "shared-project-chats-and-window",
    needs: [
      "world.local",
      "people.many",
      "people.window",
      "world.window.chromium",
      "agent.mock",
    ],
    world: {
      gateway: gateway.local(),
      people: {
        owner: person({ role: "owner" }),
        sharer: person(),
        reader: person(),
      },
      agents: { codex: mock.codex() },
    },
  },
  async ({ people, agents, seed, abort }) => {
    const sharer = await people.sharer.client()
    const reader = await people.reader.client()
    const tag = randomUUID()
    const model = await defaultModelOf(sharer, agents.codex)

    const project = (
      await sharer.calls.projects.create(
        {
          name: `project-share-${seed}`,
          agent: agents.codex.kind,
          model,
          coordinator: false,
        },
        { requestId: `${tag}-project` },
      )
    ).channel
    const chats: string[] = []
    for (const label of ["first", "second"]) {
      const conversationId = randomUUID()
      await newChat(sharer, {
        conversationId,
        agent: agents.codex.kind,
        channelId: project.channelId,
      })
      await replyTurn({
        client: sharer,
        agent: agents.codex,
        conversationId,
        prompt: `project share ${label} ${seed}`,
        reply: `answered ${label} ${seed}`,
        abort,
      })
      chats.push(conversationId)
    }
    const { issueId: issue } = (
      await sharer.calls.issues.create({
        projectId: project.channelId,
        title: `Project share task ${seed}`,
        description: "What should be true: the shared project lists it.",
      })
    ).issue

    const readerSubject = { kind: "person" as const, id: people.reader.principalId }
    const listedChats = async () =>
      sorted(
        (
          await reader.calls.sharing.listShareSessions({ channelId: project.channelId })
        ).chats.map((chat) => chat.conversationId),
      )

    const own = await sharer.calls.sharing.listShareSessions({
      channelId: project.channelId,
    })
    assert.deepEqual(
      sorted(own.chats.map((chat) => chat.conversationId)),
      sorted(chats),
      "the owner's share.chats lists both chats",
    )
    assert.equal(own.complete, true, "the owner's share.chats is complete")
    assert.deepEqual(await listedChats(), [], "nothing is shared yet")

    const chatShare = { kind: "conversation" as const, id: chats[0]! }
    await sharer.calls.sharing.setShare(
      { resource: chatShare, subject: readerSubject, access: "read" },
      { requestId: `${tag}-chat` },
    )
    assert.deepEqual(
      await listedChats(),
      [chats[0]!],
      "share.chats lists only the one shared chat",
    )

    const projectShare = { kind: "channel" as const, id: project.channelId }
    await sharer.calls.sharing.setShare(
      { resource: projectShare, subject: readerSubject, access: "read" },
      { requestId: `${tag}-channel` },
    )
    assert.deepEqual(
      await listedChats(),
      sorted(chats),
      "share.chats lists both chats once the project is shared",
    )
    const pageData = await reader.calls.sharing.listShareSessions({
      channelId: project.channelId,
    })
    assert.ok(
      pageData.chats.every((chat) => chat.channelId === project.channelId),
      "share.chats returns only rows inside the project",
    )

    const readerWindow = await people.reader.window("chromium")
    const { page } = readerWindow
    try {
      await advancedMode(page, abort)
      await closeSettings(page, abort)
      const opened = await openSharedProject(page, project.channelId, abort)
      assert.equal(
        (await opened.count()) > 0 ? await opened.getAttribute("data-access") : null,
        "read",
        "the project shared to read opens at read",
      )
      const tabs = await opened
        .locator('[role="tab"]')
        .evaluateAll((all) => all.map((tab) => tab.getAttribute("data-tab")))
      assert.deepEqual(
        tabs,
        ["chats", "tasks"],
        "the shared project offers only Chats and Tasks tabs",
      )
      assert.equal(
        await opened.locator(".issues-add").count(),
        0,
        "the shared project does not offer New tab",
      )
      assert.equal(
        await opened.locator(".project-chats-new").count(),
        0,
        "the shared project does not offer New chat",
      )

      await waitFor(
        async () => {
          for (const chatId of chats) {
            if ((await opened.locator(`[data-chat="${chatId}"]`).count()) === 0) {
              await lookAgain(page)
              return false
            }
          }
          return true
        },
        (allListed) => allListed,
        AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
        "the shared project's Chats tab to list both chats",
      )

      await opened.locator('[data-tab="tasks"]').click()
      await opened
        .locator(`[id="issue-row-${issue}"]`)
        .first()
        .waitFor({ timeout: ELEMENT_TIMEOUT_MS })
      assert.equal(
        await opened.locator(".issues-new-button").count(),
        0,
        "the shared project does not offer New task",
      )

      await opened.locator('[data-tab="chats"]').click()
      await opened.locator(`[data-chat="${chats[0]!}"]`).click({ timeout: 15_000 })
      await page
        .locator(
          '[data-pane-key][data-pane-focused] .workspace-conversation[data-viewer="read"]',
        )
        .first()
        .waitFor({ timeout: ELEMENT_TIMEOUT_MS })
      assert.equal(
        await page.locator("[data-shared-with-you]").isVisible(),
        false,
        "opening a chat of the shared project does not leave Shared with you over it",
      )

      const shown = await openSharedProject(page, project.channelId, abort)

      await sharer.calls.sessions.archive({ conversationId: chats[1]! })
      assert.deepEqual(
        await listedChats(),
        [chats[0]!],
        "archiving a chat removes it from share.chats",
      )
      await waitFor(
        async () => {
          if ((await shown.locator(`[data-chat="${chats[1]!}"]`).count()) === 0) {
            return true
          }
          await lookAgain(page)
          return false
        },
        (gone) => gone,
        AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
        "archived chat to leave the shared project's Chats tab",
      )

      await shown.locator('[data-tab="tasks"]').click()
      const tabWidth =
        (await shown.locator('[data-tab="tasks"]').boundingBox())?.width ?? 0

      await sharer.calls.sharing.revokeShare(
        { resource: projectShare, subject: readerSubject },
        { requestId: `${tag}-stop-channel` },
      )
      await sharer.calls.sharing.revokeShare(
        { resource: chatShare, subject: readerSubject },
        { requestId: `${tag}-stop-chat` },
      )
      assert.deepEqual(
        await listedChats(),
        [],
        "share.chats is empty once both shares stop",
      )

      await sharer.calls.issues.addComment({ issue, body: "After the share stopped." })
      await shown
        .locator('.issues-view[data-phase="ended"]')
        .first()
        .waitFor({ timeout: ELEMENT_TIMEOUT_MS })
      await lookAgain(page)
      await page
        .locator(".shared-ended[data-shared-ended]")
        .first()
        .waitFor({ timeout: ELEMENT_TIMEOUT_MS })

      await sharer.calls.sharing.setShare(
        { resource: projectShare, subject: readerSubject, access: "read" },
        { requestId: `${tag}-channel-again` },
      )
      assert.deepEqual(
        await listedChats(),
        [chats[0]!],
        "share.chats lists the active chat again once re-shared",
      )

      const back = page.locator(`[data-shared-project="${project.channelId}"]`)
      const task = back.locator(`[id="issue-row-${issue}"]`)
      await waitFor(
        async () => {
          if (await task.isVisible()) return true
          await lookAgain(page)
          if (await back.isVisible()) await back.locator('[data-tab="tasks"]').click()
          return false
        },
        (restored) => restored,
        AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
        "the shared project's Tasks tab to list its task again after re-share",
      )
      assert.equal(
        await back.locator(".issues-notice").count(),
        0,
        "no stale ended notice remains once the project is shared again",
      )
      const widthAfter =
        (await back.locator('[data-tab="tasks"]').boundingBox())?.width ?? 0
      assert.ok(
        Math.abs(widthAfter - tabWidth) <= 1,
        `shared project tab width returned at ${widthAfter}px, expected ${tabWidth}px`,
      )

      const nowhere = await reader.calls.sharing.listShareSessions({
        channelId: "ch_aaaaaaaaaa",
      })
      assert.equal(nowhere.chats.length, 0, "unknown project lists no chats")
      assert.equal(nowhere.complete, true, "unknown project returns complete=true")
    } finally {
      await readerWindow.close()
    }
  },
)
