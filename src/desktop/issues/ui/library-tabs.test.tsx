// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import { ClockProvider } from "../../../clock"
import { ClipboardProvider } from "../../../conversation"
import { makeDesktopStore } from "../../store"
import { createToasts, ToastsProvider } from "../../toasts"
import { inMemoryArtifacts } from "../../workspace/adapters/in-memory/in-memory-artifacts"
import {
  followWorkspace,
  loadWorkspace,
  sendMessage,
} from "../../workspace/adapters/store/commands"
import { workspaceActions } from "../../workspace/adapters/store/slice"
import { openAppView } from "../../workspace/adapters/store/app-commands"
import { createQuestionFlights } from "../../workspace/application/question-flights"
import {
  artifactIn,
  fakeSource,
  keptFilter,
  listCatalog,
  roomyGrid,
  settle,
  shownIn,
  testIndex,
  silentChatActs,
} from "../../workspace/testing"
import { DecisionAnswersProvider } from "../../workspace/ui/decisions/decision-answers"
import { openLibrary } from "../../library"
import { inMemoryIssues } from "../adapters/in-memory/in-memory-issues"
import {
  issuesActions,
  selectIssuesShown,
  selectProjectTabs,
} from "../adapters/store/issues-store"
import { newTask, selectTab } from "../adapters/store/project-tabs-commands"
import { frontTab, type ArtifactTab } from "../model/project-tabs"
import { librarySpace } from "../model/space"
import { IssuesProvider } from "./issues-context"
import { IssuesLayout } from "./issues-layout"

const timers = {
  now: () => 1_700_000_000_000,
  elapsed: () => 0,
  after: () => () => undefined,
}

