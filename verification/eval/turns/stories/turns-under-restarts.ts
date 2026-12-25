import type { SessionView } from "@nessa/client/internal"
import type { Action, CheckContext, Invariant, RecordSnapshot } from "../../src/api.ts"
import { gateway, mock, modelRun, nessaClient, waitFor } from "../../src/index.ts"
import { CONVERSATION_VIEWS, conversationRecords } from "../records/conversations.ts"
import { listedModels, otherModel } from "../pages/listed-models.ts"
import { newChat, preparedMessage, sendText, stopTurnOf } from "../../src/client-steps.ts"

const TERMINAL = new Set(["completed", "failed", "cancelled"])
const INTO_TURN = "Steer into turn "
const INTO_IDLE = "Steer while idle "

type Message = SessionView["messages"][number]

function cutOffInsideTurn(message: Message): boolean {
  return (
    message.status === "unresolved" &&
    message.retryOwed !== true &&
    message.parts.length === 0 &&
    message.userText.startsWith(INTO_TURN) &&
    message.resumedFrom === undefined
  )
}

function atRest(message: Message): boolean {
  return TERMINAL.has(message.status) || cutOffInsideTurn(message)
}

const chatIdsByWorld = new WeakMap<object, string[]>()

function chatsOf(world: object): string[] {
  let ids = chatIdsByWorld.get(world)
  if (!ids) {
    ids = []
    chatIdsByWorld.set(world, ids)
  }
  return ids
}

function viewsOf(snapshot: RecordSnapshot): readonly SessionView[] {
  return (snapshot[CONVERSATION_VIEWS] ?? []).map((row) => row.value as SessionView)
}

function withViews(
  snapshot: RecordSnapshot,
  mutate: (views: readonly SessionView[]) => readonly SessionView[],
): RecordSnapshot {
  const next = mutate(viewsOf(snapshot)).map((view) => ({
    record: CONVERSATION_VIEWS,
    key: [view.sessionId] as const,
    value: view,
  }))
  return {
    ...snapshot,
    [CONVERSATION_VIEWS]: next,
  }
}

const sendTurn: Action = {
  name: "send-turn",
  async run(context, random) {
    const client = await context.people.owner.app()
    const codex = context.world.agent("codex")
    const ids = chatsOf(context.world)
    let conversationId =
      ids.length > 0 && random.next() < 0.7 ? random.pick(ids) : undefined
    if (conversationId === undefined) {
      const created = await newChat(client, {
        agent: "codex",
        approvalMode: "ask",
      }).catch(() => null)
      if (!created) return
      conversationId = created.sessionId
      ids.push(conversationId)
    } else {
      const reachable = await client.sessions
        .get({ sessionId: conversationId })
        .catch(() => null)
      if (!reachable) return
    }
    const token = `chaos-${random.int(1_000_000)}`
    const asksPermission = random.next() < 0.25
    const prepared = await preparedMessage(conversationId, `Prompt ${token}`)
    await codex
      .queueTurn({
        steps: asksPermission
          ? [
              {
                do: "permission",
                title: `Chaos review ${token}`,
                kind: "execute",
                rawInput: { command: `echo ${token}` },
                allow: [{ do: "text", chunks: [`Allowed ${token}`] }, { do: "end" }],
                deny: [{ do: "text", chunks: [`Denied ${token}`] }, { do: "end" }],
              },
            ]
          : [{ do: "text", chunks: [`Reply ${token}`] }, { do: "end" }],
      })
      .catch((error: unknown) => {
        const cause =
          typeof error === "object" && error !== null && "cause" in error
            ? (error as { cause?: { code?: unknown } }).cause
            : undefined
        if (cause?.code !== "EEXIST") throw error
      })
    const submitted = await client.chat
      .send(prepared)
      .then(() => true)
      .catch(() => false)
    if (!submitted) {
      await waitFor(
        async () =>
          (await client.sessions.get({ sessionId: conversationId }).catch(() => null)) !==
          null,
        (up) => up,
        context.abort,
        "gateway to recover before retrying queued chaos turn",
      )
      await client.chat.send(prepared).catch(() => undefined)
    }
  },
}

