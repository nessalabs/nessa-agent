import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { Locator, Page } from "playwright"
import {
  waitFor,
  type AgentFrame,
  type AgentHandle,
  type PersonClient,
} from "../../src/index.ts"
import { chat, openChat } from "../../turns/pages/chat.ts"
import { sendFromDock, STEP_MS, waitForTurn } from "../../turns/turns.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

export const PROJECT = "payments"
export const SCREEN_PROMPT = "Screen this ask."
export const DECISIONS_ENTRY = ".decisions-entry"

const SERVER = "nessa-agents"

type Step = Readonly<Record<string, unknown>>

type Choice = {
  readonly label: string
  readonly consequence: string
  readonly undo: "easy" | "costly"
}

export type AskArguments = {
  readonly question: string
  readonly choices: readonly [Choice, Choice]
  readonly recommended: number
  readonly reason: string
  readonly assumptions?: readonly { readonly text: string; readonly basis: "guess" }[]
}

type Json = Readonly<Record<string, unknown>>

export type ToolCall = {
  readonly title: string
  readonly status: string | undefined
  readonly output: string
}

export type HelperTurn = {
  readonly prompt: string
  readonly frames: readonly AgentFrame[]
}

export function toolStep(
  tool: string,
  args: Json,
  saved: { readonly save: string; readonly keepErrors?: true },
): Step {
  return {
    do: "tool",
    title: tool,
    call: { server: SERVER, tool, arguments: args },
    ...saved,
  }
}

export function readContextStep(askingConversationId: string): Step {
  return toolStep(
    "helper_read_project_context",
    { askingConversationId },
    { save: "ctx" },
  )
}

export function screenStep(verdict: Json, save = "screened"): Step {
  return toolStep(
    "decision_screen",
    { askId: "${ctx.openAskId}", ...verdict },
    { save, keepErrors: true },
  )
}

export function askOwnerTurn(
  ask: AskArguments,
  after: readonly Step[] = [{ do: "end" }],
): { readonly steps: readonly Step[] } {
  return {
    steps: [
      toolStep("ask_owner", ask, { save: "asked" }),
      { do: "text", chunks: ["Waiting on your decision."] },
      ...after,
    ],
  }
}

export function screeningTurn(steps: readonly Step[]): {
  readonly when: string
  readonly steps: readonly Step[]
} {
  return { when: SCREEN_PROMPT, steps }
}

export function learnPrompt(askId: string): string {
  return `Learn from confirmed decision learn-${askId}.`
}

export async function openScreenedProject(
  client: PersonClient,
  options: { readonly notes?: string; readonly coordinator: boolean },
) {
  const { agents } = await client.calls.agents.list()
  const modelOf = (name: string) => {
    const agent = agents.find((each) => each.agent === name)
    const model = agent?.defaultModel ?? agent?.models[0]?.modelId
    assert.ok(model, `the gateway offers a model for ${name}`)
    return model
  }
  const created = (
    await client.calls.projects.create(
      { name: PROJECT, agent: "codex", model: modelOf("codex"), ...options },
      { requestId: randomUUID() },
    )
  ).channel
  const projectId = created.channelId
  let { rev } = (await client.calls.sessions.getDecisionOverview({ projectId })).helper
  for (const change of [
    { kind: "own" },
    { kind: "set", key: "screen", value: true },
    { kind: "setModel", agent: "claude", model: modelOf("claude") },
  ] as const) {
    const saved = await client.calls.sessions.setDecisionHelper({
      projectId,
      change,
      baseRev: rev,
    })
    rev = saved.helper.rev
  }
  const { own } = (await client.calls.sessions.getDecisionOverview({ projectId })).helper
  assert.equal(own?.screen, true, "the project screens its asks")
  assert.equal(own?.sendBack, false, "sending asks back is off until it is turned on")
  return {
    projectId,
    folder: created.folder,
    coordinatorId: created.coordinatorConversationId,
  }
}

export async function newProjectChat(
  client: PersonClient,
  codex: AgentHandle,
  projectId: string,
  abort: AbortSignal,
): Promise<string> {
  const created = await newChat(client, {
    conversationId: randomUUID(),
    requestId: randomUUID(),
    agent: "codex",
    channelId: projectId,
  })
  const { conversationId } = created
  const greeting = "hello"
  await codex.queueTurn({
    steps: [{ do: "text", chunks: ["Ready."] }, { do: "end" }],
  })
  await sendText(client, conversationId, greeting)
  await waitForTurn(
    client,
    conversationId,
    new Set(),
    greeting,
    abort,
    "the chat's first turn",
  )
  return conversationId
}

export async function openProject(page: Page): Promise<void> {
  await page
    .locator(".workspace-sidebar nav")
    .getByText(PROJECT, { exact: true })
    .first()
    .click({ timeout: STEP_MS })
}

export async function openProjectChat(
  page: Page,
  conversationId: string,
): Promise<Locator> {
  const dock = await openChat(page, conversationId)
  await page
    .locator(`${chat.row(conversationId)}[aria-selected="true"]`)
    .first()
    .waitFor({ state: "visible", timeout: STEP_MS })
  return dock
}

export async function sayInChat(
  client: PersonClient,
  page: Page,
  conversationId: string,
  text: string,
): Promise<ReadonlySet<string>> {
  const dock = await openProjectChat(page, conversationId)
  return sendFromDock(client, conversationId, dock, text)
}