let host: HTMLDivElement
let root: Root

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  class Observer {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  Object.assign(globalThis, { ResizeObserver: Observer, IntersectionObserver: Observer })
  Element.prototype.scrollTo ??= () => {}
  Element.prototype.scrollIntoView ??= () => {}
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    addEventListener() {},
    removeEventListener() {},
  })) as unknown as typeof window.matchMedia
  host = document.createElement("div")
  document.body.append(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const seed = (artifactId: string, name: string, sessionId: string, text = "Hi") => ({
  sessionId,
  file: {
    kind: "file" as const,
    artifactId,
    version: 1,
    name,
    digest: `${artifactId}-1`,
    mediaType: "text/markdown",
    size: 4,
  },
  text,
  listed: {
    kind: "document" as const,
    reach: "own" as const,
    publisher: "agent" as const,
    agoMs: 1000,
  },
  comments: [],
})

async function mount() {
  let next = 0
  const artifacts = inMemoryArtifacts({
    seeds: [
      seed("plan", "trip-plan.md", "a", "# Our trip"),
      seed("notes", "notes.md", "b", "Notes"),
    ],
    now: timers.now,
    digestOf: (id, version) => `${id}-${version}`,
  })
  const source = fakeSource(testIndex())
  const store = makeDesktopStore({
    workspace: source,
    artifacts,
    artifactChanges: artifacts,
    now: () => 1000,
    newId: () => `id-${++next}`,
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    chatActs: silentChatActs,
  })
  listCatalog(store)
  store.dispatch(followWorkspace())
  await store.dispatch(loadWorkspace())
  await settle()
  const issues = inMemoryIssues()
  root = createRoot(host)
  await act(async () => {
    root.render(
      <ClockProvider now={timers.now} elapsed={timers.elapsed}>
        <ClipboardProvider write={async () => {}}>
          <ToastsProvider toasts={createToasts(timers)}>
            <Provider store={store}>
              <DecisionAnswersProvider>
                <IssuesProvider
                  source={{ gateway: (id) => (id === "local" ? issues : undefined) }}
                  timers={timers}
                  newId={() => `issue-${++next}`}
                >
                  <div data-surface="window">
                    <IssuesLayout hostKind="browser" browserSurface />
                  </div>
                </IssuesProvider>
              </DecisionAnswersProvider>
            </Provider>
          </ToastsProvider>
        </ClipboardProvider>
      </ClockProvider>,
    )
    await settle()
  })
  const tabs = () => selectProjectTabs(store.getState(), librarySpace)
  return { store, source, artifacts, tabs }
}

function named(label: string, within: ParentNode = host): HTMLElement {
  const found = [...within.querySelectorAll<HTMLElement>("button, [role=tab]")].filter(
    (each) =>
      !each.closest("[hidden]") &&
      (each.getAttribute("aria-label") ?? each.textContent?.trim()) === label,
  )
  if (!found[0]) throw new Error(`no ${label}`)
  return found[0]
}

async function eventually(check: () => void) {
  for (let tries = 0; ; tries += 1)
    try {
      check()
      return
    } catch (error) {
      if (tries > 200) throw error
      await act(async () => {
        await new Promise((resolve) => setTimeout(resolve, 10))
      })
    }
}

async function press(label: string, within?: () => ParentNode) {
  await eventually(() => named(label, within?.()))
  await act(async () => {
    named(label, within?.()).click()
    await settle()
  })
}

const keyDown = () => window.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter" }))
const pointerDown = () => window.dispatchEvent(new Event("pointerdown"))
const nextFrames = async () => {
  for (let frames = 0; frames < 3; frames += 1)
    await new Promise((resolve) => requestAnimationFrame(resolve))
}

const sidebar = () => host.querySelector(".issues-side") as HTMLElement
const labels = () =>
  [...host.querySelectorAll(".project-tabs [role=tab]")].map((tab) =>
    tab.textContent?.trim(),
  )

async function openPlan() {
  const mounted = await mount()
  await press("Library", sidebar)
  await press("Open Our trip")
  await eventually(() => expect(host.querySelector(".artifact-tab")).not.toBeNull())
  return {
    ...mounted,
    front: () => frontTab(mounted.tabs()) as ArtifactTab,
  }
}

describe("the Library as a place with tabs", () => {
  it("[LIBTAB-001|test] opens an artifact as a tab, and the same one again", async () => {
    const { tabs } = await openPlan()
    expect(labels()).toEqual(["Library", "Our trip"])
    await press("Library", sidebar)
    expect(tabs().front).toBe("lead")
    await press("Open Our trip")
    expect(labels()).toEqual(["Library", "Our trip"])
    expect(frontTab(tabs())?.kind).toBe("artifact")
  })

  it("[LIBTAB-005|test] offers Artifacts and Web browser in a New tab", async () => {
    const { store, tabs } = await openPlan()
    await act(async () => {
      store.dispatch(issuesActions.newTabAdded({ project: librarySpace }))
    })
    const tiles = [...host.querySelectorAll(".library-new-tab button")]
    expect(tiles.map((tile) => tile.textContent)).toEqual(["Artifacts", "Web browser"])
    expect(document.activeElement).toBe(tiles[0])
    await press("Artifacts", () => host.querySelector(".library-new-tab") as HTMLElement)
    await press("Open Notes")
    expect(tabs().tabs.map((tab) => tab.kind)).toEqual(["artifact", "artifact"])
  })

  it("[LIBTAB-014|test] draws Add beside an artifact and not on the Library page", async () => {
    const { store, tabs } = await mount()
    const adds = () =>
      [...host.querySelectorAll(".issues-add")].filter(
        (each) => !each.closest("[hidden]"),
      ).length
    await press("Library", sidebar)
    await eventually(() => named("Open Our trip"))
    expect(adds()).toBe(0)
    await press("Open Our trip")
    await eventually(() => expect(labels()).toEqual(["Library", "Our trip"]))
    expect(adds()).toBe(1)
    await press("Library", sidebar)
    expect(tabs().front).toBe("lead")
    expect(adds()).toBe(0)
    await act(async () => {
      store.dispatch(issuesActions.newTabAdded({ project: librarySpace }))
    })
    expect(adds()).toBe(1)
  })

  it("[LIBTAB-014|test] draws Add over a parked tab opened on the Library page", async () => {
    const { store, tabs } = await mount()
    const adds = () =>
      [...host.querySelectorAll(".issues-add")].filter(
        (each) => !each.closest("[hidden]"),
      ).length
    const rules = () => host.querySelectorAll(".project-tabs-rule").length
    const places = () => store.getState().issues.places
    await press("Library", sidebar)
    await eventually(() => named("Open Our trip"))
    await act(async () => {
      store.dispatch(
        issuesActions.browserOpened({ project: librarySpace, url: "https://a.test" }),
      )
    })
    const [page] = tabs().tabs
    await act(async () => {
      store.dispatch(
        issuesActions.tabParked({ project: librarySpace, tab: page?.id ?? "" }),
      )
    })
    expect(adds()).toBe(0)
    expect(rules()).toBe(0)
    const [parked] = places().parking.parked
    await act(async () => {
      store.dispatch(issuesActions.parkedShown({ key: parked?.key ?? "" }))
    })
    expect(tabs().front).toBe("lead")
    expect(adds()).toBe(1)
    expect(rules()).toBe(1)
    await act(async () => {
      store.dispatch(issuesActions.parkedHidden())
    })
    expect(adds()).toBe(0)
    expect(rules()).toBe(0)
  })

  it("[LIBTAB-008|test] marks the artifact opened", async () => {
    const { artifacts } = await openPlan()
    const page = await artifacts.library("local", { sort: "recent", limit: 10 })
    expect(page.rows[0]?.name).toBe("trip-plan.md")
    expect(page.rows[0]?.openedAt).toBeDefined()
  })

  it("[LIBTAB-003|test] shows the artifact's own chat and hides it again", async () => {
    const { front } = await openPlan()
    expect(named("Show chat").getAttribute("aria-expanded")).toBe("false")
    await press("Show chat")
    expect(front().chat).toMatchObject({ sessionId: "a", shown: true })
    expect(host.querySelector(".artifact-tab-chat [data-pane-focused]")).not.toBeNull()
    await press("Hide chat")
    expect(host.querySelector(".artifact-tab-chat")).toBeNull()
  })

  it("[LIBTAB-003|test] starts one new chat about it once its chat is deleted", async () => {
    const { store, source, front } = await openPlan()
    await press("Show chat")
    await act(async () => {
      source.eraseChat("a")
      await settle()
    })
    expect(front().chat.shown).toBe(false)
    await press("Show chat")
    const started = front().chat.sessionId ?? ""
    expect(started).not.toBe("a")
    expect(host.querySelector(".artifact-tab-chat")?.textContent).toContain(
      "Its first chat was deleted.",
    )
    await act(async () => {
      store.dispatch(
        workspaceActions.setComposerText({ sessionId: started, text: "Shorten" }),
      )
    })
    await press("Hide chat")
    await press("Show chat")
    expect(front().chat.sessionId).toBe(started)
    for (const text of ["Shorten it", "And again"])
      await act(async () => {
        await store.dispatch(
          sendMessage({ sessionId: started, initiator: "person", text }),
        )
        await settle()
      })
    const sent = JSON.stringify(source.calls.filter(([method]) => method === "send"))
    expect(sent.match(/"artifactId":"plan"/g)).toHaveLength(1)
  })

  it("[LIBTAB-003|test] starts no new chat for one that is archived", async () => {
    const { source, front } = await openPlan()
    await act(async () => {
      source.emit({ kind: "session-removed", sessionId: "a", revision: 99 })
      await settle()
    })
    const bubble = named("This chat isn't in your list") as HTMLButtonElement
    expect(bubble.disabled).toBe(true)
    expect(front().chat).toEqual({ sessionId: "a", shown: false, fate: "kept" })
  })

  it("[LIBTAB-003|test] keeps the artifact with a first message that was refused", async () => {
    const { store, source, front } = await openPlan()
    await act(async () => {
      source.eraseChat("a")
      await settle()
    })
    await press("Show chat")
    const sessionId = front().chat.sessionId ?? ""
    source.refuse("send", "unavailable")
    await act(async () => {
      await store.dispatch(sendMessage({ sessionId, initiator: "person", text: "One" }))
      await settle()
    })
    const failed = store.getState().workspace.outbox[sessionId]?.[0]?.id ?? ""
    await act(async () => {
      store.dispatch(workspaceActions.unsentDiscarded({ sessionId, messageId: failed }))
    })
    expect(store.getState().workspace.drafts[sessionId]?.about?.artifactId).toBe("plan")
  })

  it("[LIBTAB-012|test] keeps the chat beside an artifact to one pane", async () => {
    const { store, tabs } = await openPlan()
    const artifact = tabs().front
    await act(async () => {
      store.dispatch(
        issuesActions.browserOpened({ project: librarySpace, url: "https://a.test" }),
      )
    })
    const pageId = tabs().front
    await act(async () => {
      store.dispatch(selectTab(librarySpace, artifact))
    })
    await press("Show chat")
    await act(async () => {
      store.dispatch(workspaceActions.openedPageBeside({ pageId, room: roomyGrid }))
    })
    expect(tabs().front).toBe(pageId)
    expect(shownIn(store.getState().workspace.panes)).toEqual([`page ${pageId}`])
    expect(tabs().tabs.map((tab) => tab.id)).toEqual([artifact, pageId])
    await act(async () => {
      store.dispatch(selectTab(librarySpace, artifact))
    })
    expect(shownIn(store.getState().workspace.panes)).toEqual(["a"])
  })

  it.each(
    [["Show chat"], ["Show chat", "Hide chat"], []].flatMap((presses) =>
      [true, false].map((beside) => ({ presses, beside })),
    ),
  )("[LIBTAB-012|test] opens an app after $presses, beside $beside", async (at) => {
    const { store } = await openPlan()
    for (const label of at.presses) await press(label)
    await act(async () => {
      store.dispatch(openAppView({ app: { appId: "x", view: "v" }, beside: at.beside }))
    })
    expect(shownIn(store.getState().workspace.panes)).toHaveLength(1)
    expect(JSON.stringify(store.getState().workspace.panes)).toContain("a:x")
  })

  it.each(["openedBeside", "sessionDropped", "draftCreated"] as const)(
    "[LIBTAB-012|test] never splits an artifact's chat on %s",
    async (kind) => {
      const { store, tabs } = await openPlan()
      await press("Show chat")
      const artifact = tabs().front
      const target = store.getState().workspace.panes?.focused ?? 0
      const at = { target, room: roomyGrid }
      const step = {
        openedBeside: workspaceActions.openedBeside({ sessionId: "b", ...at }),
        sessionDropped: workspaceActions.sessionDropped({
          sessionId: "b",
          zone: "right",
          ...at,
        }),
        draftCreated: workspaceActions.draftCreated({
          draftId: "new",
          beside: "right",
          ...at,
        }),
      }[kind]
      await act(async () => {
        store.dispatch(step)
      })
      expect(shownIn(store.getState().workspace.panes)).toEqual([
        { openedBeside: "b", sessionDropped: "a", draftCreated: "new" }[kind],
      ])
      await act(async () => {
        store.dispatch(selectTab(librarySpace, artifact))
      })
      expect(shownIn(store.getState().workspace.panes)).toEqual(["a"])
    },
  )

  it.each(
    [[], ["b"], ["a", "b"], ["b", "c"]].flatMap((split) =>
      [true, false].map((shown) => ({ split, shown })),
    ),
  )(
    "[LIBTAB-012|test] keeps the artifact in front when the workspace changes to $split, chat shown $shown",
    async ({ split, shown }) => {
      const { store, tabs } = await openPlan()
      const to = (gatewayId: string) =>
        workspaceActions.activeWorkspaceChanged({
          gatewayId,
          organizationGatewayIds: ["org-acme"],
        })
      const here = store.getState().workspace.activeGatewayId
      const there = split.length === 0 ? "org-new" : here
      const artifact = tabs().front
      const [first, second] = split
      await act(async () => {
        store.dispatch(issuesActions.allShown())
        if (first) store.dispatch(workspaceActions.openSession({ sessionId: first }))
        if (second)
          store.dispatch(
            workspaceActions.openedBeside({ sessionId: second, room: roomyGrid }),
          )
      })
      if (first) expect(shownIn(store.getState().workspace.panes)).toEqual(split)
      await act(async () => {
        store.dispatch(to("org-acme"))
        store.dispatch(selectTab(librarySpace, artifact))
      })
      if (shown) await press("Show chat")
      await act(async () => {
        store.dispatch(to(there))
      })
      const { workspace, issues } = store.getState()
      expect(workspace.activeGatewayId).toBe(there)
      expect(issues.places.shown).toEqual({ kind: "project", project: librarySpace })
      expect(tabs().front).toBe(artifact)
      expect(shownIn(workspace.panes)).toEqual(shown ? ["a"] : [])
    },
  )

  it("[LIBTAB-012|test] forgets where a chat stood once it left the list", async () => {
    const { store, source, tabs } = await openPlan()
    await press("Show chat")
    const artifact = tabs().front
    const session = store.getState().workspace.sessions["a"]
    if (!session) throw new Error("no chat")
    await press("Library", sidebar)
    await act(async () => {
      source.emit({ kind: "session-removed", sessionId: "a", revision: 90 })
      source.emit({ kind: "session", session: { ...session, revision: 91 } })
      await settle()
    })
    await act(async () => {
      store.dispatch(selectTab(librarySpace, artifact))
    })
    expect(store.getState().workspace.panes).toBeNull()
  })

  it("[LIBTAB-003|test] leaves a hidden chat's news unread", async () => {
    const { store, source } = await openPlan()
    await press("Show chat")
    await press("Hide chat")
    expect(store.getState().workspace.panes).toBeNull()
    const session = store.getState().workspace.sessions["a"]
    if (!session) throw new Error("no chat")
    source.calls.length = 0
    await act(async () => {
      source.emit({
        kind: "session",
        session: { ...session, unread: true, revision: session.revision + 1 },
      })
      await settle()
    })
    expect(source.calls.filter(([method]) => method === "markRead")).toEqual([])
    expect(store.getState().workspace.sessions["a"]?.unread).toBe(true)
  })

  it("[LIBTAB-007|test] keeps the keyboard's place when the chat beside is deleted", async () => {
    const { source } = await openPlan()
    await press("Show chat")
    named("Close chat").focus()
    keyDown()
    await act(async () => {
      source.eraseChat("a")
      await settle()
    })
    await eventually(() =>
      expect(document.activeElement?.getAttribute("role")).toBe("tab"),
    )
  })

  it("[LIBTAB-007|test] moves the focus to no tab for a person using a pointer", async () => {
    await mount()
    keyDown()
    pointerDown()
    await press("Library", sidebar)
    await eventually(() => named("Open Our trip"))
    await act(nextFrames)
    expect(document.activeElement).toBe(document.body)

    named("Open Our trip").focus()
    pointerDown()
    await press("Open Our trip")
    await eventually(() => expect(host.querySelector(".artifact-tab")).not.toBeNull())
    await act(nextFrames)
    expect(document.activeElement?.getAttribute("role")).not.toBe("tab")
  })

  it("[LIBTAB-007|test] keeps the keyboard's place", async () => {
    await mount()
    await press("Library", sidebar)
    await eventually(() => named("Open Our trip"))
    named("Open Our trip").focus()
    keyDown()
    await press("Open Our trip")
    const at = () => document.activeElement
    await eventually(() => expect(at()?.getAttribute("role")).toBe("tab"))
    expect(at()?.getAttribute("aria-selected")).toBe("true")
    await press("Show chat")
    await press("Close chat")
    expect(at()).toBe(named("Show chat"))
  })

  it("[LIBTAB-003|test] offers no new chat about an artifact that is deleted too", async () => {
    const { source, artifacts, front } = await openPlan()
    await act(async () => {
      artifacts.unpublish(artifactIn("a", "plan"))
      source.eraseChat("a")
      await settle()
    })
    await eventually(() => expect(front().gone).toBe(true))
    expect(host.textContent).toContain("This was deleted.")
    expect(() => named("Show chat")).toThrow()
  })

  it("[LIBTAB-009|test] keeps one row in Recents for the Library's tabs", async () => {
    const { tabs } = await openPlan()
    const row = () => sidebar().querySelector(`[data-space="${librarySpace}"]`)
    expect(row()?.textContent).toContain("Our trip")
    expect(row()?.getAttribute("aria-current")).toBe("page")
    await press("Library", sidebar)
    expect(row()?.getAttribute("aria-current")).toBeNull()
    await act(async () => {
      ;(row() as HTMLElement).click()
    })
    expect(frontTab(tabs())?.kind).toBe("artifact")
    await press("Close", () => row()?.parentElement as HTMLElement)
    expect(tabs().tabs).toEqual([])
    expect(row()).toBeNull()
  })

  it("[LIBTAB-011|test] opens the Library page where it was asked for, once", async () => {
    const { store, tabs } = await openPlan()
    const chosen = () =>
      host.querySelector(".library-tabs [role=tab][aria-selected=true]")?.textContent
    await act(async () => openLibrary({ tab: "artifacts" }))
    await eventually(() => expect(chosen()).toContain("Artifacts"))
    expect(tabs().front).toBe("lead")
    expect(tabs().tabs).toHaveLength(1)
    expect(store.getState().issues.places.libraryOpening).toBeNull()
  })

  it("starts a new task from the Library on the Tasks page", async () => {
    const { store } = await openPlan()
    await act(async () => {
      store.dispatch(newTask())
    })
    expect(selectIssuesShown(store.getState()).kind).toBe("all")
    expect(store.getState().issues.places.creating).toBe(true)
  })
})
