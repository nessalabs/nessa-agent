import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat } from "../pages/chat.ts"
import { STEP_MS, isEnded, replyText, sendFromDock, waitForTurn } from "../turns.ts"

const OWNED_PREFIX = "OWNED "
const CHILD_OWNED_PREFIX = "CHILD-OWNED "

export default story(
  {
    rule: "THREAD-006",
    scenario: "stop-reaches-child-and-grandchild",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "world.window.chromium"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const unrelated = await client.conversation.create({ agent: "claude" })
    const unrelatedId = unrelated.conversationId
    const parent = await client.conversation.create({ agent: "codex" })
    const parentId = parent.conversationId

    try {
      await world.agent("claude").queueTurn({
        steps: [{ do: "text", chunks: ["UNRELATED WAITING"] }, { do: "wait-cancel" }],
      })
      const unrelatedPrompt = "hold unrelated conversation"
      await client.conversation.submit(
        client.conversation.prepare(unrelatedId, unrelatedPrompt),
      )
      const unrelatedTurn = await waitFor(
        async () => {
          const view = await client.conversation.read(unrelatedId)
          return view.messages.find(
            (each) =>
              each.userText === unrelatedPrompt &&
              each.status === "running" &&
              replyText(each).includes("UNRELATED WAITING"),
          )
        },
        (found) => found !== undefined,
        abort,
        "the unrelated turn to reach its waiting state",
      )
      assert.ok(unrelatedTurn !== undefined)

      await world.agent("codex").queueTurn({
        steps: [{ do: "text", chunks: ["seed reply"] }, { do: "end" }],
      })
      const seedPrompt = "seed parent before stop tree"
      await client.conversation.submit(client.conversation.prepare(parentId, seedPrompt))
      const seed = await waitForTurn(
        client,
        parentId,
        new Set(),
        seedPrompt,
        abort,
        "the parent seed turn to complete",
      )
      assert.equal(seed.turn.status, "completed")

      const window = await people.owner.window("chromium")
      const dock = await openChat(window.page, parentId)

      await world.agent("codex").queueTurn({
        steps: [
          {
            do: "tool",
            title: "create_thread",
            call: { server: "nessa-agents", tool: "create_thread", arguments: {} },
            save: "child",
          },
          {
            do: "tool",
            title: "send_message",
            call: {
              server: "nessa-agents",
              tool: "send_message",
              arguments: { threadId: "${child.threadId}", message: "seed child work" },
            },
            save: "childSeed",
          },
          {
            do: "tool",
            title: "send_message",
            call: {
              server: "nessa-agents",
              tool: "send_message",
              arguments: { threadId: unrelatedId, message: "unowned work" },
            },
            save: "unowned",
          },
          {
            do: "text",
            chunks: [
              OWNED_PREFIX,
              "${child.threadId}",
              " ",
              "${childSeed.executionId}",
              " ",
              "${unowned.executionId}",
            ],
          },
          { do: "wait-cancel" },
        ],
      })

      const parentPrompt = "start parent tree"
      const seenBeforeParent = await sendFromDock(client, parentId, dock, parentPrompt)
      const parentRunning = await waitFor(
        async () => {
          const view = await client.conversation.read(parentId)
          const turn = view.messages.find(
            (each) =>
              !seenBeforeParent.has(each.executionId) &&
              each.userText === parentPrompt &&
              each.status === "running",
          )
          if (turn === undefined) return undefined
          const ids = new RegExp(
            `${OWNED_PREFIX}([0-9a-f-]{36}) ([0-9a-f-]{36}) ([0-9a-f-]{36})`,
            "i",
          ).exec(replyText(turn))
          return ids === null
            ? undefined
            : {
                turn,
                childId: ids[1],
                seedExecutionId: ids[2],
                unownedExecutionId: ids[3],
              }
        },
        (found) => found !== undefined,
        abort,
        "the parent turn to spawn its child and emit OWNED ids",
      )
      assert.ok(parentRunning !== undefined)
      const { childId, seedExecutionId, unownedExecutionId } = parentRunning

      const childSeedTurn = await waitFor(
        async () => {
          const view = await client.conversation.read(childId)
          return view.messages.find(
            (each) => each.executionId === seedExecutionId && each.status === "completed",
          )
        },
        (found) => found !== undefined,
        abort,
        "the child seed turn to complete",
      )
      assert.ok(childSeedTurn !== undefined)
      assert.equal(childSeedTurn.agent?.conversationId, parentId)
      assert.equal(childSeedTurn.agent?.executionId, parentRunning.turn.executionId)

      await waitFor(
        async () => {
          const view = await client.conversation.read(parentId)
          return view.messages.some(
            (each) =>
              each.agent?.conversationId === childId &&
              each.agent?.executionId === seedExecutionId &&
              each.status === "queued",
          )
        },
        (queued) => queued,
        abort,
        "the child seed report to be queued on the parent before Stop",
      )

      await world.agent("claude").queueTurn({
        steps: [{ do: "text", chunks: ["GRANDCHILD WAITING"] }, { do: "wait-cancel" }],
      })
      await world.agent("codex").queueTurn({
        steps: [
          {
            do: "tool",
            title: "create_thread",
            call: {
              server: "nessa-agents",
              tool: "create_thread",
              arguments: { agent: "claude" },
            },
            save: "grandchild",
          },
          {
            do: "tool",
            title: "send_message",
            call: {
              server: "nessa-agents",
              tool: "send_message",
              arguments: {
                threadId: "${grandchild.threadId}",
                message: "run grandchild",
              },
            },
            save: "grandchildSent",
          },
          {
            do: "text",
            chunks: [
              CHILD_OWNED_PREFIX,
              "${grandchild.threadId}",
              " ",
              "${grandchildSent.executionId}",
            ],
          },
          { do: "wait-cancel" },
        ],
      })

      const childPrompt = "spawn grandchild"
      await client.conversation.submit(client.conversation.prepare(childId, childPrompt))
      const childRunning = await waitFor(
        async () => {
          const view = await client.conversation.read(childId)
          const turn = view.messages.find(
            (each) => each.userText === childPrompt && each.status === "running",
          )
          if (turn === undefined) return undefined
          const ids = new RegExp(
            `${CHILD_OWNED_PREFIX}([0-9a-f-]{36}) ([0-9a-f-]{36})`,
            "i",
          ).exec(replyText(turn))
          return ids === null
            ? undefined
            : { turn, grandchildId: ids[1], grandchildExecutionId: ids[2] }
        },
        (found) => found !== undefined,
        abort,
        "the child turn to spawn its grandchild and emit CHILD-OWNED ids",
      )
      assert.ok(childRunning !== undefined)
      assert.equal(childRunning.turn.agent, undefined)
      const { grandchildId, grandchildExecutionId } = childRunning

      const grandchildRunning = await waitFor(
        async () => {
          const view = await client.conversation.read(grandchildId)
          return view.messages.find(
            (each) =>
              each.executionId === grandchildExecutionId &&
              each.status === "running" &&
              replyText(each).includes("GRANDCHILD WAITING"),
          )
        },
        (found) => found !== undefined,
        abort,
        "the grandchild to reach its waiting turn",
      )
      assert.ok(grandchildRunning !== undefined)
      assert.equal(grandchildRunning.agent?.conversationId, childId)
      assert.equal(grandchildRunning.agent?.executionId, childRunning.turn.executionId)

      const beforeStopView = await client.conversation.read(parentId)
      const beforeStopIds = new Set(
        beforeStopView.messages.map((each) => each.executionId),
      )
      const beforeStopFrames = await world.agent("codex").frames()
      const lastSeqBeforeStop = beforeStopFrames.at(-1)?.seq ?? 0
      const parentPromptFrame = [...beforeStopFrames].reverse().find((entry) => {
        if (entry.direction !== "received") return false
        const frame = entry.frame as {
          readonly method?: unknown
          readonly params?: unknown
        }
        return (
          frame?.method === "session/prompt" &&
          JSON.stringify(frame.params ?? "").includes(parentPrompt)
        )
      })
      const parentSessionId = (
        parentPromptFrame?.frame as {
          readonly params?: { readonly sessionId?: unknown }
        }
      )?.params?.sessionId
      assert.ok(
        typeof parentSessionId === "string" && parentSessionId.length > 0,
        "codex frames did not record the parent session/prompt frame before Stop",
      )

      const stopButton = dock.getByRole("button", { name: "Stop" })
      await stopButton.waitFor({ state: "visible", timeout: STEP_MS })
      await stopButton.click({ timeout: STEP_MS })

      const stoppedParent = await waitForTurn(
        client,
        parentId,
        seenBeforeParent,
        parentPrompt,
        abort,
        "the parent turn to settle cancelled",
      )
      assert.equal(stoppedParent.turn.status, "cancelled")
      assert.equal(stoppedParent.turn.executionId, parentRunning.turn.executionId)

      for (const [id, executionId] of [
        [childId, childRunning.turn.executionId],
        [grandchildId, grandchildExecutionId],
      ] as const) {
        const settledDescendant = await waitFor(
          async () => {
            const view = await client.conversation.read(id)
            const turn = view.messages.find((each) => each.executionId === executionId)
            return turn !== undefined && isEnded(turn.status) ? turn : undefined
          },
          (found) => found !== undefined,
          abort,
          `descendant ${executionId} to settle`,
        )
        assert.equal(settledDescendant?.status, "cancelled")
      }

      for (const id of [parentId, childId, grandchildId]) {
        await waitFor(
          async () => {
            const view = await client.conversation.read(id)
            return (
              view.queueComplete &&
              view.messages.every((each) => isEnded(each.status)) &&
              view.pending.length === 0
            )
          },
          (idle) => idle,
          abort,
          `${id} to settle with empty queues after Stop`,
        )
      }

      await dock.getByRole("button", { name: "Send" }).waitFor({
        state: "visible",
        timeout: STEP_MS,
      })
      await window.page
        .locator('[data-turn-terminal="cancelled"]')
        .first()
        .waitFor({ state: "visible", timeout: STEP_MS })

      const parentAfterStop = await client.conversation.read(parentId)
      assert.deepEqual(
        parentAfterStop.messages
          .filter((each) => !beforeStopIds.has(each.executionId))
          .map((each) => each.executionId),
        [],
        "a cancellation report restarted the stopped parent",
      )
      const afterStopFrames = await world.agent("codex").frames()
      const restartedParentPrompts = afterStopFrames.filter((entry) => {
        if (entry.seq <= lastSeqBeforeStop || entry.direction !== "received") return false
        const frame = entry.frame as {
          readonly method?: unknown
          readonly params?: { readonly sessionId?: unknown }
        }
        return (
          frame?.method === "session/prompt" &&
          frame.params?.sessionId === parentSessionId
        )
      })
      assert.deepEqual(
        restartedParentPrompts,
        [],
        "a post-Stop session/prompt frame was dispatched to the stopped parent session",
      )

      const unrelatedAfterStop = await client.conversation.read(unrelatedId)
      const unrelatedActive = unrelatedAfterStop.messages.find(
        (each) => each.executionId === unrelatedTurn.executionId,
      )
      assert.equal(unrelatedActive?.status, "running")
      assert.equal(
        unrelatedAfterStop.pending.filter(
          (each) => each.executionId === unownedExecutionId,
        ).length,
        1,
      )

      const continuePrompt = "continue parent after stop"
      const seenBeforeContinue = await sendFromDock(
        client,
        parentId,
        dock,
        continuePrompt,
      )
      const continued = await waitForTurn(
        client,
        parentId,
        seenBeforeContinue,
        continuePrompt,
        abort,
        "the follow-up turn after Stop to complete",
      )
      assert.equal(continued.turn.status, "completed")

      await waitFor(
        async () => {
          const view = await client.conversation.read(parentId)
          const released = view.messages.some(
            (each) =>
              each.agent?.conversationId === childId &&
              each.agent?.executionId === seedExecutionId &&
              each.status === "completed",
          )
          return (
            released &&
            view.queueComplete &&
            view.messages.every((each) => isEnded(each.status))
          )
        },
        (done) => done,
        abort,
        "the retained child report to complete after the next person turn",
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await client.stopThread(unrelatedId).catch(() => {})
    }
  },
)
