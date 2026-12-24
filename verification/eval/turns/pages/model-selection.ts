import assert from "node:assert/strict"
import type { SessionView } from "@nessa/client/internal"
import type { Page } from "playwright"
import {
  NotReachedError,
  waitFor,
  type AgentHandle,
  type AgentKind,
  type CheckContext,
} from "../../src/index.ts"
import { chat, pickModel } from "./chat.ts"
import { replyText, seedConversation, sendFromDock, waitForTurn } from "../turns.ts"

export async function seedSelection(
  { world, people, abort }: CheckContext,
  from: AgentKind,
  to: AgentKind,
  mode: "ask" | "full" = "ask",
) {
  const client = await people.owner.app()
  const source = world.agent(from)
  const destination = world.agent(to)
  const seed = "Remember the blue lantern"
  const { conversationId, firstTurn } = await seedConversation(
    client,
    (turn) => source.queueTurn(turn),
    from,
    seed,
    abort,
    mode,
  )
  assert.equal(firstTurn.status, "completed")
  const before = await client.sessions.get({ sessionId: conversationId })
  assert.equal(before.approvalMode, mode)
  assert.equal(before.runtime?.agent, from)
  const { items: agents } = await client.agents.list()
  const current = agents
    .find((entry) => entry.agent === from)
    ?.models.find((model) => model.modelId === before.model)
  assert.ok(current)
  const next = agents.find((entry) => entry.agent === to)
  assert.ok(next)
  const target = next.models.find((model) =>
    from === to ? model.modelId !== current.modelId : model.modelId === next.defaultModel,
  )
  if (!target && from === "opencode" && to === "opencode" && next.models.length === 1)
    throw new NotReachedError(
      ["agent.mock.opencode"],
      "The gateway lists only the configured OpenCode model. A handoff needs a second model.",
    )
  assert.ok(target, `No selectable target for ${from} to ${to}`)
  return {
    client,
    sessionId: conversationId,
    firstTurn,
    current,
    target,
    source,
    destination,
    seed,
    abort,
  }
}

type Selection = Awaited<ReturnType<typeof seedSelection>>

export async function queueModelReply(agent: AgentHandle) {
  await agent.queueTurn({
    steps: [
      { do: "text", chunks: ["Running on ", "${configuration.model}"] },
      { do: "end" },
    ],
  })
}

export async function completedSelection(
  selection: Selection,
  page: Page,
  prompt: string,
  seen: ReadonlySet<string>,
  modelId = selection.target.modelId,
) {
  const { client, sessionId: conversationId, abort } = selection
  const pane = page.locator(chat.focusedPane)
  const reply = `Running on ${modelId}`
  const messages = pane.locator('.workspace-message[data-role="agent"]')
  await waitFor(
    async () => {
      const refused = await pane.locator(".workspace-unsent[data-unsent]").allInnerTexts()
      assert.deepEqual(refused, [], `Message refused: ${refused.join(" ")}`)
      return messages.filter({ hasText: reply }).isVisible()
    },
    Boolean,
    abort,
    "the selected model's reply in the conversation",
  )
  const { view, turn } = await waitForTurn(
    client,
    conversationId,
    seen,
    prompt,
    abort,
    `the message on ${modelId} to complete`,
  )
  assert.equal(turn.status, "completed")
  assert.equal(view.messages.filter((message) => message.userText === prompt).length, 1)
  assert.equal(view.model, modelId)
  assert.equal(view.runtime?.model, modelId)
  assert.equal(view.modelChange, undefined)
  assert.equal(replyText(turn), reply)
  return view
}

export async function sendSelection(selection: Selection, page: Page) {
  const { client, sessionId: conversationId, target, destination } = selection
  const dock = page.locator(chat.dock)
  await pickModel(page, dock, target.displayName)
  await queueModelReply(destination)
  const prompt = "What did I ask you to remember?"
  const seen = await sendFromDock(client, conversationId, dock, prompt)
  const view = await completedSelection(selection, page, prompt, seen)
  assert.equal(view.runtime?.agent, destination.kind)
  return view
}

export async function promptFrames(agent: AgentHandle) {
  return (await agent.frames()).flatMap(({ direction, frame }) => {
    const rpc = frame as {
      method?: string
      params?: { sessionId?: string; prompt?: unknown }
    }
    if (direction !== "received" || rpc.method !== "session/prompt") return []
    assert.ok(rpc.params?.sessionId)
    return [
      { sessionId: rpc.params.sessionId, prompt: JSON.stringify(rpc.params.prompt) },
    ]
  })
}

export async function assertClaudeControl(selection: Selection) {
  const { source, target } = selection
  const [first] = await promptFrames(source)
  const controls = (await source.frames()).flatMap(({ direction, frame }) => {
    const rpc = frame as {
      method?: string
      params?: { sessionId?: string; configId?: string; value?: string }
    }
    if (
      direction !== "received" ||
      rpc.method !== "session/set_config_option" ||
      rpc.params?.configId !== "model"
    )
      return []
    return [{ sessionId: rpc.params.sessionId, model: rpc.params.value }]
  })
  assert.deepEqual(controls, [{ sessionId: first.sessionId, model: target.modelId }])
}

export async function assertHandoff(
  selection: Selection,
  page: Page,
  view: SessionView,
  priorPrompts = 0,
) {
  const { firstTurn, current, target, source, destination, seed, abort } = selection
  assert.equal(view.handoffs.length, 1)
  const [handoff] = view.handoffs
  assert.equal(handoff.kind, "switch")
  assert.equal(handoff.afterTurnId, firstTurn.turnId)
  assert.deepEqual(handoff.from, { agent: source.kind, model: current.modelId })
  assert.deepEqual(handoff.to, { agent: destination.kind, model: target.modelId })
  const prompts = (await promptFrames(destination)).slice(priorPrompts)
  assert.equal(prompts.length, source.kind === destination.kind ? 2 : 1)
  const carried = prompts[prompts.length - 1]
  assert.ok(carried.prompt.includes(seed))
  assert.ok(carried.prompt.includes(replyText(firstTurn)))
  if (source.kind === destination.kind)
    assert.notEqual(carried.sessionId, prompts[0].sessionId)
  const lines = page.locator(chat.focusedPane).locator(chat.handoffLine)
  await waitFor(
    () => lines.allInnerTexts(),
    (texts) => texts.length === 1 && texts[0].includes(target.displayName),
    abort,
    "one handoff line naming the selected model",
  )
  assert.equal(await lines.getAttribute("data-handoff"), "switch")
}
