import assert from "node:assert/strict"
import type { Locator, Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat } from "../pages/chat.ts"
import type { PersonClient } from "../../src/index.ts"
import {
  STEP_MS,
  replyText,
  seedConversation,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"

type Hold = {
  on: () => void
  release: () => void
  refusals: () => number
}

async function holdEvents(page: Page): Promise<Hold> {
  let holding = false
  let refused = 0
  const held: (() => void)[] = []
  const answers = new Set<string>()
  await page.routeWebSocket(/\/(?:browser\/session|connection)(?:\?|$)/, (socket) => {
    const server = socket.connectToServer()
    socket.onMessage((raw) => {
      const frame = JSON.parse(String(raw))
      if (frame.method === "reviews.answer") answers.add(frame.id)
      server.send(raw)
    })
    server.onMessage((raw) => {
      const frame = JSON.parse(String(raw))
      if (frame.type === "res" && answers.delete(frame.id) && frame.ok === false)
        refused += 1
      if (holding && frame.type === "event") {
        held.push(() => socket.send(raw))
        return
      }
      socket.send(raw)
    })
  })
  await page.reload({ waitUntil: "domcontentloaded" })
  return {
    on: () => {
      holding = true
    },
    release: () => {
      holding = false
      for (const send of held.splice(0)) send()
    },
    refusals: () => refused,
  }
}

async function answerFromAnotherClient(
  client: PersonClient,
  conversationId: string,
  review: string,
): Promise<void> {
  const { permissionTargets } = await import("@nessa/client/internal")
  const detail = await client.chat.readReview({
    sessionId: conversationId,
    reviewId: review,
  })
  const [target] = permissionTargets({ sessionId: conversationId, permissions: [detail] })
  assert.ok(target, "the waiting review must have a target")
  const allow = detail.options.find((option) => option.effect === "allow")
  assert.ok(allow, "the review must offer an allow option")
  await client.chat.answerReview(target, allow.id)
}

async function waitingReview(
  client: PersonClient,
  conversationId: string,
  abort: AbortSignal,
): Promise<string> {
  const view = await waitFor(
    () => client.sessions.get({ sessionId: conversationId }),
    (read) => (read.permissions?.length ?? 0) > 0,
    abort,
    "the agent to ask for a review",
  )
  const review = view.permissions?.[0]?.reviewId
  assert.ok(review, "a review must be waiting")
  return review
}

async function settled(
  client: PersonClient,
  conversationId: string,
  review: string,
  abort: AbortSignal,
): Promise<void> {
  await waitFor(
    async () => {
      const view = await client.sessions.get({ sessionId: conversationId })
      return !(view.permissions ?? []).some((each) => each.reviewId === review)
    },
    (cleared) => cleared,
    abort,
    `review ${review} to be answered by the other client`,
  )
}

async function offersNoAnswer(scope: Locator, what: string): Promise<void> {
  const drawn = await scope.evaluate((element) => ({
    enabled: Array.from(element.querySelectorAll("button[data-answer]")).filter(
      (button) => !(button as HTMLButtonElement).disabled,
    ).length,
    refusals: element.querySelectorAll(".agents-request-failure, .agents-peek-failure")
      .length,
  }))
  assert.equal(drawn.enabled, 0, `${what} must offer no answer`)
  assert.equal(drawn.refusals, 0, `${what} must show no refusal`)
}

function permissionTurn(title: string, command: string, reply: string) {
  return {
    steps: [
      {
        do: "permission" as const,
        title,
        kind: "execute" as const,
        rawInput: { command },
        allow: [{ do: "text" as const, chunks: [reply] }],
        deny: [{ do: "text" as const, chunks: ["Denied."] }],
      },
      { do: "end" as const },
    ],
  }
}

export default story(
  {
    rule: "REVIEW-009",
    scenario: "answer-after-another-client-answered",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed answered-elsewhere conversation",
      abort,
      "ask",
    )

    const window = await people.owner.window("chromium")
    const page = window.page
    const hold = await holdEvents(page)
    const dock = await openChat(page, conversationId)

    const cardReply = "Allowed from the other client."
    await codex.queueTurn(permissionTurn("Report the card", "echo card", cardReply))
    const cardPrompt = "ask a review answered on another device"
    const beforeCard = await sendFromDock(client, conversationId, dock, cardPrompt)
    const cardReview = await waitingReview(client, conversationId, abort)
    const card = page.locator(chat.reviewCard(cardReview)).first()
    await card.waitFor({ state: "visible", timeout: STEP_MS })

    hold.on()
    await answerFromAnotherClient(client, conversationId, cardReview)
    await settled(client, conversationId, cardReview, abort)
    const cardRefusedBefore = hold.refusals()
    await card.getByRole("button", { name: "Allow once", exact: true }).click({
      timeout: STEP_MS,
    })
    await waitFor(
      async () => hold.refusals() > cardRefusedBefore,
      (refused) => refused,
      abort,
      "the late answer from the card to be refused",
    )
    await card.waitFor({ state: "detached", timeout: STEP_MS })
    assert.equal(await page.getByText("This was already answered.").count(), 0)
    hold.release()

    const cardTurn = await waitForTurn(
      client,
      conversationId,
      beforeCard,
      cardPrompt,
      abort,
      "the turn answered elsewhere to complete",
    )
    assert.equal(cardTurn.turn.status, "completed")
    assert.ok(replyText(cardTurn.turn).includes(cardReply))
    await page.getByText(cardReply).first().waitFor({ timeout: STEP_MS })
    assert.equal(await page.locator(chat.reviewCard(cardReview)).count(), 0)

    const rowReply = "Allowed from the other client, in the overview."
    await codex.queueTurn(permissionTurn("Report the row", "echo row", rowReply))
    const rowPrompt = "ask a review the overview answers late"
    const beforeRow = await sendFromDock(client, conversationId, dock, rowPrompt)
    const rowReview = await waitingReview(client, conversationId, abort)
    await page.locator(chat.reviewCard(rowReview)).first().waitFor({
      state: "visible",
      timeout: STEP_MS,
    })

    await page.keyboard.press("ControlOrMeta+Shift+KeyA")
    const row = page.locator(`.agents-request[data-overview-item="${conversationId}"]`)
    await row.waitFor({ state: "visible", timeout: STEP_MS })
    const peek = page.locator(".agents-peek")
    await peek.waitFor({ state: "visible", timeout: STEP_MS })
    await peek.locator(".agents-peek-ask").waitFor({ timeout: STEP_MS })

    hold.on()
    await answerFromAnotherClient(client, conversationId, rowReview)
    await settled(client, conversationId, rowReview, abort)
    const refusedBefore = hold.refusals()
    await row.locator('button[data-answer="once"]').first().click({ timeout: STEP_MS })
    await waitFor(
      async () => ({
        refused: hold.refusals() > refusedBefore,
        phase: await row.getAttribute("data-phase"),
      }),
      ({ refused, phase }) => refused && phase === null,
      abort,
      "the late answer to be refused and the row to stop settling",
    )
    await offersNoAnswer(row, "the overview row")
    await offersNoAnswer(peek, "the peek")
    hold.release()

    const rowTurn = await waitForTurn(
      client,
      conversationId,
      beforeRow,
      rowPrompt,
      abort,
      "the turn answered elsewhere from the overview to complete",
    )
    assert.equal(rowTurn.turn.status, "completed")
    assert.ok(replyText(rowTurn.turn).includes(rowReply))
    await waitFor(
      () => row.count(),
      (count) => count === 0,
      abort,
      "the answered request to leave the overview",
    )
    assert.deepEqual(window.errors(), [])
  },
)