const steerTurn: Action = {
  name: "steer-turn",
  async run(context, random) {
    const ids = chatsOf(context.world)
    if (ids.length === 0) return
    const client = await context.people.owner.app()
    const conversationId = random.pick(ids)
    const token = `steer-${random.int(1_000_000)}`
    const view = await client.sessions
      .get({ sessionId: conversationId })
      .catch(() => null)
    if (!view) return
    const resuming = view.messages.some(
      (message) => message.status === "unresolved" && !cutOffInsideTurn(message),
    )
    if (resuming) return
    const busy = view.messages.some(
      (message) => message.status === "running" || message.status === "queued",
    )
    const prepared = await preparedMessage(
      conversationId,
      `${busy ? INTO_TURN : INTO_IDLE}${token}`,
      { mode: "steering" },
    )
    await client.chat.send(prepared).catch(() => undefined)
  },
}

const stopTurn: Action = {
  name: "stop-turn",
  async run(context, random) {
    const ids = chatsOf(context.world)
    if (ids.length === 0) return
    const client = await context.people.owner.app()
    const { executionTargets } = await nessaClient()
    const conversationId = random.pick(ids)
    const view = await client.sessions
      .get({ sessionId: conversationId })
      .catch(() => null)
    if (!view) return
    const [running] = executionTargets(view)
    if (!running) return
    await stopTurnOf(client, running).catch(() => undefined)
  },
}

const answerReview: Action = {
  name: "answer-review",
  async run(context, random) {
    const ids = chatsOf(context.world)
    if (ids.length === 0) return
    const client = await context.people.owner.app()
    const { permissionTargets } = await nessaClient()
    for (const conversationId of ids) {
      const view = await client.sessions
        .get({ sessionId: conversationId })
        .catch(() => null)
      const entry = view?.permissions[0]
      if (!entry) continue
      const detail = await client.chat
        .readReview({ sessionId: conversationId, reviewId: entry.reviewId })
        .catch(() => null)
      if (!detail) continue
      const effect = random.next() < 0.7 ? "allow" : "deny"
      const option =
        detail.options.find((each) => each.effect === effect) ?? detail.options[0]
      if (!option) continue
      const [target] = permissionTargets({
        sessionId: conversationId,
        permissions: [
          {
            reviewId: entry.reviewId,
            turnId: detail.turnId,
            permissionId: detail.permissionId,
            options: detail.options,
          },
        ],
      })
      if (target) {
        await client.chat.answerReview(target, option.id).catch(() => undefined)
      }
      return
    }
  },
}

const changeModel: Action = {
  name: "change-model",
  async run(context, random) {
    const ids = chatsOf(context.world)
    if (ids.length === 0) return
    const client = await context.people.owner.app()
    const conversationId = random.pick(ids)
    const view = await client.sessions
      .get({ sessionId: conversationId })
      .catch(() => null)
    const models = await listedModels(client).catch(() => [])
    const now = models.find(
      (each) =>
        each.agent === view?.runtime?.agent && each.modelId === view.runtime.model,
    )
    const other = otherModel(models, now)
    if (!other) return
    await client.sessions
      .setModel({ sessionId: conversationId, model: other.modelId })
      .catch(() => undefined)
  },
}

const closeChat: Action = {
  name: "close-chat",
  async run(context, random) {
    const ids = chatsOf(context.world)
    if (ids.length === 0) return
    const client = await context.people.owner.app()
    await client.sessions.close({ sessionId: random.pick(ids) }).catch(() => undefined)
  },
}

async function settleAtRest(context: CheckContext): Promise<void> {
  const client = await context.people.owner.app()
  const { permissionTargets } = await nessaClient()
  const ids = chatsOf(context.world)

  if (ids.length === 0) {
    const created = await newChat(client, {
      agent: "codex",
      approvalMode: "ask",
    })
    ids.push(created.sessionId)
    await context.world.agent("codex").queueTurn({
      steps: [{ do: "text", chunks: ["Baseline settled turn."] }, { do: "end" }],
    })
    await sendText(client, created.sessionId, "baseline settle prompt")
  }

  await waitFor(
    async () => {
      for (const conversationId of ids) {
        const view = await client.sessions
          .get({ sessionId: conversationId })
          .catch(() => null)
        if (!view) return false
        for (const entry of view.permissions) {
          const detail = await client.chat
            .readReview({ sessionId: conversationId, reviewId: entry.reviewId })
            .catch(() => null)
          const option = detail?.options[0]
          if (detail && option) {
            const [target] = permissionTargets({
              sessionId: conversationId,
              permissions: [
                {
                  reviewId: entry.reviewId,
                  turnId: detail.turnId,
                  permissionId: detail.permissionId,
                  options: detail.options,
                },
              ],
            })
            if (target) {
              await client.chat.answerReview(target, option.id).catch(() => undefined)
            }
          }
        }
        if (
          view.permissions.length > 0 ||
          view.pending.length > 0 ||
          view.approvalModeChange !== undefined ||
          view.modelChange !== undefined ||
          view.messages.some((message) => !atRest(message))
        ) {
          return false
        }
      }
      return true
    },
    (settled) => settled,
    context.abort,
    "all chaos conversations to settle at rest",
  )
}

