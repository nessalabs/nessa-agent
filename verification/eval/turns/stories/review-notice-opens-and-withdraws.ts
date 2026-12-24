import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  answerReviewCard,
  chat,
  hostNotices,
  openChat,
  openHostNotice,
  sameNotice,
  waitForNoticeTakenBack,
  type HostNotice,
} from "../pages/chat.ts"
import { STEP_MS, seedConversation, waitForTurn } from "../turns.ts"
import { sendText } from "../../src/client-steps.ts"

export default story(
  {
    rule: "REVIEW-004",
    scenario: "notice-opens-and-withdraws",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const { permissionTargets } = await import("@nessa/client/internal")
    const client = await people.owner.app()
    const codex = world.agent("codex")

    const { conversationId: mainId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "main chat shown while review waits elsewhere",
      abort,
    )
    const { conversationId: otherId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "named chat for host notice test",
      abort,
      "ask",
    )
    const listed = (await client.calls.sessions.list()).conversations.find(
      (each) => each.conversationId === otherId,
    )
    const title = listed?.title
    assert.ok(title, "seeded conversation must have a title")

    const window = await people.owner.window("chromium", { host: "desktop" })
    try {
      await openChat(window.page, mainId)

      const waitForNotice = async (exclude?: HostNotice) => {
        const found = await waitFor(
          async () => {
            const view = await client.calls.sessions
              .get({ conversationId: otherId })
              .catch(() => null)
            const review = view?.permissions?.[0]
            if (review === undefined) return undefined
            const detail = await client.chat
              .readReview({ conversationId: otherId, review: review.review })
              .catch(() => undefined)
            if (detail === undefined) return undefined
            const notices = await hostNotices(window.page)
            const notice = notices?.up.find(
              (each) =>
                each.conversationId === otherId &&
                each.executionId === detail.executionId &&
                each.permissionId === detail.permissionId,
            )
            if (
              notice === undefined ||
              (exclude !== undefined && sameNotice(notice, exclude))
            ) {
              return undefined
            }
            return { notice, review, detail }
          },
          (result) => result !== undefined,
          abort,
          "host notice to post for waiting review",
        )
        assert.ok(found)
        return found
      }

      const firstTitle = "Report the rows"
      await codex.queueTurn({
        steps: [
          {
            do: "permission",
            title: firstTitle,
            kind: "execute",
            rawInput: { command: "echo rows" },
            allow: [{ do: "text", chunks: ["Allowed after notice."] }, { do: "end" }],
            deny: [{ do: "text", chunks: ["Denied after notice."] }, { do: "end" }],
          },
        ],
      })
      const firstSeen = new Set(
        (await client.calls.sessions.get({ conversationId: otherId })).messages.map(
          (each) => each.executionId,
        ),
      )
      const firstPrompt = "trigger review notice in hidden chat"
      await sendText(client, otherId, firstPrompt)

      const posted = await waitForNotice()
      assert.equal(posted.notice.body, title)
      assert.equal(posted.notice.title, `${posted.detail.toolName} needs a decision`)

      const listeners = await openHostNotice(window.page, otherId)
      assert.equal(listeners, 1)
      await window.page
        .locator(`${chat.row(otherId)}[aria-selected="true"]`)
        .waitFor({ state: "visible", timeout: STEP_MS })

      await answerReviewCard(client, window.page, otherId, "allow", abort, firstTitle)
      await waitForNoticeTakenBack(
        window.page,
        posted.notice,
        abort,
        "host notice to withdraw after answering in window",
      )
      const { view: afterFirst, turn: firstTurn } = await waitForTurn(
        client,
        otherId,
        firstSeen,
        firstPrompt,
        abort,
        "first noticed review turn to complete",
      )
      assert.equal(firstTurn.status, "completed")
      await window.page
        .getByText("Allowed after notice.")
        .first()
        .waitFor({ timeout: STEP_MS })

      await openChat(window.page, mainId)
      await codex.queueTurn({
        steps: [
          {
            do: "permission",
            title: "Second noticed review",
            kind: "execute",
            rawInput: { command: "echo second" },
            allow: [{ do: "text", chunks: ["Allowed second."] }, { do: "end" }],
            deny: [{ do: "text", chunks: ["Denied second."] }, { do: "end" }],
          },
        ],
      })
      const secondSeen = new Set(afterFirst.messages.map((each) => each.executionId))
      const secondPrompt = "trigger second review notice before reload"
      await sendText(client, otherId, secondPrompt)

      const again = await waitForNotice(posted.notice)
      await window.page.reload()
      await window.page
        .locator(chat.row(mainId))
        .first()
        .waitFor({ state: "visible", timeout: STEP_MS })

      await waitFor(
        async () => {
          const notices = await hostNotices(window.page)
          return (
            notices !== null &&
            notices.syncs > 0 &&
            notices.up.some((each) => sameNotice(each, again.notice))
          )
        },
        (kept) => kept,
        abort,
        "reloaded window to re-sync waiting review notice to host",
      )

      const detail = await client.chat.readReview({
        conversationId: otherId,
        review: again.review.review,
      })
      const deny = detail.options.find((each) => each.effect === "deny")
      assert.ok(deny, "waiting review must offer a deny option")
      const [target] = permissionTargets({
        conversationId: otherId,
        permissions: [
          {
            review: again.review.review,
            executionId: detail.executionId,
            permissionId: detail.permissionId,
            options: detail.options,
          },
        ],
      })
      assert.ok(target)
      await client.chat.answerReview(target, deny.id)

      await waitForNoticeTakenBack(
        window.page,
        again.notice,
        abort,
        "host notice to withdraw after another client answers",
      )
      const { turn: secondTurn } = await waitForTurn(
        client,
        otherId,
        secondSeen,
        secondPrompt,
        abort,
        "second noticed review turn to complete",
      )
      assert.equal(secondTurn.status, "completed")
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
