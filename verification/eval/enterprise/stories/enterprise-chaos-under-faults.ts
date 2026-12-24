import type { SessionView } from "@nessa/client/internal"
import type { Action, CheckContext, Invariant, RecordSnapshot } from "../../src/api.ts"
import {
  authorityActions,
  authorityEndInvariants,
  authorityStepInvariants,
  enterprise,
  mock,
  modelRun,
  settleAuthority,
  waitFor,
} from "../../src/index.ts"
import {
  CONVERSATION_VIEWS,
  conversationRecords,
} from "../../turns/records/conversations.ts"
import { newChat, preparedMessage, sendText } from "../../src/client-steps.ts"

const TERMINAL = new Set(["completed", "failed", "cancelled"])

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
  const rows = Object.hasOwn(snapshot, CONVERSATION_VIEWS)
    ? (snapshot[CONVERSATION_VIEWS] ?? [])
    : []
  return rows.map((row) => row.value as SessionView)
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
  return { ...snapshot, [CONVERSATION_VIEWS]: next }
}

async function queueTurnOrSkip(
  codex: ReturnType<CheckContext["world"]["agent"]>,
  turn: unknown,
): Promise<void> {
  await codex.queueTurn(turn).catch((error: unknown) => {
    const cause =
      typeof error === "object" && error !== null && "cause" in error
        ? (error as { cause?: { code?: unknown } }).cause
        : undefined
    if (cause?.code !== "EEXIST") throw error
  })
}

const sendEnterpriseTurn: Action = {
  name: "send-enterprise-turn",
  async run(context, random) {
    const client = await context.people.owner.app()
    const codex = context.world.agent("codex")
    const ids = chatsOf(context.world)
    let conversationId =
      ids.length > 0 && random.next() < 0.7 ? random.pick(ids) : undefined
    if (conversationId === undefined) {
      const created = await newChat(client, { agent: "codex" }).catch(() => null)
      if (!created) return
      conversationId = created.sessionId
      ids.push(conversationId)
    } else {
      const reachable = await client.sessions
        .get({ sessionId: conversationId })
        .catch(() => null)
      if (!reachable) return
    }
    const token = `ent-chaos-${random.int(1_000_000)}`
    const prepared = await preparedMessage(conversationId, `Prompt ${token}`)
    await queueTurnOrSkip(codex, {
      steps: [{ do: "text", chunks: [`Reply ${token}`] }, { do: "end" }],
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
        "gateway to recover before retrying enterprise chaos turn",
      )
      await client.chat.send(prepared).catch(() => undefined)
    }
  },
}

const restartLeader: Action = {
  name: "restart-leader",
  async run(context) {
    await context.world.server.restart().catch(() => undefined)
  },
}

const createTeamGroup: Action = {
  name: "create-team-group",
  async run(context, random) {
    const client = await context.people.owner.client()
    const listed = await client.organization.listGroups().catch(() => null)
    const root = listed?.items.find((each) => each.parentId === null)
    if (!listed || !root) return
    await client.organization
      .createGroup({
        ifRevision: listed.revision,
        parentId: root.groupId,
        name: `chaos-team-${random.int(1_000_000)}`,
      })
      .catch(() => undefined)
  },
}

async function settleAtRest(context: CheckContext): Promise<void> {
  const client = await context.people.owner.app()
  const ids = chatsOf(context.world)

  const hasMessage = await waitFor(
    async () => {
      const listed = await client.sessions.list().catch(() => null)
      if (!listed) return undefined
      for (const summary of listed.items) {
        const view = await client.sessions
          .get({ sessionId: summary.sessionId })
          .catch(() => null)
        if (!view) return undefined
        if (view.messages.length > 0) return true
      }
      return false
    },
    (result): result is boolean => result !== undefined,
    context.abort,
    "gateway to list enterprise chaos conversations before settling",
  )

  if (!hasMessage) {
    const created = await newChat(client, { agent: "codex" })
    ids.push(created.sessionId)
    await queueTurnOrSkip(context.world.agent("codex"), {
      steps: [{ do: "text", chunks: ["Baseline settled turn."] }, { do: "end" }],
    })
    await sendText(client, created.sessionId, "baseline settle prompt")
  }

  await waitFor(
    async () => {
      const listed = await client.sessions.list().catch(() => null)
      if (!listed) return false
      for (const summary of listed.items) {
        const view = await client.sessions
          .get({ sessionId: summary.sessionId })
          .catch(() => null)
        if (!view) return false
        if (view.permissions.length > 0 || view.pending.length > 0) return false
        if (view.messages.some((message) => !TERMINAL.has(message.status))) return false
      }
      return true
    },
    (settled) => settled,
    context.abort,
    "all enterprise chaos turns to reach terminal state",
  )
}

