import { configureStore } from "@reduxjs/toolkit"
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
import "@fontsource-variable/geist"
import "../../styles.css"

const project = "default"
const view = new URLSearchParams(location.search).get("view")
const store = configureStore({
  reducer: { workspace: workspaceReducer, issues: issuesReducer },
})
const saved = inMemoryIssues()
if (view === "mirrored") {
  saved.seed({
    projectId: project,
    issueId: "task-a",
    title: "Verify the publishing checklist",
    status: "review",
  })
  saved.seed({ projectId: project, title: "Local only task", status: "todo" })
}
const gateway: IssuesGateway = {
  ...saved,
  readSource: async () => ({
    projectId: project,
    availableProvider: "Atlas",
    source: { kind: view === "picker" ? "nessa" : "provider", state: "armed" },
    sync: { state: "off", sourceVersion: 1, lastOutcome: "complete" },
  }),
  providerBoard: async (_project, _version, poll, open) => {
    const reviewsFor = open && "reviews" in open ? open.reviews : undefined
    if (view === "unavailable" && (open || poll)) throw new Error()
    return {
      sourceVersion: 1,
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
        source={{ gateway: () => gateway }}
        timers={timers}
        newId={() => crypto.randomUUID()}
      >
        {view === "picker" ? (
          <div className="settings-surface channel-settings-rows">
            <IssueSourceSetting channelId={project} />
          </div>
        ) : (
          <IssuesView
            project={project}
            page={null}
            onOpenPage={() => undefined}
            onClosePage={() => undefined}
            onOpenThread={() => undefined}
          />
        )}
      </IssuesProvider>
    </ClockProvider>
  </Provider>,
)
