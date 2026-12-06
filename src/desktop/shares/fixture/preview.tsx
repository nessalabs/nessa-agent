import { useReducer } from "react"
import { combineReducers, configureStore } from "@reduxjs/toolkit"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../styles.css"

import { ClockProvider } from "../../../clock"
import { changeFeatures } from "../../app-mode"
import { sharedBoard } from "../../issues/model/board-key"
import { IssuesProvider, issuesReducer, withProjectTabs } from "../../issues"
import { inMemoryIssues } from "../../issues/adapters/in-memory/in-memory-issues"
import { initialWorkspace } from "../../workspace/application/workspace-state"
import { useWorkspaceSelector, workspaceReducer } from "../../workspace"
import { selectFocusedSessionId } from "../../workspace/adapters/store/selectors"
import { initialSidebarView, nextSidebarView } from "../../workspace/model/sidebar-view"
import { SidebarViewProvider } from "../../workspace/ui/chrome/sidebar-view"
import type { SessionSummary } from "../../workspace/model/workspace-index"
import { DecisionAnswersProvider } from "../../workspace/ui/decisions/decision-answers"
import type { SharesGateway } from "../adapters/shares-gateway"
import { reachedGatewayId, type ReachedGateways } from "../application/reached-gateways"
import type { Reached } from "../model/reached"
import { guestChats, type ProjectChats, type Share } from "../model/shares"
import { qualifyEntityId } from "../../workspace/model/gateway-id"
import { SharedIssue } from "../ui/shared-issue"
import { SharedProject } from "../ui/shared-project"
import { SharedWithYouPage } from "../ui/shared-with-you"
import { SharesProvider, useReachedShares } from "../ui/shares-context"
import "../ui/shares.css"

const now = 1_700_000_000_000
const project = "chan-atlas"
const owner = { kind: "person", id: "person-mira" } as const

const shares: Share[] = [
  {
    work: { kind: "channel", id: project },
    subject: { kind: "person", id: "person-you" },
    access: "read",
    ended: false,
    revision: 1,
    title: "Atlas site",
    owner,
    lead: "chat-lead",
  },
  {
    work: { kind: "issue", id: "issue-1" },
    subject: { kind: "person", id: "person-you" },
    access: "comment",
    ended: false,
    revision: 1,
    title: "Fix the hero image on small screens",
    owner,
  },
]

const chat = (
  id: string,
  title: string,
  preview: string,
  ago: number,
): SessionSummary => ({
  id,
  access: "read",
  channelId: project,
  title,
  model: { provider: "anthropic", modelId: "claude-sonnet-5" },
  status: "idle",
  startedAt: now - ago - 60_000,
  updatedAt: now - ago,
  preview,
  pinned: false,
  unread: false,
  revision: 1,
})

const unlistedLead = new URLSearchParams(location.search).get("lead") === "unlisted"
const chatsFail = new URLSearchParams(location.search).get("chats") === "failed"

const lead: SessionSummary = unlistedLead
  ? { ...chat("chat-lead", "Atlas site lead", "", 0), startedAt: 0, updatedAt: 0 }
  : chat("chat-lead", "Atlas lead", "Planned the launch checklist.", 120_000)

const guests = [
  lead,
  chat(
    "chat-hero",
    "Hero image sizes",
    "Made the srcset widths match the grid.",
    3_600_000,
  ),
  chat("chat-copy", "Pricing page copy", "Tightened the second paragraph.", 86_400_000),
]

const gateway: SharesGateway = {
  list: async () => ({ shares: [], nowMs: now }),
  received: async () => ({ shares, nowMs: now }),
  candidates: async () => ({
    people: directory,
    teams: [],
    complete: true,
  }),
  change: async () => undefined,
  chats: async () => {
    if (chatsFail) throw new Error("chats unavailable")
    return {
      rows: guests
        .filter((each) => !(unlistedLead && each.id === lead.id))
        .map((each) => ({
          conversationId: each.id,
          channelId: project,
          title: each.title,
          preview: each.preview ?? null,
          createdAtMs: each.startedAt,
          updatedAtMs: each.updatedAt,
          running: false,
          archived: false,
        })),
      complete: true,
    }
  },
  guests: () => undefined,
  onGuestRefused: () => () => undefined,
}

