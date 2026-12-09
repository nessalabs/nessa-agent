import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"

const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"

const ASK_ARGS = {
  question: "Which release train should carry the patch?",
  choices: [
    { label: "Hold for weekly", consequence: "Waits for the scheduled cut." },
    { label: "Ship hotfix now", consequence: "Releases immediately." },
  ],
  recommended: 0,
  reason: "Confirm release timing before tagging.",
}

type HostNotice = {
  readonly conversationId: string
  readonly executionId: string
  readonly permissionId: string
}

type HostNoticesState = {
  readonly up: readonly HostNotice[]
  readonly withdrawn: readonly HostNotice[]
}

export default story(
  {
    rule: "CHATDET-001",
    scenario: "chat-details-card-and-decisions-focus-view",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const opened = await people.owner.window("chromium", { host: "desktop" })
    const page = opened.page

    const conversationId = randomUUID()
    await client.conversation.create({ conversationId, agent: agent.kind })

    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["chat details ready"] }, { do: "end" }],
    })
    const naming = "prepare chat for details card"
    await client.conversation.submit(client.conversation.prepare(conversationId, naming))
    const named = await waitFor(
      () => client.conversation.read(conversationId),
      (view) => view.messages.some((message) => message.status === "completed"),
      abort,
      "initial chat turn to settle",
    )

    const asking = "ask owner to choose release timing"
    const seenAfterName = new Set(named.messages.map((message) => message.executionId))
    await agent.queueTurn({
      steps: [
        {
          do: "tool",
          title: "ask_owner",
          call: { server: "nessa-agents", tool: "ask_owner", arguments: ASK_ARGS },
          save: "asked",
        },
        { do: "text", chunks: ["Asked: ${asked.askId}"] },
        { do: "end" },
      ],
    })
    await client.conversation.submit(client.conversation.prepare(conversationId, asking))
    const asked = await waitFor(
      () => client.conversation.read(conversationId),
      (view) =>
        view.messages.some(
          (message) =>
            !seenAfterName.has(message.executionId) && message.status === "completed",
        ),
      abort,
      "ask_owner turn to settle",
    )

    const readRowAsk = async () => {
      const { conversations } = await client.conversation.list({})
      return conversations.find((each) => each.conversationId === conversationId)?.ask
    }
    const ask = await waitFor(
      readRowAsk,
      (found) => found !== undefined,
      abort,
      "conversation list row to carry the agent ask",
    )
    assert.ok(ask, "list row carries the agent ask")

    const readNotices = () =>
      page.evaluate(
        () =>
          (window as unknown as { __fakeHostNotices?: HostNoticesState })
            .__fakeHostNotices ?? null,
      )

    const notice = await waitFor(
      async () => {
        const notices = await readNotices()
        return (
          notices?.up.find(
            (each) =>
              each.conversationId === conversationId &&
              each.executionId === ask.askId &&
              each.permissionId === "owner-ask",
          ) ?? null
        )
      },
      (found) => found !== null,
      abort,
      "host review notice to be posted for the agent ask",
    )
    assert.ok(notice, "host posted notice for owner-ask")

    await waitFor(
      () => chatRow(page, conversationId).count(),
      (count) => count > 0,
      abort,
      "chat row to appear in session list",
    )
    await chatRow(page, conversationId).first().click()

    const pane = page.locator(FOCUSED_PANE)
    const button = pane.locator("[data-chat-context-button]")
    const card = page.locator("[data-chat-details-card]")
    const openCard = pane.locator('[data-chat-details-card][data-state="open"]')

    await waitFor(
      () => button.count(),
      (count) => count > 0,
      abort,
      "Chat details header button to appear",
    )
    await button.click()
    await waitFor(
      () => openCard.count(),
      (count) => count > 0,
      abort,
      "Chat details card to open in the focused pane",
    )
    assert.equal(
      await button.getAttribute("aria-expanded"),
      "true",
      "Chat details button marks card expanded",
    )

    const place = await waitFor(
      async () => {
        if ((await pane.count()) === 0) return null
        return pane.evaluate((root) => {
          const box = (selector: string) =>
            root.querySelector(selector)?.getBoundingClientRect()
          const cardRect = box("[data-chat-details-card]")
          const headerRect = box(".workspace-pane-header")
          const composerRect = box(".workspace-dock")
          if (!cardRect || !headerRect || !composerRect) return null
          const paneRect = root.getBoundingClientRect()
          const fits =
            cardRect.top >= headerRect.bottom - 0.5 &&
            cardRect.bottom <= composerRect.top - 12 + 0.5 &&
            cardRect.left >= paneRect.left - 0.5 &&
            cardRect.right <= paneRect.right + 0.5
          return fits ? { cardRect, headerRect, composerRect, paneRect } : null
        })
      },
      (rect) => rect !== null,
      abort,
      "Chat details card to sit below header and 12px above composer inside pane",
    )
    assert.ok(place, "Chat details card positioned inside pane bounds")

    const decisions = card.locator('[data-chat-context-open="decisions"]')
    await waitFor(
      () => decisions.count(),
      (count) => count > 0,
      abort,
      "Chat details card to show Decisions row",
    )
    assert.ok(
      (await decisions.getByText("1 to decide").count()) > 0,
      "Decisions row reports 1 to decide",
    )

    await page.keyboard.press("Escape")
    await waitFor(
      () => card.count(),
      (count) => count === 0,
      abort,
      "Escape to close Chat details card",
    )
    assert.equal(
      await button.evaluate((element) => element === document.activeElement),
      true,
      "Escape returns focus to the Chat details button",
    )

    await page.keyboard.press("ControlOrMeta+Alt+KeyI")
    await waitFor(
      () => openCard.count(),
      (count) => count > 0,
      abort,
      "ControlOrMeta+Alt+KeyI to open Chat details card",
    )
    assert.notEqual(
      await openCard.getAttribute("data-instant"),
      null,
      "keyboard-opened Chat details card marks data-instant",
    )

    await decisions.click()
    const view = page.locator("[data-decisions-dialog]")
    await waitFor(
      () => view.count(),
      (count) => count > 0,
      abort,
      "Decisions row to open Decisions focus view",
    )
    await waitFor(
      () => card.count(),
      (count) => count === 0,
      abort,
      "Chat details card to close when Decisions opens",
    )

    await page.keyboard.press("ControlOrMeta+Alt+KeyI")
    await page.evaluate(
      () =>
        new Promise<void>((resolve) =>
          requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
        ),
    )
    assert.equal(
      await card.count(),
      0,
      "ControlOrMeta+Alt+KeyI does not open a card while Decisions is open",
    )

    const side = page.locator(`[data-chat-views-side="${conversationId}"]`)
    await view.getByRole("button", { name: "Show chat" }).click()
    await waitFor(
      () => side.count(),
      (count) => count > 0,
      abort,
      "Show chat to display chat beside Decisions",
    )
    assert.ok(
      (await side.getByText(asking, { exact: false }).count()) > 0,
      "chat beside Decisions shows the conversation turns",
    )
    await view.getByRole("button", { name: "Hide chat" }).first().click()
    await waitFor(
      () => side.count(),
      (count) => count === 0,
      abort,
      "Hide chat to close the side chat",
    )

    const otherIndex = ASK_ARGS.choices.findIndex(
      (_, index) => index !== ASK_ARGS.recommended,
    )
    const seenAfterAsk = new Set(asked.messages.map((message) => message.executionId))
    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["decision received"] }, { do: "end" }],
    })
    await view.locator(`[data-decisions-pick="${otherIndex}"]`).click()
    await view.locator("[data-decisions-send]").click()

    await waitFor(
      () => client.conversation.read(conversationId),
      (current) =>
        current.messages.some(
          (message) =>
            !seenAfterAsk.has(message.executionId) && message.status === "completed",
        ),
      abort,
      "decision answer turn to settle",
    )
    await waitFor(
      readRowAsk,
      (found) => found === undefined,
      abort,
      "list row ask to clear after answering in Decisions",
    )
    await waitFor(
      async () => {
        const notices = await readNotices()
        const stillUp = notices?.up.some(
          (each) =>
            each.conversationId === notice.conversationId &&
            each.executionId === notice.executionId &&
            each.permissionId === notice.permissionId,
        )
        const takenBack = notices?.withdrawn.some(
          (each) =>
            each.conversationId === notice.conversationId &&
            each.executionId === notice.executionId &&
            each.permissionId === notice.permissionId,
        )
        return Boolean(!stillUp && takenBack)
      },
      (cleared) => cleared,
      abort,
      "host review notice to be withdrawn after answering decision",
    )

    await page.keyboard.press("Escape")
    await waitFor(
      () => view.count(),
      (count) => count === 0,
      abort,
      "Escape to close Decisions focus view",
    )

    assert.deepEqual(opened.errors(), [])
  },
)
