import assert from "node:assert/strict"
import type {
  ConversationMessage,
  Issue,
  IssueEntry,
  NessaClient,
} from "@nessa/client/internal"
import { waitFor } from "../src/index.ts"
import { sendText } from "../src/client-steps.ts"

export type ConversationRead = Awaited<
  ReturnType<NessaClient["calls"]["sessions"]["get"]>
>

export const ISSUE_BRIEF_HEAD = "You lead issue #"

export const ISSUE_PLAN =
  "Plan: read the issue, post an update, move it to Review, split a part."

export const ISSUE_UPDATE_BYTES = 16_384

const ISSUE_UPDATE_HEAD = "Update: "

export const ISSUE_UPDATE =
  ISSUE_UPDATE_HEAD + "u".repeat(ISSUE_UPDATE_BYTES - ISSUE_UPDATE_HEAD.length)

export const ISSUE_SPLIT_TITLE = "Split part"

export const LATE_REFUSALS: readonly string[] = [
  "issue_stale",
  "issue_not_found",
  "issue_not_permitted",
]

export type ToolStep = {
  readonly do: "tool"
  readonly title: string
  readonly call: {
    readonly server: string
    readonly tool: string
    readonly arguments: Record<string, unknown>
  }
  readonly save: string
  readonly keepErrors?: boolean
}

export function issueTool(
  tool: string,
  args: Record<string, unknown>,
  save: string,
  keepErrors = false,
): ToolStep {
  return {
    do: "tool",
    title: tool,
    call: { server: "nessa-issues", tool, arguments: args },
    save,
    ...(keepErrors ? { keepErrors: true } : {}),
  }
}

export function turnText(message: ConversationMessage): string {
  return (message.parts ?? []).map((part) => part.text ?? "").join("")
}

export function isSettled(message: ConversationMessage): boolean {
  return (
    message.status === "completed" ||
    message.status === "failed" ||
    message.status === "cancelled"
  )
}

export function parseTagged(
  text: string,
  prefix: string,
): Record<string, unknown> | undefined {
  const at = text.indexOf(prefix)
  if (at < 0) return undefined
  const out: Record<string, unknown> = {}
  for (const line of text.slice(at + prefix.length).split("\n")) {
    const eq = line.indexOf("=")
    if (eq <= 0) continue
    const key = line.slice(0, eq)
    const raw = line.slice(eq + 1)
    try {
      out[key] = JSON.parse(raw) as unknown
    } catch {
      out[key] = raw
    }
  }
  return out
}

export async function waitForSettledTurn(
  client: NessaClient,
  conversationId: string,
  seen: ReadonlySet<string>,
  match: (turn: ConversationMessage) => boolean,
  abort: AbortSignal,
  what: string,
): Promise<{ readonly view: ConversationRead; readonly turn: ConversationMessage }> {
  const view = await waitFor(
    () => client.calls.sessions.get({ conversationId }),
    (current) =>
      current.messages.some(
        (each) => !seen.has(each.executionId) && match(each) && isSettled(each),
      ),
    abort,
    what,
  )
  const turn = view.messages.find(
    (each) => !seen.has(each.executionId) && match(each) && isSettled(each),
  )
  assert.ok(turn, `${what}: settled turn disappeared`)
  return { view, turn }
}

export async function waitForBrief(
  client: NessaClient,
  conversationId: string,
  issue: Pick<Issue, "issueId" | "number" | "title">,
  abort: AbortSignal,
): Promise<ConversationRead> {
  const head = `${ISSUE_BRIEF_HEAD}${issue.number} (${issue.issueId}).`
  const { view, turn } = await waitForSettledTurn(
    client,
    conversationId,
    new Set(),
    (each) => each.userText.includes(head),
    abort,
    `lead brief for #${issue.number} (${issue.issueId})`,
  )
  const briefs = view.messages.filter((each) => each.userText.includes(ISSUE_BRIEF_HEAD))
  assert.equal(briefs.length, 1, `expected 1 brief, saw ${briefs.length}`)
  assert.equal(turn.status, "completed", `brief ended ${turn.status}`)
  assert.ok(turn.userText.includes(issue.title), "brief does not carry the issue title")
  return view
}

export async function sendAndSettle(
  client: NessaClient,
  conversationId: string,
  prompt: string,
  seen: ReadonlySet<string>,
  abort: AbortSignal,
): Promise<{ readonly view: ConversationRead; readonly turn: ConversationMessage }> {
  await sendText(client, conversationId, prompt)
  const settled = await waitForSettledTurn(
    client,
    conversationId,
    seen,
    (each) => each.userText === prompt,
    abort,
    `turn "${prompt.slice(0, 40)}" to settle`,
  )
  assert.equal(
    settled.turn.status,
    "completed",
    `turn "${prompt.slice(0, 40)}" ended ${settled.turn.status}`,
  )
  return settled
}

export async function wholeBody(
  client: NessaClient,
  issueId: string,
  entry: IssueEntry,
): Promise<string | undefined> {
  if (!entry.bodyCut) return entry.body
  const read = await client.calls.issues.getText({
    issue: issueId,
    entryId: entry.entryId,
    field: "body",
  })
  return read.text
}

export function askTurnSteps(
  issueId: string,
  question: string,
  choices: readonly {
    readonly label: string
    readonly consequence: string
    readonly facts?: Record<string, string>
  }[],
  recommended: number,
  reason: string,
  prefix = "Issue asked: ",
) {
  return {
    steps: [
      issueTool(
        "ask_on_issue",
        { issueId, question, choices, recommended, reason },
        "ask",
        true,
      ),
      { do: "text", chunks: [prefix, "\nask=${ask}"] },
      { do: "end" },
    ],
  }
}