const params = new URLSearchParams(location.search)
const regressions = params.get("scenario") === "shared-work"
const organization = { organizationId: "studio", name: "Studio" }
const directory = regressions
  ? [
      { id: owner.id, name: "Local Mira", you: false },
      { id: "person-\u2028kai", name: "Local Kai", you: false },
      { id: owner.id, name: "Mira", you: false, organization },
      { id: "person-\u2028kai", name: "Kai", you: false, organization },
    ]
  : [{ id: owner.id, name: "Mira", you: false }]
const reachedOn = regressions || params.get("reached") === "1"
const away = params.get("away") === "1"
const gatewayKey = "key-mira-mac"
const reachedId = reachedGatewayId(gatewayKey, 1)
const theirProject = "chan-garden"
const theirShares: Share[] = [
  {
    work: { kind: "channel", id: theirProject },
    subject: { kind: "person", id: "person-you" },
    access: "read",
    ended: false,
    revision: 1,
    title: "Garden planner",
    owner,
  },
  {
    work: { kind: "issue", id: "issue-garden" },
    subject: { kind: "person", id: "person-you" },
    access: "comment",
    ended: false,
    revision: 1,
    title: "Frost dates come out a week early",
    owner,
  },
  {
    work: { kind: "conversation", id: "chat-soil" },
    subject: { kind: "person", id: "person-you" },
    access: "comment",
    ended: false,
    revision: 1,
    title: "Soil sensor readings",
    owner,
  },
]
const theirChats = [
  chat(
    "chat-beds",
    "Raised bed layout",
    "Moved the tomatoes to the south bed.",
    7_200_000,
  ),
  chat(
    "chat-water",
    "Watering schedule",
    "Cut the evening run to ten minutes.",
    172_800_000,
  ),
].map((each) => ({ ...each, channelId: theirProject }))
const theirProjects: ProjectChats = new Map([
  [
    theirProject,
    {
      read: {
        seq: 1,
        complete: true,
        rows: theirChats.map((each) => ({
          conversationId: each.id,
          channelId: theirProject,
          title: each.title,
          preview: each.preview ?? null,
          createdAtMs: each.startedAt,
          updatedAtMs: each.updatedAt,
          running: false,
          archived: false,
        })),
      },
    },
  ],
])
const theirRead = { shares: theirShares, nowMs: now }
let reachedNow: Reached = new Map([
  [
    gatewayKey,
    {
      gatewayKey,
      title: "Mira’s Mac",
      from: regressions ? { ...owner, organizationId: "studio" } : owner,
      generation: 1,
      route: 1,
      shown: away ? "away" : "live",
      read: { seq: 1, value: theirRead },
      projects: theirProjects,
      chats: guestChats([], theirRead, theirProjects),
    },
  ],
])
const reachListeners = new Set<() => void>()
const otherGateway = "key-other-mac"

function updateReach(change: "away" | "live" | "unrelated") {
  const home = reachedNow.get(gatewayKey)
  if (!home) throw new Error("Fixture gateway is missing")
  const next = new Map(reachedNow)
  if (change === "unrelated") {
    next.set(otherGateway, {
      gatewayKey: otherGateway,
      title: "Another Mac",
      generation: 1,
      route: 2,
      shown: "live",
      chats: [],
      projects: new Map(),
    })
  } else {
    next.set(gatewayKey, { ...home, shown: change })
  }
  reachedNow = next
  for (const listener of reachListeners) listener()
}

const reached: ReachedGateways<unknown> | undefined = reachedOn
  ? {
      read: () => undefined,
      reached: () => reachedNow,
      asked: () => 1,
      entries: () => [],
      onOrganizations: () => () => undefined,
      subscribe: (listener) => {
        reachListeners.add(listener)
        return () => reachListeners.delete(listener)
      },
      stop: async () => undefined,
    }
  : undefined

changeFeatures({ kind: "mode", mode: "advanced" })

const board = sharedBoard(owner, "local", project)
const issues = inMemoryIssues()
const theirBoard = sharedBoard(owner, reachedId, theirProject)
const theirIssues = inMemoryIssues()
const theirGateway = {
  ...theirIssues,
  follow: (...args: Parameters<typeof theirIssues.follow>) => {
    const feed = theirIssues.follow(...args)
    document.documentElement.dataset.taskSubscriptions = String(
      theirIssues.calls.filter((call) => call === "subscribe").length,
    )
    return feed
  },
}
const theirIssueId = theirIssues.seed({
  projectId: theirBoard,
  title: "Frost dates come out a week early",
  ...(regressions && {
    issueId: "issue-garden",
    createdBy: { kind: "person", id: "org:studio/person-\u2028kai" },
  }),
}).issueId
if (regressions)
  theirIssues.touch(theirIssueId, {
    lead: { threadId: "chat-beds", startedAt: now },
    comment: "Check the planting dates.",
  })
