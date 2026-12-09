import assert from "node:assert/strict"
import {
  advancedMode,
  closeSettings,
  gateway,
  mock,
  story,
  waitFor,
  type AgentFrame,
} from "../../src/index.ts"
import {
  ACCESS_VALUES,
  chat,
  findReviewByTitle,
  openChat,
  pickAccessMode,
  waitForAccessMode,
} from "../pages/chat.ts"
import {
  STEP_MS,
  replyText,
  seedConversation,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"

const RAISE_REVIEWS = 3

type RpcFrame = {
  readonly id?: unknown
  readonly method?: string
  readonly params?: Readonly<Record<string, unknown>>
}

function asRpc(frame: unknown): RpcFrame | undefined {
  return typeof frame === "object" && frame !== null ? (frame as RpcFrame) : undefined
}

function analyzeRaisedWire(frames: readonly AgentFrame[], promptText: string) {
  const start = frames.findIndex(({ direction, frame }) => {
    const rpc = asRpc(frame)
    return (
      direction === "received" &&
      rpc?.method === "session/prompt" &&
      JSON.stringify(rpc.params?.prompt ?? []).includes(promptText)
    )
  })
  if (start < 0) return undefined
  const startRpc = asRpc(frames[start].frame)
  const promptId = startRpc?.id
  const sessionId = startRpc?.params?.sessionId
  const end = frames.findIndex(({ direction, frame }, index) => {
    const rpc = asRpc(frame)
    return (
      index > start &&
      direction === "sent" &&
      rpc?.id === promptId &&
      rpc?.method === undefined
    )
  })
  const during = frames.slice(start + 1, end < 0 ? undefined : end)
  const asks = during.filter(({ direction, frame }) => {
    const rpc = asRpc(frame)
    return (
      direction === "sent" &&
      rpc?.method === "session/request_permission" &&
      rpc.params?.sessionId === sessionId
    )
  })
  const change = during.findIndex(({ direction, frame }) => {
    const rpc = asRpc(frame)
    if (
      rpc === undefined ||
      direction !== "received" ||
      rpc.params?.sessionId !== sessionId
    )
      return false
    if (rpc.method === "session/set_mode") return true
    return rpc.method === "session/set_config_option" && rpc.params?.configId === "mode"
  })
  const open = asks[0]
  const openId = open === undefined ? undefined : asRpc(open.frame)?.id
  const answered =
    open === undefined
      ? -1
      : during.findIndex(({ direction, frame }) => {
          const rpc = asRpc(frame)
          return (
            direction === "received" && rpc?.id === openId && rpc?.method === undefined
          )
        })
  const askedAt = open === undefined ? -1 : during.indexOf(open)
  return {
    asked: asks.length,
    modeChanged: change >= 0 && askedAt >= 0 && change > askedAt,
    answeredAfterChange: change >= 0 && answered > change,
    endedAfterChange: change >= 0 && end >= 0,
  }
}

export default story(
  {
    rule: "ACCESS-003",
    scenario: "raise-allows-the-open-review",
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
      "seed raise-access conversation",
      abort,
      "ask",
    )

    const window = await people.owner.window("chromium")
    await advancedMode(window.page, abort)
    await closeSettings(window.page, abort)
    const dock = await openChat(window.page, conversationId)
    await waitForAccessMode(client, conversationId, "ask", abort)

    const finalReply = "Finished at the raised access."
    await codex.queueTurn({
      steps: [
        ...Array.from({ length: RAISE_REVIEWS }, (_, index) => ({
          do: "permission",
          title: `Raise ${index + 1} of ${RAISE_REVIEWS}`,
          kind: "execute",
          rawInput: { command: `echo raise-${index + 1}` },
          allow: [{ do: "text", chunks: [`Raised ${index + 1}. `] }],
          deny: [{ do: "text", chunks: [`Denied ${index + 1}. `] }],
        })),
        { do: "text", chunks: [finalReply] },
        { do: "end" },
      ],
    })

    const prompt = "raise access while first review is open"
    const seen = await sendFromDock(client, conversationId, dock, prompt)
    const firstTitle = `Raise 1 of ${RAISE_REVIEWS}`
    await waitFor(
      () => findReviewByTitle(client, conversationId, firstTitle),
      (review) => review !== undefined,
      abort,
      "first raise review to open",
    )
    await window.page.locator(chat.approvalCard).first().waitFor({
      state: "visible",
      timeout: STEP_MS,
    })

    await pickAccessMode(window.page, dock, "full", abort)
    await waitForAccessMode(client, conversationId, "full", abort)

    const { view, turn } = await waitForTurn(
      client,
      conversationId,
      seen,
      prompt,
      abort,
      "raised turn to finish without manual clicks",
    )
    assert.equal(turn.status, "completed")
    assert.equal(view.permissions?.length ?? 0, 0)
    const said = replyText(turn)
    for (let index = 1; index <= RAISE_REVIEWS; index += 1) {
      assert.ok(said.includes(`Raised ${index}.`), `review ${index} must be allowed`)
    }
    assert.ok(said.includes(finalReply))

    const wire = analyzeRaisedWire(await codex.frames(), prompt)
    assert.ok(wire, "raise prompt must be present in agent frames")
    assert.equal(wire.modeChanged, true)
    assert.equal(wire.answeredAfterChange, true)
    assert.equal(wire.asked, 1)

    await window.page.getByText(finalReply).first().waitFor({ timeout: STEP_MS })
    await waitFor(
      () => window.page.locator(chat.approvalCard).count(),
      (count) => count === 0,
      abort,
      "approval card to clear after raise",
    )
    const shield = dock.locator(chat.accessShield)
    assert.equal(await shield.count(), 1)
    assert.equal(await shield.getAttribute("data-access-mode"), ACCESS_VALUES.full)
    assert.deepEqual(window.errors(), [])
  },
)
