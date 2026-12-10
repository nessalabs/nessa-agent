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
import { defaultModelOf } from "../group-turns.ts"
import { clickSharedWithYou, lookAgain, shareFromWindow } from "../share-window.ts"

const UI_TIMEOUT_MS = 30_000

function refusalOf(promise: Promise<unknown>): Promise<string> {
  return promise.then(
    () => "allowed",
    (error: { code?: string; cause?: { code?: string }; message?: string }) =>
      error.code ?? error.cause?.code ?? error.message ?? "refused",
  )
}

async function openSharedChat(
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

async function assertNoOwnerControls(page: Page, chat: Locator, access: string) {
  const pane = page.locator("[data-pane-key][data-pane-focused]")
  for (const [label, locator] of [
    ["pane actions menu", pane.locator('[aria-label^="Pane Actions"]')],
    ["Stop button", chat.getByRole("button", { name: "Stop", exact: true })],
    ["model picker", chat.locator(".desktop-chip-model")],
    ["access shield", chat.locator("[data-access-mode]")],
    ["approval card", chat.locator(".workspace-approval")],
  ] as const) {
    assert.equal(
      await locator.count(),
      0,
      `chat shared to ${access} does not offer ${label}`,
    )
  }
}

export default story(
  {
    rule: "SHARE-011",
    scenario: "shares-comment-use-and-issue-window",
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
        sharee: person(),
      },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    const owner = await people.owner.app()
    const sharee = await people.sharee.client()
    const tag = randomUUID()

    const candidates = await owner.shares.candidates()
    const shareeCandidate = candidates.people.find(
      (each) => each.principalId === people.sharee.principalId,
    )
    assert.ok(shareeCandidate, "share.candidates lists the sharee")
    const shareeDisplayName = shareeCandidate.displayName
    const queried = await owner.shares.candidates(people.sharee.principalId.toUpperCase())
    assert.equal(queried.people.length, 1)
    assert.equal(queried.people[0]?.principalId, people.sharee.principalId)
    assert.equal(queried.teams.length, 0)

    const ownerWindow = await people.owner.window()
    try {
      const shareeWindow = await people.sharee.window()
      try {
        const ownerPage = ownerWindow.page
        const otherPage = shareeWindow.page
        await advancedMode(ownerPage, abort)
        await closeSettings(ownerPage, abort)
        await advancedMode(otherPage, abort)
        await closeSettings(otherPage, abort)

        const opening = `share-use opening ${seed}`
        await agents.codex.queueTurn({
          steps: [{ do: "text", chunks: [`opening reply ${seed}`] }, { do: "end" }],
        })
        await ownerPage.keyboard.press("ControlOrMeta+KeyN")
        const home = ownerPage.locator(
          "[data-pane-key][data-pane-focused] .workspace-pane-home",
        )
        const field = home.locator("textarea")
        await field.waitFor({ timeout: 15_000 })
        await field.fill(opening)
        await home.getByRole("button", { name: "Send", exact: true }).click({
          timeout: 10_000,
        })

        const conversationId = await waitFor(
          async () => {
            const listed = await owner.conversation.list({})
            for (const row of listed.conversations) {
              const view = await owner.conversation.read(row.conversationId)
              if (view.messages.some((msg) => msg.userText === opening))
                return row.conversationId
            }
            return null
          },
          (id) => typeof id === "string",
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "composer turn to create a conversation",
        )
        assert.ok(conversationId)
        await waitFor(
          async () => {
            const view = await owner.conversation.read(conversationId)
            return view.messages.some(
              (msg) => msg.userText === opening && msg.status === "completed",
            )
          },
          (done) => done,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "opening turn to complete",
        )

        const resource = { kind: "conversation" as const, id: conversationId }
        const subject = { kind: "person" as const, id: people.sharee.principalId }
        const sends = (text: string) =>
          refusalOf(
            sharee.conversation.submit(sharee.conversation.prepare(conversationId, text)),
          )

        await shareFromWindow(
          ownerPage,
          conversationId,
          people.sharee.principalId,
          "read",
          abort,
        )
        const held = (await owner.shares.list(resource)).shares.find(
          (each) =>
            each.subject.kind === "person" &&
            each.subject.id === people.sharee.principalId,
        )
        assert.equal(held?.access, "read")
        const received = (await sharee.shares.received()).shares.find(
          (each) => each.resource.id === conversationId,
        )
        assert.ok(received?.title, "received share carries conversation title")

        const reading = await openSharedChat(otherPage, conversationId, "read", abort)
        assert.equal(await reading.locator("[data-shared-read-only]").isVisible(), true)
        assert.equal(await reading.locator("textarea").count(), 0)
        await assertNoOwnerControls(otherPage, reading, "read")
        await waitFor(
          async () => ((await otherPage.textContent("body")) ?? "").includes(opening),
          (shown) => shown,
          AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
          "opening message to appear in sharee's read-only view",
        )

        await owner.shares.grant({
          requestId: `${tag}-comment`,
          resource,
          subject,
          access: "comment",
          expectedRevision: held?.revision,
        })
        const commenting = await openSharedChat(
          otherPage,
          conversationId,
          "comment",
          abort,
        )
        await assertNoOwnerControls(otherPage, commenting, "comment")

        const remark = `shared comment ${seed}`
        await commenting.locator("textarea").fill(remark)
        await commenting.getByRole("button", { name: "Send", exact: true }).click({
          timeout: 10_000,
        })

        for (const [page, label] of [
          [ownerPage, shareeDisplayName],
          [otherPage, "You"],
        ] as const) {
          await waitFor(
            async () =>
              page
                .locator("[data-note-comment]")
                .filter({ hasText: `${label} commented: ${remark}` })
                .first()
                .isVisible(),
            (shown) => shown,
            AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
            `comment to appear labeled "${label} commented:"`,
          )
          assert.equal(
            await page
              .locator("[data-note-comment]")
              .filter({ hasText: `${people.sharee.principalId} commented:` })
              .count(),
            0,
            "comment never displays raw principal id",
          )
        }

        const note = await waitFor(
          async () => {
            const view = await owner.conversation.read(conversationId)
            return view.notes.find((each) => each.text === remark) ?? null
          },
          (found) => found !== null,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "comment note to persist on gateway",
        )
        assert.ok(note)
        assert.equal(note.deliveryState, "recorded")
        assert.notEqual(
          await sends(`comment share send ${seed}`),
          "allowed",
          "comment share refuses driving",
        )
        await owner.shares.revoke({
          requestId: `${tag}-comment-stop`,
          resource,
          subject,
        })

        const used = await owner.shares.grant({
          requestId: `${tag}-use`,
          resource,
          subject,
          access: "use",
        })
        assert.equal(
          await sends(`codex subscription drive ${seed}`),
          "forbidden",
          "driving a codex subscription chat via use share is refused",
        )
        await owner.shares.revoke({
          requestId: `${tag}-use-stop`,
          resource,
          subject,
          expectedRevision: used.revision,
        })
        assert.notEqual(
          await sends(`stopped use send ${seed}`),
          "allowed",
          "revoked use share refuses send",
        )

        const endsAtMs = world.clock.wallNow() + 2_000
        await owner.shares.grant({
          requestId: `${tag}-use-ends`,
          resource,
          subject,
          access: "use",
          endsAtMs,
        })
        await waitFor(
          async () => world.clock.wallNow() > endsAtMs + 250,
          (passed) => passed,
          AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
          "use share end time to pass",
        )
        assert.notEqual(await sends(`expired use send ${seed}`), "allowed")
        const expiredRow = (await sharee.shares.received()).shares.find(
          (each) => each.resource.id === conversationId,
        )
        assert.equal(expiredRow?.title, undefined)
        assert.equal(expiredRow?.owner, undefined)
        await owner.shares.revoke({
          requestId: `${tag}-use-ends-stop`,
          resource,
          subject,
        })

        const model = await defaultModelOf(owner, agents.codex)
        const project = await owner.channels.create({
          requestId: `${tag}-issue-project`,
          name: `shared-issue-${seed}`,
          agent: agents.codex.kind,
          model,
          coordinator: false,
        })
        const madeIssue = await owner.issues.create({
          projectId: project.channelId,
          title: `Shared issue ${seed}`,
          description: "What should be true:\n\n- the first\n- the second",
        })
        await owner.issues.comment({
          issue: madeIssue.issueId,
          body: "Look at `the code`\n\n1. one\n2. two",
        })
        const issueResource = { kind: "issue" as const, id: madeIssue.issueId }
        await owner.shares.grant({
          requestId: `${tag}-issue-comment`,
          resource: issueResource,
          subject,
          access: "comment",
        })

        await lookAgain(otherPage)
        assert.equal(await clickSharedWithYou(otherPage, UI_TIMEOUT_MS), null)
        await otherPage
          .locator(`[data-shared-row="issue:${madeIssue.issueId}"]`)
          .click({ timeout: UI_TIMEOUT_MS })
        const issueView = otherPage.locator(
          `[data-shared-issue="${madeIssue.issueId}"][data-access="comment"] .issue-detail`,
        )
        await issueView.waitFor({ timeout: UI_TIMEOUT_MS })
        await waitFor(
          async () =>
            (await issueView.locator(".issue-detail-description li").count()) === 2,
          (rendered) => rendered,
          AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
          "shared issue description Markdown to render",
        )
        await waitFor(
          async () => (await issueView.locator(".issue-comment-text code").count()) > 0,
          (rendered) => rendered,
          AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
          "shared issue comment Markdown to render",
        )
        assert.equal(await issueView.locator("[data-issue-menu]").count(), 0)
        assert.equal(await issueView.locator(".issue-owner").count(), 0)

        const issueComment = `shared issue remark ${seed}`
        const commentField = issueView.locator('textarea[aria-label="Leave a comment"]')
        await commentField.fill(issueComment)
        await issueView.getByRole("button", { name: "Comment", exact: true }).click({
          timeout: 10_000,
        })
        await waitFor(
          async () => {
            const read = await owner.issues.read(madeIssue.issueId)
            return read.entries.some((entry) => entry.body === issueComment)
          },
          (landed) => landed,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "shared issue comment to land on gateway",
        )
        await issueView
          .locator(".issue-comment")
          .filter({ hasText: issueComment })
          .waitFor({ timeout: UI_TIMEOUT_MS })

        await owner.shares.revoke({
          requestId: `${tag}-issue-stop`,
          resource: issueResource,
          subject,
        })
        await commentField.fill(`${issueComment} again`)
        await issueView.getByRole("button", { name: "Comment", exact: true }).click({
          timeout: 10_000,
        })
        await otherPage
          .locator(".shared-ended[data-shared-ended]")
          .waitFor({ timeout: 10_000 })

        await owner.shares.grant({
          requestId: `${tag}-deleted-read`,
          resource,
          subject,
          access: "read",
        })
        await owner.conversation.delete(conversationId)
        const deletedRow = (await sharee.shares.received()).shares.find(
          (each) => each.resource.id === conversationId,
        )
        assert.equal(deletedRow?.owner, undefined)
        assert.equal(deletedRow?.title, undefined)
      } finally {
        await shareeWindow.close()
      }
    } finally {
      await ownerWindow.close()
    }
  },
)