theirIssues.seed({ projectId: theirBoard, title: "Add a second soil sensor" })
issues.seed({ projectId: board, title: "Fix the hero image on small screens" })
issues.seed({ projectId: board, title: "Write the launch post" })
issues.seed({
  projectId: board,
  title: "Move the docs to the new domain",
  status: "done",
})

const store = configureStore({
  reducer: withProjectTabs(
    combineReducers({ workspace: workspaceReducer, issues: issuesReducer }),
  ),
  preloadedState: {
    workspace: {
      ...initialWorkspace,
      guests: Object.fromEntries([
        ...guests.map((each) => [each.id, each] as const),
        ...(regressions ? [["chat-beds", chat("chat-beds", "Local chat", "", 0)]] : []),
        ...(reachedOn
          ? theirChats.map((each) => {
              const id = qualifyEntityId(reachedId, each.id)
              const channelId = qualifyEntityId(reachedId, theirProject)
              return [id, { ...each, id, channelId }] as const
            })
          : []),
      ]),
    },
  },
})

const timers = {
  now: () => now,
  after: (ms: number, run: () => void) => {
    const timer = setTimeout(run, ms)
    return () => clearTimeout(timer)
  },
}

function SharedWorkScenario() {
  const [state, dispatch] = useReducer(nextSidebarView, {
    ...initialSidebarView,
    view: "shared",
  })
  const activeSession = useWorkspaceSelector(selectFocusedSessionId)
  const reached = useReachedShares()
  return (
    <SidebarViewProvider value={{ state, dispatch }}>
      <div
        data-shared-work-scenario
        data-active-session={activeSession ?? undefined}
        data-other-gateway={reached.has(otherGateway)}
      >
        <button type="button" onClick={() => updateReach("away")}>
          Disconnect gateway
        </button>
        <button type="button" onClick={() => updateReach("live")}>
          Reconnect gateway
        </button>
        <button type="button" onClick={() => updateReach("unrelated")}>
          Update another gateway
        </button>
      </div>
      {state.view === "shared" ? <SharedWithYouPage /> : null}
    </SidebarViewProvider>
  )
}

function Preview() {
  const view = new URLSearchParams(location.search).get("view") ?? "project"
  return (
    <div
      className="workspace"
      data-surface="window"
      style={{ height: "100svh", background: "var(--background)", display: "flex" }}
    >
      <section className="place-view" data-place="shared" style={{ left: 0 }}>
        {regressions ? (
          <SharedWorkScenario />
        ) : view === "list" ? (
          <SharedWithYouPage />
        ) : view === "issue" ? (
          <SharedIssue
            issueId={theirIssueId}
            gatewayId={reachedId}
            share={{ ...theirShares[1], work: { kind: "issue", id: theirIssueId } }}
            onOpenChat={() => undefined}
            onClose={() => undefined}
          />
        ) : view === "reached" ? (
          <SharedProject
            channelId={theirProject}
            gatewayId={reachedId}
            share={theirShares[0]}
            onOpenChat={() => undefined}
            onClose={() => undefined}
          />
        ) : (
          <SharedProject
            channelId={project}
            share={shares[0]}
            onOpenChat={() => undefined}
            onClose={() => undefined}
          />
        )}
      </section>
    </div>
  )
}

createRoot(document.getElementById("root") as HTMLElement).render(
  <Provider store={store}>
    <ClockProvider now={() => now} elapsed={() => 0}>
      <DecisionAnswersProvider>
        <IssuesProvider
          source={{
            gateway: (id) =>
              id === "local" ? issues : id === reachedId ? theirGateway : undefined,
          }}
          timers={timers}
          newId={() => crypto.randomUUID()}
        >
          <SharesProvider gateway={gateway} reached={reached}>
            <Preview />
          </SharesProvider>
        </IssuesProvider>
      </DecisionAnswersProvider>
    </ClockProvider>
  </Provider>,
)