export async function sayAndWait(
  client: PersonClient,
  page: Page,
  conversationId: string,
  text: string,
  abort: AbortSignal,
): Promise<void> {
  const seen = await sayInChat(client, page, conversationId, text)
  const { turn } = await waitForTurn(
    client,
    conversationId,
    seen,
    text,
    abort,
    `the agent's turn for "${text}"`,
  )
  assert.equal(turn.status, "completed")
}

export async function openDecisions(page: Page): Promise<Locator> {
  await page.locator(DECISIONS_ENTRY).click({ timeout: STEP_MS })
  const view = page.locator(chat.decisionsView)
  await view.waitFor({ state: "visible", timeout: STEP_MS })
  return view
}

export async function closeDecisions(view: Locator): Promise<void> {
  await view
    .getByRole("button", { name: "Close", exact: true })
    .click({ timeout: STEP_MS })
  await view.waitFor({ state: "detached", timeout: STEP_MS })
}

export async function askOf(client: PersonClient, conversationId: string) {
  return (await client.calls.sessions.list()).conversations.find(
    (each) => each.conversationId === conversationId,
  )?.ask
}

export async function waitForShownAsk(
  client: PersonClient,
  conversationId: string,
  abort: AbortSignal,
) {
  const ask = await waitFor(
    () => askOf(client, conversationId),
    (found) => found?.shownAtMs !== undefined,
    abort,
    `the ask in ${conversationId} to reach the person`,
  )
  assert.ok(ask)
  return ask
}

export async function outcomeOf(
  client: PersonClient,
  conversationId: string,
  askId: string,
) {
  return (await client.calls.sessions.listDecisions({ conversationId })).decisions.find(
    (each) => each.ask.askId === askId,
  )?.outcome
}

function json(value: unknown): Json {
  return typeof value === "object" && value !== null ? (value as Json) : {}
}

function blockText(value: unknown): string {
  return Array.isArray(value)
    ? value
        .map((block) => {
          const text = json(block).text ?? json(json(block).content).text
          return typeof text === "string" ? text : ""
        })
        .join("\n")
    : ""
}

function promptText(entry: AgentFrame): string | undefined {
  const frame = json(entry.frame)
  if (entry.direction !== "received" || frame.method !== "session/prompt")
    return undefined
  return blockText(json(frame.params).prompt)
}

function answersTo(
  frames: readonly AgentFrame[],
  direction: AgentFrame["direction"],
  id: unknown,
): number {
  return frames.findIndex((entry) => {
    const frame = json(entry.frame)
    return entry.direction === direction && frame.method === undefined && frame.id === id
  })
}

export function helperPrompts(
  frames: readonly AgentFrame[],
  saying: string,
): readonly string[] {
  return frames.flatMap((entry) => {
    const text = promptText(entry)
    return text?.includes(saying) ? [text] : []
  })
}

export function screenedAskIds(frames: readonly AgentFrame[]): readonly string[] {
  return helperPrompts(frames, SCREEN_PROMPT).map((prompt) => {
    const asked = /<untrusted_ask>\n([\s\S]*?)\n<\/untrusted_ask>/.exec(prompt)?.[1]
    assert.ok(asked, "a screening prompt carries its ask as untrusted data")
    return String(json(JSON.parse(asked)).askId)
  })
}

export async function waitForHelperTurn(
  helper: AgentHandle,
  saying: string,
  abort: AbortSignal,
  from = 0,
): Promise<HelperTurn> {
  const read = async (): Promise<HelperTurn | undefined> => {
    const frames = (await helper.frames()).slice(from)
    const at = frames.findIndex((entry) => promptText(entry)?.includes(saying))
    if (at < 0) return undefined
    const rest = frames.slice(at)
    const end = answersTo(rest, "sent", json(rest[0]?.frame).id)
    if (end < 0) return undefined
    return { prompt: promptText(rest[0]) ?? "", frames: rest.slice(0, end) }
  }
  const turn = await waitFor(
    read,
    (found) => found !== undefined,
    abort,
    `the helper's turn "${saying}" to end`,
  )
  assert.ok(turn)
  return turn
}

export function toolCalls(frames: readonly AgentFrame[]): readonly ToolCall[] {
  const calls = new Map<string, ToolCall>()
  for (const entry of frames) {
    const frame = json(entry.frame)
    if (entry.direction !== "sent" || frame.method !== "session/update") continue
    const update = json(json(frame.params).update)
    const id = String(update.toolCallId)
    const status = typeof update.status === "string" ? update.status : undefined
    if (update.sessionUpdate === "tool_call")
      calls.set(id, { title: String(update.title), status, output: "" })
    const started = calls.get(id)
    if (update.sessionUpdate === "tool_call_update" && started)
      calls.set(id, {
        ...started,
        status: status ?? started.status,
        output: blockText(update.content) || started.output,
      })
  }
  return [...calls.values()]
}

export function toolResult(calls: readonly ToolCall[], title: string): Json {
  const call = calls.find((each) => each.title === title)
  assert.ok(call, `the helper called ${title}`)
  return json(JSON.parse(call.output))
}

export function permissionAnswers(
  frames: readonly AgentFrame[],
): ReadonlyMap<string, unknown> {
  return new Map(
    frames.flatMap((entry, at) => {
      const frame = json(entry.frame)
      if (entry.direction !== "sent" || frame.method !== "session/request_permission")
        return []
      const rest = frames.slice(at)
      const answer = rest[answersTo(rest, "received", frame.id)]
      const title = String(json(json(frame.params).toolCall).title)
      return [[title, json(json(json(answer?.frame).result).outcome).optionId] as const]
    }),
  )
}