const noChatLeftAtWork: Invariant = {
  name: "no-chat-left-at-work",
  rule: "TURN-011",
  records: [CONVERSATION_VIEWS],
  faults: ["restart"],
  control: {
    name: "a conversation still has an open permission at rest",
    plant: (snapshot) =>
      withViews(snapshot, (views) =>
        views.length === 0
          ? views
          : [
              {
                ...views[0],
                permissions: [
                  {
                    reviewId: "planted-review",
                    origin: "harness",
                    toolName: "planted",
                    title: "Planted",
                    kind: "execute",
                  } as SessionView["permissions"][number],
                ],
              },
              ...views.slice(1),
            ],
      ),
  },
  check(snapshot) {
    for (const view of viewsOf(snapshot)) {
      if (view.permissions.length > 0)
        return {
          holds: false,
          why: `${view.sessionId} still has ${view.permissions.length} open permission(s)`,
        }
      if (view.pending.length > 0)
        return {
          holds: false,
          why: `${view.sessionId} still has ${view.pending.length} pending item(s)`,
        }
      if (view.approvalModeChange !== undefined)
        return {
          holds: false,
          why: `${view.sessionId} still has an unfinished approvalModeChange`,
        }
      if (view.modelChange !== undefined)
        return {
          holds: false,
          why: `${view.sessionId} still has an unfinished modelChange`,
        }
    }
    return { holds: true }
  },
}

const everyMessageEndedOnce: Invariant = {
  name: "every-message-ended-once",
  rule: "MIDTURN-003",
  records: [CONVERSATION_VIEWS],
  faults: ["restart"],
  control: {
    name: "a message sent to an idle chat is left unresolved at rest",
    plant: (snapshot) =>
      withViews(snapshot, (views) => {
        const targetIndex = views.findIndex((view) => view.messages.length > 0)
        if (targetIndex < 0) return views
        return views.map((view, index) =>
          index === targetIndex
            ? {
                ...view,
                messages: [
                  {
                    ...view.messages[0],
                    userText: `${INTO_IDLE}planted`,
                    status: "unresolved" as const,
                    parts: [],
                  },
                  ...view.messages.slice(1),
                ],
              }
            : view,
        )
      }),
  },
  check(snapshot) {
    for (const view of viewsOf(snapshot)) {
      const seen = new Set<string>()
      for (const message of view.messages) {
        if (!atRest(message))
          return {
            holds: false,
            why: `${view.sessionId} message ${message.turnId} has non-terminal status ${message.status}`,
          }
        if (seen.has(message.turnId))
          return {
            holds: false,
            why: `${view.sessionId} duplicated turnId ${message.turnId}`,
          }
        seen.add(message.turnId)
      }
    }
    return { holds: true }
  },
}

const transcriptCompleteAtRest: Invariant = {
  name: "transcript-complete-at-rest",
  rule: "MIDTURN-004",
  records: [CONVERSATION_VIEWS],
  faults: ["restart"],
  control: {
    name: "a conversation transcript is incomplete at rest",
    plant: (snapshot) =>
      withViews(snapshot, (views) =>
        views.length === 0
          ? views
          : [
              {
                ...views[0],
                transcriptState: "unavailable" as SessionView["transcriptState"],
              },
              ...views.slice(1),
            ],
      ),
  },
  check(snapshot) {
    for (const view of viewsOf(snapshot)) {
      if (view.transcriptState !== "complete")
        return {
          holds: false,
          why: `${view.sessionId} transcriptState is ${view.transcriptState}`,
        }
    }
    return { holds: true }
  },
}

export default modelRun({
  name: "turns-under-restarts",
  rules: ["TURN-011", "MIDTURN-003", "MIDTURN-004"],
  needs: ["world.local", "agent.mock"],
  world: {
    gateway: gateway.local(),
    agents: { codex: mock.codex() },
    records: [conversationRecords],
  },
  actions: [sendTurn, steerTurn, stopTurn, answerReview, changeModel, closeChat],
  invariants: [],
  settle: settleAtRest,
  atEnd: [noChatLeftAtWork, everyMessageEndedOnce, transcriptCompleteAtRest],
  envelope: { faults: ["restart"] },
  steps: 30,
})
