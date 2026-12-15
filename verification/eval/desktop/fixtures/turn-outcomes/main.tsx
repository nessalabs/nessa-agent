import {
  NessaConversationMutationError,
  NessaRpcError,
  type ConversationView,
} from "@nessa/client"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { ClockProvider, monotonicElapsed } from "../../../../../src/clock"
import { changeFeatures } from "../../../../../src/desktop/app-mode"
import { createDesktopDependencies } from "../../../../../src/desktop/dependencies"
import { makeDesktopStore } from "../../../../../src/desktop/store"
import { DesktopWindow } from "../../../../../src/desktop/ui/desktop-window"
import { DesktopIconFamilyProvider } from "../../../../../src/desktop/ui/icons"
import { WidgetRegistryProvider } from "../../../../../src/desktop/widgets"
import {
  followWorkspace,
  gatewaySource,
  loadWorkspace,
  openSession,
  selectChannel,
} from "../../../../../src/desktop/workspace"
import {
  fakeGateway,
  GATEWAY_NOW_MS,
  gatewayConversationIds,
  row,
  view,
} from "../../../../../src/desktop/workspace/adapters/gateway/fake-gateway"
import {
  fixtureListing,
  learnFixtureAgents,
} from "../../../../../src/desktop/workspace/adapters/in-memory/fixture-catalog"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../../../../src/desktop/styles.css"

const sessionId = gatewayConversationIds.a
const current = { agent: "codex", model: "gpt-6-astra" } as const
const now = () => GATEWAY_NOW_MS
const state = new URLSearchParams(location.search).get("state")
const running = state === "waiting" || state === "decisions"
const team = state === "team-retry"
const approval = state === "approval"
const gateway = fakeGateway()
learnFixtureAgents()
gateway.agentsCatalog = fixtureListing
changeFeatures({ kind: "mode", mode: "advanced" })

type Turn = ConversationView["messages"][number]

function turn(
  turn: number,
  userText: string,
  status: Turn["status"],
  text?: string,
): Turn {
  return {
    turn,
    executionId: `turn-${turn}`,
    userText,
    status,
    attachments: [],
    files: [],
    parts: text ? [{ offset: 0, kind: "text", text, toolId: "", noticeId: "" }] : [],
  }
}

const outcomes: Turn[] = [
  { ...turn(0, "Check the deploy.", "failed"), error: "Provider connection lost" },
  turn(1, "Keep going.", "cancelled", "The build finished. Checking the preview."),
  turn(2, "Check the staging logs.", "unresolved"),
  {
    ...turn(3, "Ship it.", "failed"),
    error: "Budget exhausted",
    budgetExhausted: { scope: "team", period: "month", periodEndMs: now() + 86_400_000 },
  },
]
const first = turn(
  0,
  "Review the release notes.",
  running ? "running" : "completed",
  running ? "Checking the changes." : "The release notes cover the latest changes.",
)
const atMs = now()
const afterExecutionId = first.executionId
const handoffs: ConversationView["handoffs"] = [
  { handoffId: "fork", kind: "fork", atMs, omittedTurns: 1 },
  {
    handoffId: "switch",
    kind: "switch",
    atMs,
    afterExecutionId,
    from: { agent: "codex", model: "gpt-5.6-sol" },
    to: current,
  },
  { handoffId: "restart", kind: "restart", atMs, afterExecutionId, to: current },
]

async function teamChannel() {
  const ownerId = "g_design"
  const { channelId } = await gateway.client.channels.create({
    requestId: "team",
    name: "Design",
    owner: { kind: "group", id: ownerId },
    coordinator: false,
    ...current,
  })
  const profileId = "pf_reviewer"
  gateway.profiles.push({
    profileId,
    ownerId,
    name: "Reviewer",
    ...current,
    approvalMode: "ask",
    connectorIds: [],
    boundConversations: 1,
  })
  gateway.profileBindings.set(sessionId, profileId)
  return channelId
}

const ask = {
  askId: "release",
  askedAtMs: now(),
  question: "Where should we publish the release notes?",
  choices: [
    { label: "On the website", consequence: "Anyone can read the notes." },
    { label: "In the app", consequence: "People see the notes after updating." },
  ],
  recommended: 0,
  reason: "The website already has a changelog.",
}
const messages = state === "outcomes" ? outcomes : [first]
const title = state === "outcomes" ? "Turn outcomes" : "Release notes"
const channelId = team ? await teamChannel() : undefined
gateway.rows.set(
  sessionId,
  row(sessionId, {
    title,
    running,
    preview: messages.at(-1)?.userText,
    updatedAtMs: now(),
    channelId,
    ...(state === "decisions" ? { ask } : {}),
  }),
)
const initial = view(sessionId, {
  title,
  messages,
  model: current.model,
  runtime: {
    ...current,
    provider: "openai",
    workspace: "/workspace",
    modelName: "GPT-6 Astra",
    contextWindowTokens: 128000,
    reasoning: true,
  },
  handoffs: state === "handoff" ? handoffs : [],
})
gateway.views.set(sessionId, initial)

if (team || state === "retry") {
  gateway.once("send", async () => {
    throw new NessaConversationMutationError(
      sessionId,
      "action",
      "message",
      new NessaRpcError("selection_changed", "Selection changed"),
      async () => {},
    )
  })
}
if (approval) {
  gateway.views.set(sessionId, {
    ...initial,
    approvalMode: "full",
    approvalModes: [
      ...initial.approvalModes,
      { id: "full", name: "Full", description: "Full access" },
    ],
  })
  gateway.once("switchAgent", async (apply) => {
    gateway.views.set(sessionId, initial)
    return apply()
  })
}

const workspace = gatewaySource({
  connect: async () => gateway.client,
  clock: {
    now,
    after: (ms, run) => {
      const timer = window.setTimeout(run, ms)
      return () => window.clearTimeout(timer)
    },
  },
})
const dependencies = createDesktopDependencies({ workspace, now })
const store = makeDesktopStore(dependencies)
store.dispatch(followWorkspace())
await store.dispatch(loadWorkspace())
if (channelId) store.dispatch(selectChannel({ channelId }))
store.dispatch(openSession({ sessionId }))

const root = document.getElementById("root")
if (!root) throw new Error("Missing fixture root")
createRoot(root).render(
  <Provider store={store}>
    <WidgetRegistryProvider registry={dependencies.widgets}>
      <ClockProvider now={now} elapsed={monotonicElapsed()}>
        <DesktopIconFamilyProvider>
          <DesktopWindow hostKind="browser" browserSurface inspectable={false} />
        </DesktopIconFamilyProvider>
      </ClockProvider>
    </WidgetRegistryProvider>
  </Provider>,
)
