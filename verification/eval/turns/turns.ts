import { readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import type { ConversationView } from "@nessa/client/internal"
import type { Locator } from "playwright"
import assert from "node:assert/strict"
import { waitFor, type PersonClient } from "../src/index.ts"
import { newChat, sendText } from "../src/client-steps.ts"

export const STEP_MS = 30_000

const ENDED = new Set(["completed", "failed", "cancelled"])

export type TurnMessage = ConversationView["messages"][number]

export function isEnded(status: string | undefined): boolean {
  return status !== undefined && ENDED.has(status)
}

export function replyText(turn: TurnMessage): string {
  return (turn.parts ?? [])
    .map((part) => ("text" in part && typeof part.text === "string" ? part.text : ""))
    .join("")
}

export async function waitForTurn(
  client: PersonClient,
  conversationId: string,
  seenIds: ReadonlySet<string>,
  userText: string,
  abort: AbortSignal,
  what: string,
): Promise<{ readonly view: ConversationView; readonly turn: TurnMessage }> {
  const result = await waitFor(
    async () => {
      const view = await client.calls.sessions
        .get({ conversationId })
        .catch(() => undefined)
      if (view === undefined) return undefined
      const turn = view.messages.find(
        (each) =>
          !seenIds.has(each.executionId) &&
          each.userText === userText &&
          isEnded(each.status),
      )
      return turn === undefined ? undefined : { view, turn }
    },
    (found) => found !== undefined,
    abort,
    what,
  )
  if (result === undefined) throw new Error(`missing turn: ${what}`)
  return result
}

const MAX_FAILURE_TRIES = 4

export async function exhaustFailedTurnRetries(
  client: PersonClient,
  queue: (turn: unknown) => Promise<void>,
  conversationId: string,
  seenIds: ReadonlySet<string>,
  userText: string,
  failTurn: unknown,
  abort: AbortSignal,
): Promise<readonly TurnMessage[]> {
  const triesOf = async () => {
    const view = await client.calls.sessions.get({ conversationId })
    return view.messages.filter(
      (each) => !seenIds.has(each.executionId) && each.userText === userText,
    )
  }
  for (let attempt = 1; attempt < MAX_FAILURE_TRIES; attempt += 1) {
    await waitFor(
      triesOf,
      (tries) => tries.length >= attempt && tries[attempt - 1]?.status === "failed",
      abort,
      `try ${attempt} of ${MAX_FAILURE_TRIES} to fail`,
    )
    await queue(failTurn)
  }
  return waitFor(
    triesOf,
    (tries) =>
      tries.length >= MAX_FAILURE_TRIES &&
      tries.every((each) => each.status === "failed" && !each.retryOwed),
    abort,
    `all ${MAX_FAILURE_TRIES} tries to fail with no retry owed`,
  )
}

export async function sendFromDock(
  client: PersonClient,
  conversationId: string,
  dock: Locator,
  text: string,
): Promise<ReadonlySet<string>> {
  const before = await client.calls.sessions.get({ conversationId })
  const seen = new Set(before.messages.map((each) => each.executionId))
  const field = dock.getByRole("textbox", { name: "Message" })
  await field.waitFor({ state: "visible", timeout: STEP_MS })
  await field.fill(text)
  await dock.getByRole("button", { name: "Send" }).click({ timeout: STEP_MS })
  return seen
}

export async function seedConversation(
  client: PersonClient,
  queue: (turn: unknown) => Promise<void>,
  agent: string,
  firstText: string,
  abort: AbortSignal,
  approvalMode?: "ask" | "auto" | "full",
): Promise<{ readonly conversationId: string; readonly firstTurn: TurnMessage }> {
  const created = await newChat(client, {
    agent,
    ...(approvalMode === undefined ? {} : { approvalMode }),
  })
  const conversationId = created.conversationId
  await queue({ steps: [{ do: "text", chunks: ["Seed reply."] }, { do: "end" }] })
  await sendText(client, conversationId, firstText)
  const settled = await waitForTurn(
    client,
    conversationId,
    new Set(),
    firstText,
    abort,
    `seed turn in ${conversationId} to complete`,
  )
  return { conversationId, firstTurn: settled.turn }
}

export async function leaveUnsent(
  client: PersonClient,
  codex: { queueTurn(turn: unknown): Promise<void> },
  conversationId: string,
  abort: AbortSignal,
): Promise<{ readonly waiting: string; readonly nextReply: string }> {
  const send = (text: string) => sendText(client, conversationId, text)
  const messageOf = async (text: string) => {
    const view = await client.calls.sessions.get({ conversationId })
    return view.messages.find((each) => each.userText === text)
  }
  const failing = "message that fails while another waits"
  const waiting = "message waiting behind the failure"
  const nextReply = "Answered the newer message."
  await codex.queueTurn({
    steps: [
      { do: "pause", ms: 2_500 },
      { do: "fail", message: "Provider overloaded (529). Try again shortly." },
    ],
  })
  await send(failing)
  await waitFor(
    () => messageOf(failing),
    (message) => message?.status === "running",
    abort,
    "the first message to run",
  )
  await send(waiting)
  await waitFor(
    () => messageOf(waiting),
    (message) => message?.status === "cancelled" && message.retryOwed === true,
    abort,
    "the waiting message to be owed after the failure ahead of it",
  )
  await codex.queueTurn({
    steps: [{ do: "text", chunks: [nextReply] }, { do: "end" }],
  })
  await send("message that goes past them both")
  const left = await waitFor(
    () => messageOf(waiting),
    (message) => message?.notSent === true,
    abort,
    "the message left behind to read as not sent",
  )
  assert.equal(left?.retryOwed, undefined)
  assert.equal((await messageOf(failing))?.notSent, undefined)
  return { waiting, nextReply }
}

export function setAgentIdleSeconds(namespace: string, seconds: number): void {
  const configPath = join(namespace, "config.json")
  const existing = JSON.parse(readFileSync(configPath, "utf8")) as Record<string, unknown>
  const limits =
    typeof existing.limits === "object" && existing.limits !== null
      ? (existing.limits as Record<string, unknown>)
      : {}
  writeFileSync(
    configPath,
    JSON.stringify({ ...existing, limits: { ...limits, agentIdleSeconds: seconds } }),
  )
}

export function setReviewWaitSeconds(namespace: string, seconds: number): void {
  const configPath = join(namespace, "config.json")
  const existing = JSON.parse(readFileSync(configPath, "utf8")) as Record<string, unknown>
  const agents =
    typeof existing.agents === "object" && existing.agents !== null
      ? (existing.agents as Record<string, unknown>)
      : {}
  writeFileSync(
    configPath,
    JSON.stringify({
      ...existing,
      agents: { ...agents, reviewWaitSeconds: seconds },
    }),
  )
}

export function agentControlDir(namespace: string, agent: string): string {
  const configPath = join(namespace, "config.json")
  const existing = JSON.parse(readFileSync(configPath, "utf8")) as {
    readonly agents?: {
      readonly runtimes?: Readonly<Record<string, { readonly args?: readonly string[] }>>
    }
  }
  const runtimes = existing.agents?.runtimes
  const args =
    runtimes !== undefined && Object.hasOwn(runtimes, agent)
      ? runtimes[agent]?.args
      : undefined
  const index = args?.indexOf("--control") ?? -1
  const dir = index >= 0 ? args?.[index + 1] : undefined
  if (dir === undefined || dir.length === 0) {
    throw new Error(`no --control folder configured for agent ${agent}`)
  }
  return dir
}

export async function followedView(
  client: PersonClient,
  conversationId: string,
  abort: AbortSignal,
): Promise<ConversationView> {
  let resolveView!: (view: ConversationView) => void
  let rejectView!: (error: Error) => void
  const first = new Promise<ConversationView>((resolve, reject) => {
    resolveView = resolve
    rejectView = reject
  })
  const onAbort = () => rejectView(new Error("aborted waiting for followed view"))
  abort.addEventListener("abort", onAbort, { once: true })
  const opening = client.subscriptions.view(conversationId, {
    view: (frame) => resolveView(frame.view),
    ended: (end) => rejectView(new Error(`followed view ended: ${end.reason}`)),
  })
  try {
    return await Promise.race([first, opening.then(() => first)])
  } finally {
    abort.removeEventListener("abort", onAbort)
    const sub = await opening.catch(() => undefined)
    await sub?.close().catch(() => undefined)
  }
}
