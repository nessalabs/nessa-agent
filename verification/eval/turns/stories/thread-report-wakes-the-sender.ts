import assert from "node:assert/strict"
import type { Locator, Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, chooseRowAction, openChat } from "../pages/chat.ts"
import { STEP_MS, isEnded, replyText, sendFromDock, waitForTurn } from "../turns.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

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
    const created = await newChat(client, { agent: "codex" })
    const parentId = created.conversationId

    await world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["seed reply"] }, { do: "end" }],
    })
    const seedPrompt = "seed before delegate"
    await sendText(client, parentId, seedPrompt)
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
          call: {
            server: "nessa-agents",
            tool: "create_thread",
            arguments: { message: "child task from parent" },
          },
          save: "thread",
        },
        {
          do: "text",
          chunks: [DELEGATED_PREFIX, "${thread.threadId}", " ", "${thread.executionId}"],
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
        const view = await client.calls.sessions.get({ conversationId: parentId })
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
      (await client.calls.sessions.list()).conversations.find(
        (each) => each.conversationId === childId,
      )?.title ?? ""
    const lineText = (await reportLine.innerText()).replace(/\s+/g, " ").trim()
    assert.ok(
      lineText.startsWith("Agent report from ") &&
        lineText.includes(childTitle) &&
        lineText.endsWith("responded"),
      `unexpected report line: ${JSON.stringify(lineText)}`,
    )
    await assertReportLineLayout(
      window.page,
      reportLine.locator(".workspace-thread-report"),
      abort,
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
      (await client.calls.sessions.list()).conversations.map(
        (each) => each.conversationId,
      ),
    )
    await chooseRowAction(window.page, parentId, "Fork", abort)
    const forkId = await waitFor(
      async () =>
        (await client.calls.sessions.list()).conversations.find(
          (each) => !beforeForkIds.has(each.conversationId),
        )?.conversationId,
      (id) => id !== undefined,
      abort,
      "the forked conversation to appear in the gateway",
    )
    assert.ok(forkId !== undefined)

    const forked = await client.calls.sessions.get({ conversationId: forkId })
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

async function assertReportLineLayout(page: Page, line: Locator, abort: AbortSignal) {
  const restore = page.viewportSize()
  for (const width of [320, 1000]) {
    await page.setViewportSize({ width, height: 700 })
    let previous = ""
    const box = await waitFor(
      () =>
        line.evaluate(async (element) => {
          const frame = () =>
            new Promise<void>((resolve) => requestAnimationFrame(() => resolve()))
          await frame()
          await frame()
          const label = element.firstElementChild
          const who = element.querySelector(".workspace-thread-report-who")
          const verb = who?.lastElementChild
          const pane = element.closest(".workspace-pane")
          if (!label || !who || !verb || !pane) return undefined
          const lineHeight = parseFloat(getComputedStyle(element).lineHeight)
          const rect = (each: Element) => each.getBoundingClientRect()
          return {
            lineHeight,
            labelLines: label.getClientRects().length,
            labelHeight: rect(label).height,
            label: rect(label).toJSON() as DOMRect,
            who: rect(who).toJSON() as DOMRect,
            verbHeight: rect(verb).height,
            line: rect(element).toJSON() as DOMRect,
            pane: rect(pane).toJSON() as DOMRect,
          }
        }),
      (measured) => {
        const settled = measured !== undefined && JSON.stringify(measured) === previous
        previous = JSON.stringify(measured)
        return settled
      },
      abort,
      `the report line to settle its layout at width ${width}`,
    )
    assert.ok(box !== undefined)
    const at = `at viewport width ${width}: ${JSON.stringify(box)}`
    assert.equal(box.labelLines, 1, `the label wrapped ${at}`)
    assert.ok(box.labelHeight <= box.lineHeight + 1, `the label broke ${at}`)
    assert.ok(box.verbHeight <= box.lineHeight + 1, `the verb broke ${at}`)
    assert.ok(
      box.who.left >= box.line.left - 1 && box.who.right <= box.line.right + 1,
      `the pill and verb overflow the line ${at}`,
    )
    assert.ok(box.line.right <= box.pane.right + 1, `the line overflows the pane ${at}`)
    if (width === 320)
      assert.ok(
        box.who.top >= box.label.bottom - 1 && box.line.height <= box.lineHeight * 2 + 2,
        `narrow, the pill did not sit below the label in two lines ${at}`,
      )
    else
      assert.ok(
        box.line.height <= box.lineHeight + 2,
        `wide, the report is not one line ${at}`,
      )
  }
  if (restore) await page.setViewportSize(restore)
}
