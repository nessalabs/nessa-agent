import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { Page } from "playwright"
import type { AgentHandle, PersonClient } from "../../src/api.ts"
import { waitFor } from "../../src/index.ts"
import {
  askTurnSteps,
  parseTagged,
  sendAndSettle,
  turnText,
  waitForBrief,
} from "../turns.ts"
import { LEAD_AGENT } from "../world.ts"
import { newChat } from "../../src/client-steps.ts"

export type AskedIssue = {
  readonly issueId: string
  readonly number: number
  readonly leadId: string
  readonly askId: string
  readonly entryId: string
  readonly seen: ReadonlySet<string>
}

export async function openDecisionsOn(
  page: Page,
  askId: string,
  abort: AbortSignal,
): Promise<void> {
  const view = page.locator("[data-decisions-view]")
  const onAsk = view.locator(`[data-decisions-decide="${askId}"]`)
  await waitFor(
    async () => {
      await page.evaluate(
        (detail) =>
          window.dispatchEvent(new CustomEvent("nessa:open-decisions", { detail })),
        { askId },
      )
      const shown = await onAsk
        .waitFor({ timeout: 2_000 })
        .then(() => true)
        .catch(() => false)
      if (!shown && (await view.count()) > 0) await page.keyboard.press("Escape")
      return shown
    },
    (shown) => shown,
    abort,
    `Needs you to open on ask ${askId}`,
  )
}

export async function createLedIssueWithAsk(
  client: PersonClient,
  agent: AgentHandle,
  options: {
    readonly title: string
    readonly question: string
    readonly choices: readonly {
      readonly label: string
      readonly consequence: string
      readonly facts?: Record<string, string>
    }[]
    readonly recommended: number
    readonly reason: string
  },
  abort: AbortSignal,
): Promise<AskedIssue> {
  const leadId = randomUUID()
  await newChat(client, { conversationId: leadId, agent: LEAD_AGENT })
  const named = await sendAndSettle(
    client,
    leadId,
    `Lead thread for ${options.title}`,
    new Set(),
    abort,
  )
  const created = (
    await client.calls.issues.create({
      projectId: "default",
      title: options.title,
      leadThreadId: leadId,
    })
  ).issue
  const briefed = await waitForBrief(client, leadId, created, abort)
  const seenBeforeAsk = new Set([
    ...named.view.messages.map((each) => each.executionId),
    ...briefed.messages.map((each) => each.executionId),
  ])
  await agent.queueTurn(
    askTurnSteps(
      created.issueId,
      options.question,
      options.choices,
      options.recommended,
      options.reason,
    ),
  )
  const askedTurn = await sendAndSettle(
    client,
    leadId,
    `Ask on ${created.issueId}`,
    seenBeforeAsk,
    abort,
  )
  const parsed = parseTagged(turnText(askedTurn.turn), "Issue asked: ")
  const ask = (parsed?.ask ?? {}) as { askId?: string; entryId?: string }
  assert.ok(ask.askId, `ask_on_issue answered ${JSON.stringify(parsed)}`)
  assert.ok(ask.entryId, `ask_on_issue returned no entryId: ${JSON.stringify(parsed)}`)
  return {
    issueId: created.issueId,
    number: created.number,
    leadId,
    askId: ask.askId,
    entryId: ask.entryId,
    seen: new Set(askedTurn.view.messages.map((each) => each.executionId)),
  }
}
