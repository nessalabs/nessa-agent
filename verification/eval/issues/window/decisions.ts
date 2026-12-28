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
  const trigger = page
    .locator('button.issues-side-row[aria-label^="Decisions"], .decisions-entry')
    .first()
  const view = page.locator("[data-decisions-view]")
  const row = view.locator(`[data-decisions-row="${askId}"]`)
  const onAsk = view.locator(`[data-decisions-decide="${askId}"]`)
  await waitFor(
    async () => {
      if ((await view.count()) === 0) {
        if ((await trigger.count()) === 0) return false
        await trigger.click()
        const opened = await view
          .waitFor({ timeout: 2_000 })
          .then(() => true)
          .catch(() => false)
        if (!opened) return false
      }
      if ((await onAsk.count()) === 0 && (await row.count()) > 0) {
        await row.click()
      }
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
  await newChat(client, { sessionId: leadId, agent: LEAD_AGENT })
  const named = await sendAndSettle(
    client,
    leadId,
    `Lead thread for ${options.title}`,
    new Set(),
    abort,
  )
  const created = (
    await client.issues.create({
      projectId: "default",
      title: options.title,
      leadSessionId: leadId,
    })
  ).issue
  const briefed = await waitForBrief(client, leadId, created, abort)
  const seenBeforeAsk = new Set([
    ...named.view.messages.map((each) => each.turnId),
    ...briefed.messages.map((each) => each.turnId),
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
    seen: new Set(askedTurn.view.messages.map((each) => each.turnId)),
  }
}
