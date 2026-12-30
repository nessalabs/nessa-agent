import { configureStore, createListenerMiddleware } from "@reduxjs/toolkit"
import { useState } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { ClockProvider } from "../../../clock"
import { workspaceReducer } from "../../workspace"
import { issuesReducer } from "../adapters/store/issues-store"
import { inMemoryIssues } from "../adapters/in-memory/in-memory-issues"
import type { IssuesGateway } from "../application/ports"
import { IssuesProvider } from "../ui/issues-context"
import { IssueSourceSetting } from "../ui/issue-source"
import { IssuesView } from "../ui/issues-view"
import { platformFor, readPageContext, sandboxFor } from "../../widgets"
import { sampleSlotPageHtml } from "./slot-page"
import { DecisionsProvider } from "../../workspace/ui/chrome/decisions-source"
import { DecisionAnswersProvider } from "../../workspace/ui/decisions/decision-answers"
import "@fontsource-variable/geist"
import "../../styles.css"

const project = "default"
const view = new URLSearchParams(location.search).get("view")
const listener = createListenerMiddleware()
const store = configureStore({
  reducer: { workspace: workspaceReducer, issues: issuesReducer },
  middleware: (getDefaultMiddleware) =>
    getDefaultMiddleware().prepend(listener.middleware),
})
const memory = inMemoryIssues({ now: Date.now })
const slotIssue =
  view === "slot"
    ? memory.seed({
        projectId: project,
        title: "Verify the publishing checklist",
        status: "review",
        description: "Publish once the **changelog** is reviewed.",
      })
    : undefined
