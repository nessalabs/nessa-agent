import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, chooseRowAction, openChat } from "../pages/chat.ts"
import { STEP_MS, isEnded, replyText, sendFromDock, waitForTurn } from "../turns.ts"

const DELEGATED_PREFIX = "Delegated to "

export default story(
  {
    rule: "THREAD-001",
    scenario: "report-wakes-the-sender",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const created = await client.conversation.create({ agent: "codex" })
    const parentId = created.conversationId

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["seed reply"] }, { do: "end" }],
    })
    const seedPrompt = "seed before delegate"
    await client.conversation.submit(client.conversation.prepare(parentId, seedPrompt))
    const seed = await waitForTurn(
      client,
      parentId,
      new Set(),
      seedPrompt,
      abort,
      "the seed turn to complete",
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
          save: "thread",
        },
        {
          do: "tool",
          title: "send_message",
          call: {
            server: "nessa-agents",
            tool: "send_message",
            arguments: {
              threadId: "${thread.threadId}",
              message: "child task from parent",
            },
          },
          save: "sent",
        },
        {
          do: "text",
          chunks: [DELEGATED_PREFIX, "${thread.threadId}", " ", "${sent.executionId}"],
        },
        { do: "end" },
      ],
    })

    const delegatePrompt = "delegate work to child"
    const seenBeforeDelegate = await sendFromDock(client, parentId, dock, delegatePrompt)
    const delegated = await waitForTurn(
      client,
      parentId,
      seenBeforeDelegate,
      delegatePrompt,
      abort,
      "the delegating turn to complete",
    )
    assert.equal(delegated.turn.status, "completed")
    const delegatedIds = new RegExp(
      `${DELEGATED_PREFIX}([0-9a-f-]{36}) ([0-9a-f-]{36})`,
      "i",
    ).exec(replyText(delegated.turn))
    assert.ok(delegatedIds !== null, "the parent turn did not report the child ids")
    const childId = delegatedIds[1]
    const childExecutionId = delegatedIds[2]

    const reports = await waitFor(
      async () => {
        const view = await client.conversation.read(parentId)
        const found = view.messages.filter(
          (each) =>
            !seenBeforeDelegate.has(each.executionId) &&
            each.userText.startsWith("[Thread report]") &&
            isEnded(each.status),
        )
        return found.length > 0 ? found : undefined
      },
      (found) => found !== undefined,
      abort,
      "the child thread report to wake the parent",
    )
    assert.ok(reports !== undefined)
    assert.equal(reports.length, 1, "expected exactly one thread report")
    const report = reports[0]
    assert.equal(report.status, "completed")
    assert.equal(report.agent?.conversationId, childId)
    assert.equal(report.agent?.executionId, childExecutionId)
    assert.ok(
      report.userText.includes("Mock reply."),
      "the thread report did not carry the child's final reply",
    )

    const reportLine = window.page
      .locator(chat.threadReport)
      .filter({ has: window.page.locator(chat.chatPill(childId)) })
      .first()
    await reportLine.waitFor({ state: "visible", timeout: STEP_MS })

    const childTitle =
      (await client.conversation.list({})).conversations.find(
        (each) => each.conversationId === childId,
      )?.title ?? ""
    const lineText = (await reportLine.innerText()).replace(/\s+/g, " ").trim()
    assert.ok(
      lineText.startsWith("Agent report from ") &&
        lineText.includes(childTitle) &&
        lineText.endsWith("responded"),
      `unexpected report line: ${JSON.stringify(lineText)}`,
    )
    const paneText = await window.page.locator(".workspace-pane").first().innerText()
    assert.equal(/finished the turn you sent it|execution /.test(paneText), false)

    await reportLine.locator(chat.chatPill(childId)).click({ timeout: STEP_MS })
    await waitFor(
      async () =>
        (await window.page
          .locator(`${chat.row(childId)}[aria-selected="true"]`)
          .count()) > 0,
      (selected) => selected,
      abort,
      "clicking the report pill to bring the child thread to the front",
    )

    await openChat(window.page, parentId)
    const beforeForkIds = new Set(
      (await client.conversation.list({})).conversations.map(
        (each) => each.conversationId,
      ),
    )
    await chooseRowAction(window.page, parentId, "Fork", abort)
    const forkId = await waitFor(
      async () =>
        (await client.conversation.list({})).conversations.find(
          (each) => !beforeForkIds.has(each.conversationId),
        )?.conversationId,
      (id) => id !== undefined,
      abort,
      "the forked conversation to appear in the gateway",
    )
    assert.ok(forkId !== undefined)

    const forked = await client.conversation.read(forkId)
    const copied = forked.handoffs
      .flatMap((each) => each.turns ?? [])
      .find((each) => each.said === report.userText)
    assert.equal(copied?.agent?.conversationId, report.agent?.conversationId)
    assert.equal(copied?.agent?.executionId, report.agent?.executionId)

    await window.page
      .locator(chat.focusedPane)
      .locator(chat.threadReport)
      .filter({ has: window.page.locator(chat.chatPill(childId)) })
      .first()
      .waitFor({ state: "visible", timeout: STEP_MS })

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["CARRIED=", "${prompt.text}"] }, { do: "end" }],
    })
    const forkDock = window.page.locator(chat.dock)
    const afterForkPrompt = "continue after report fork"
    const seenInFork = await sendFromDock(client, forkId, forkDock, afterForkPrompt)
    const forkTurn = await waitForTurn(
      client,
      forkId,
      seenInFork,
      afterForkPrompt,
      abort,
      "the fork's first turn to complete",
    )
    assert.equal(forkTurn.turn.status, "completed")
    assert.ok(
      replyText(forkTurn.turn).includes(`"agent":${JSON.stringify(report.agent)}`),
      "the fork's first model input lost the copied report's typed agent origin",
    )
    assert.deepEqual(window.errors(), [])
  },
)