const noChatWorkingAtRest: Invariant = {
  name: "no-chat-working-at-rest",
  rule: "ENTCHAOS-001",
  records: [CONVERSATION_VIEWS],
  faults: ["restart"],
  control: {
    name: "a conversation still has pending work at rest",
    plant: (snapshot) =>
      withViews(snapshot, (views) =>
        views.length === 0
          ? views
          : [
              {
                ...views[0]!,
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
      if (view.permissions.length > 0 || view.pending.length > 0) {
        return {
          holds: false,
          why: `${view.sessionId} still has ${view.permissions.length} permissions and ${view.pending.length} pending items`,
        }
      }
    }
    return { holds: true }
  },
}

const everyTurnTerminalAndUnique: Invariant = {
  name: "every-turn-terminal-and-unique",
  rule: "ENTCHAOS-001",
  records: [CONVERSATION_VIEWS],
  faults: ["restart"],
  control: {
    name: "a turn is left running at rest",
    plant: (snapshot) =>
      withViews(snapshot, (views) => {
        const idx = views.findIndex((view) => view.messages.length > 0)
        if (idx < 0) return views
        return views.map((view, index) =>
          index === idx
            ? {
                ...view,
                messages: [
                  { ...view.messages[0]!, status: "running" as const },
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
        if (!TERMINAL.has(message.status)) {
          return {
            holds: false,
            why: `${view.sessionId} turn ${message.turnId} stayed ${message.status}`,
          }
        }
        if (seen.has(message.turnId)) {
          return {
            holds: false,
            why: `${view.sessionId} duplicated turnId ${message.turnId}`,
          }
        }
        seen.add(message.turnId)
      }
    }
    return { holds: true }
  },
}

const transcriptsCompleteAtRest: Invariant = {
  name: "transcripts-complete-at-rest",
  rule: "ENTCHAOS-001",
  records: [CONVERSATION_VIEWS],
  faults: ["restart"],
  control: {
    name: "a transcript is unavailable at rest",
    plant: (snapshot) =>
      withViews(snapshot, (views) =>
        views.length === 0
          ? views
          : [
              {
                ...views[0]!,
                transcriptState: "unavailable" as SessionView["transcriptState"],
              },
              ...views.slice(1),
            ],
      ),
  },
  check(snapshot) {
    for (const view of viewsOf(snapshot)) {
      if (view.transcriptState !== "complete") {
        return {
          holds: false,
          why: `${view.sessionId} transcriptState is ${view.transcriptState}`,
        }
      }
    }
    return { holds: true }
  },
}

export default modelRun({
  name: "enterprise-chaos-under-faults",
  rules: ["ENTCHAOS-001", "ENTCHAOS-002"],
  needs: [
    "world.local",
    "agent.mock",
    "enterprise.authority",
    "fault.flags",
    "clock.warp.wall",
  ],
  world: {
    gateway: enterprise(),
    agents: { codex: mock.codex() },
    records: [conversationRecords],
  },
  actions: [sendEnterpriseTurn, restartLeader, createTeamGroup, ...authorityActions],
  invariants: [...authorityStepInvariants],
  settle: async (context) => {
    await settleAuthority(context)
    await settleAtRest(context)
  },
  atEnd: [
    noChatWorkingAtRest,
    everyTurnTerminalAndUnique,
    transcriptsCompleteAtRest,
    ...authorityEndInvariants,
  ],
  envelope: { faults: ["restart"] },
  steps: 24,
})