if (view === "mirrored") {
  memory.seed({
    projectId: project,
    issueId: "task-a",
    title: "Verify the publishing checklist",
    status: "review",
  })
  memory.seed({ projectId: project, title: "Local only task", status: "todo" })
}
const slotSeen = { calls: [] as string[], closes: [] as string[] }
Object.assign(window, { slotSeen })
const source = {
  projectId: project,
  availableProvider: "Atlas",
  source: {
    kind: view === "picker" ? ("nessa" as const) : ("provider" as const),
    state: "armed" as const,
  },
  sync: { state: "off" as const, sourceRevision: 1, lastOutcome: "complete" as const },
}
const gateway: IssuesGateway = {
  ...memory,
  follow: async function* (id, options) {
    for await (const { start, changes } of memory.follow(id, options))
      yield {
        start,
        changes: changes.map((change) => (change.source ? { source } : change)),
      }
  },
  slot: async (issueId) => ({
    issueRevision: slotIssue?.revision ?? 1,
    sourceRevision: 1,
    ...(issueId === slotIssue?.issueId
      ? {
          opened: {
            pageId: crypto.randomUUID(),
            page: {
              uri: "ui://atlas/issue-details",
              html: sampleSlotPageHtml,
              inputJson: JSON.stringify({
                key: "ATL-142",
                state: "In review",
                sprint: "Release 4",
                due: "Friday",
                reactions: 2,
              }),
              prefersBorder: true,
            },
          },
        }
      : {}),
  }),
  slotCall: async (params) => {
    slotSeen.calls.push(params.call.tool)
    return { outcome: "applied" }
  },
  slotClose: async (pageId) => {
    slotSeen.closes.push(pageId)
  },
  providerBoard: async (_project, _version, poll, open) => {
    const reviewsFor = open && "reviews" in open ? open.reviews : undefined
    if (view === "unavailable" && (open || poll)) throw new Error()
    return {
      sourceRevision: 1,
      more: view === "empty" || (view === "search" && !poll),
      issues:
        view === "empty"
          ? []
          : view === "search" && !poll
            ? [
                {
                  issueId: "task-b",
                  title: "Read the handbook",
                  status: "review",
                  native: "Draft",
                  labels: [],
                },
              ]
            : [
                {
                  ...(open && "discussion" in open && open.discussion === "task-a"
                    ? {
                        discussion: {
                          body: "Publish once the **changelog** is reviewed.",
                          comments:
                            view === "quiet"
                              ? []
                              : [
                                  {
                                    author: "maya",
                                    body: "Dates are in `CHANGELOG.md`.",
                                  },
                                  { author: "omar", body: "Looks ready to me." },
                                ],
                        },
                      }
                    : {}),
                  ...(reviewsFor === "task-a"
                    ? {
                        reviews: [
                          {
                            title: "Publish the release notes",
                            lifecycle: "open" as const,
                            revisionCount: 2,
                            snapshotId: "published-1",
                            revisions: [
                              {
                                files: [
                                  {
                                    path: "docs/release/publishing-checklist.md",
                                    originNumber: 1,
                                    uploaded: true,
                                    patch:
                                      "@@ -1,3 +1,3 @@\n # Release notes\n-Draft release\n+Ready for publication\n See the changelog.",
                                    discussions: [
                                      {
                                        side: "after",
                                        line: 1,
                                        resolved: false,
                                        comments: [
                                          "Confirm the **release date** before publishing. See `CHANGELOG.md`.",
                                        ],
                                      },
                                    ],
                                  },
                                  {
                                    path: "docs/release/publishing-checklist.md",
                                    originNumber: 2,
                                    uploaded: false,
                                    patch: "@@ -1 +1 @@\n-Draft release\n+Final release",
                                    discussions: [
                                      {
                                        side: "after" as const,
                                        line: 1,
                                        resolved: true,
                                        comments: [
                                          "[Source](https://example.invalid/) ![Diagram](https://example.invalid/image) <button>Ignore</button>\n\n```sh\necho sample\n```",
                                        ],
                                      },
                                    ],
                                  },
                                  {
                                    path: "docs/release",
                                    originNumber: 2,
                                    uploaded: false,
                                    patch: "@@ -1 +0,0 @@\n-Archived release",
                                    discussions: [],
                                  },
                                ],
                              },
                              {
                                files: [
                                  {
                                    path: "docs/release/publishing-checklist.md",
                                    originNumber: 3,
                                    uploaded: false,
                                    discussions: [],
                                  },
                                ],
                              },
                            ],
                          },
                        ],
                      }
                    : {}),
                  issueId: "task-a",
                  title:
                    view === "wrapped"
                      ? "Review " + "long-title".repeat(200)
                      : "Verify the publishing checklist",
                  status: "review",
                  native:
                    view === "structured"
                      ? JSON.stringify({ projectStatus: null, state: "open" })
                      : "Awaiting second reader",
                  labels: ["Documentation"],
                },
              ],
    }
  },
}
function PreviewIssues() {
  const [page, setPage] = useState(slotIssue?.issueId ?? null)
  return (
    <IssuesView
      project={project}
      page={page}
      onOpenPage={setPage}
      onClosePage={() => setPage(null)}
      onOpenThread={() => undefined}
    />
  )
}

const timers = {
  now: Date.now,
  after: (ms: number, run: () => void) => {
    const handle = setTimeout(run, ms)
    return () => clearTimeout(handle)
  },
}
createRoot(document.getElementById("root") as HTMLElement).render(
  <Provider store={store}>
    <ClockProvider now={Date.now} elapsed={() => 0}>
      <IssuesProvider
        source={{
          gateway: () => gateway,
          ...(view === "slot"
            ? {
                pages: {
                  timers: { after: timers.after },
                  newId: () => crypto.randomUUID(),
                  sandbox: sandboxFor("browser", document, false),
                  hostInfo: { name: "Nessa", version: "preview" },
                  page: () => readPageContext(document, platformFor("browser")),
                },
              }
            : {}),
        }}
        timers={timers}
        newId={() => crypto.randomUUID()}
      >
        {view === "picker" ? (
          <div className="settings-surface channel-settings-rows">
            <IssueSourceSetting channelId={project} />
          </div>
        ) : (
          <DecisionsProvider source={undefined}>
            <DecisionAnswersProvider>
              <div
                data-surface={view === "slot" ? "window" : undefined}
                style={{ height: "100%" }}
              >
                <PreviewIssues />
              </div>
            </DecisionAnswersProvider>
          </DecisionsProvider>
        )}
      </IssuesProvider>
    </ClockProvider>
  </Provider>,
)
