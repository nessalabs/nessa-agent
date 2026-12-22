import { describe, expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import {
  addNewTab,
  artifactSeen,
  artifactTabId,
  close,
  fromNewTab,
  leadTab,
  moveTab,
  noTabs,
  openArtifact,
  openBrowser,
  readArtifact,
  renameSession,
  select,
  dropSession,
  hideArtifactChat,
  showArtifactChat,
  type ArtifactTab,
  type ChatStanding,
  type OpenedArtifact,
  type ProjectTabs,
} from "./project-tabs"

const opened = (sessionId: string, artifactId: string, name: string): OpenedArtifact => ({
  sessionId,
  file: {
    kind: "file",
    artifactId,
    version: 1,
    name,
    digest: artifactId,
    mimeType: "text/markdown",
    size: 1,
  },
})
const plan = opened("s1", "a1", "plan.md")
const page = opened("s2", "a2", "trip.html")
const idOf = ({ sessionId, file }: OpenedArtifact) =>
  artifactTabId({ sessionId, artifactId: file.artifactId })

type Step =
  | { readonly type: "open"; readonly artifact: OpenedArtifact }
  | { readonly type: "new" | "web" | "home" }
  | { readonly type: "list" | "close" | "select" | "move"; readonly tab: string }
  | { readonly type: "edit" | "chat" | "fresh"; readonly tab: string }

type Moves = Readonly<{
  open: (tabs: ProjectTabs, artifact: OpenedArtifact) => ProjectTabs
}>

function step(tabs: ProjectTabs, at: Step, moves: Moves): ProjectTabs {
  switch (at.type) {
    case "open":
      return moves.open(tabs, at.artifact)
    case "new":
      return addNewTab(tabs, 1 + tabs.tabs.filter((tab) => tab.kind === "new").length)
    case "web":
      return openBrowser(tabs, "https://a.test", 9)
    case "home":
      return select(tabs, leadTab)
    case "list":
      return fromNewTab(tabs, at.tab, { kind: "artifacts" }, 1)
    case "close":
      return close(tabs, at.tab)
    case "select":
      return select(tabs, at.tab)
    case "move":
      return moveTab(tabs, at.tab, 0)
    case "edit":
      return readArtifact(tabs, at.tab, { mode: "editing", outline: true })
    case "chat":
      return showArtifactChat(tabs, at.tab, "there", "")
    case "fresh":
      return showArtifactChat(tabs, at.tab, "deleted", `fresh-${at.tab}`)
  }
}

const actions = (tabs: ProjectTabs): readonly Step[] => [
  { type: "open", artifact: plan },
  { type: "open", artifact: page },
  ...(tabs.tabs.some((tab) => tab.kind === "new") ? [] : [{ type: "new" } as const]),
  { type: "web" },
  { type: "home" },
  ...tabs.tabs.flatMap((tab): Step[] => [
    { type: "close", tab: tab.id },
    { type: "select", tab: tab.id },
    { type: "move", tab: tab.id },
    ...(tab.kind === "new" ? [{ type: "list", tab: tab.id } as const] : []),
    ...(tab.kind === "artifact"
      ? ([
          { type: "edit", tab: tab.id },
          { type: "chat", tab: tab.id },
          { type: "fresh", tab: tab.id },
        ] as const)
      : []),
  ]),
]

const artifactsOf = (tabs: ProjectTabs) =>
  tabs.tabs.filter((tab): tab is ArtifactTab => tab.kind === "artifact")

interface World {
  readonly tabs: ProjectTabs
  readonly broke: string | null
}

function judged(before: ProjectTabs, at: Step, after: ProjectTabs): string | null {
  const ids = after.tabs.map((tab) => tab.id)
  if (new Set(ids).size !== ids.length) return "a tab is open twice"
  if (after.front !== leadTab && !ids.includes(after.front)) return "the front is gone"
  for (const was of artifactsOf(before)) {
    const now = artifactsOf(after).find((tab) => tab.id === was.id)
    if (!now) {
      if (at.type !== "close" || at.tab !== was.id) return "an artifact left by itself"
      continue
    }
    if (now !== was && !("tab" in at && at.tab === was.id))
      return "how an artifact was read is lost"
  }
  if (at.type === "open") {
    const id = idOf(at.artifact)
    if (after.front !== id) return "the opened artifact is not in front"
    const front = before.tabs.find((tab) => tab.id === before.front)
    if ((front?.kind === "new" || front?.kind === "artifacts") && ids.includes(front.id))
      return "a New tab is left behind"
  }
  if (at.type === "close" && before.front === at.tab) {
    const place = before.tabs.findIndex((tab) => tab.id === at.tab)
    const next = before.tabs[place + 1] ?? before.tabs[place - 1]
    if (after.front !== (next?.id ?? leadTab)) return "the front went elsewhere"
  }
  return null
}

function explore(moves: Moves) {
  return checkReachable<World, Step>({
    initial: { tabs: noTabs, broke: null },
    actions: ({ tabs }) => actions(tabs),
    step: ({ tabs }, at) => {
      const after = step(tabs, at, moves)
      return { tabs: after, broke: judged(tabs, at, after) }
    },
    maxStates: 60_000,
    invariants: [{ name: "every move is a right one", check: ({ broke }) => !broke }],
  })
}

describe("[LIBTAB-001|property] [LIBTAB-002|property] [LIBTAB-004|property] the Library's tabs", () => {
  it("hold in every state two artifacts, a web page and a New tab can reach", () => {
    const result = explore({ open: openArtifact })
    expect(result.violation?.state.broke).toBeUndefined()
    expect(result.truncated).toBe(false)
    expect(result.visited).toBeGreaterThan(1_000)
  }, 20_000)

  it("catches a second tab for an artifact that is already open", () => {
    const twice = explore({
      open: (tabs, artifact) =>
        openArtifact(tabs, {
          ...artifact,
          sessionId: `${artifact.sessionId}-${tabs.tabs.length}`,
        }),
    })
    expect(twice.violation?.state.broke).toBe("the opened artifact is not in front")
  })

  it("catches a New tab left behind", () => {
    const left = explore({
      open: (tabs, artifact) => {
        const opened = openArtifact({ ...tabs, front: leadTab }, artifact)
        return opened
      },
    })
    expect(left.violation?.state.broke).toBe("a New tab is left behind")
  })
})

type Chats = { readonly tabs: ProjectTabs; readonly held: readonly string[] | null }

function chatStep(
  { tabs, held }: Chats,
  action: string,
  show: typeof showArtifactChat,
): Chats | undefined {
  const id = idOf(plan)
  const [name, about = ""] = action.split(":")
  const tab = tabs.tabs.find((each): each is ArtifactTab => each.id === id)
  if (!tab) return undefined
  const standing: ChatStanding =
    held === null ? "unknown" : held.includes(tab.chat.sessionId) ? "there" : "deleted"
  if (name === "show") {
    const next = show(tabs, id, standing, about)
    const shown = next.tabs.find((each): each is ArtifactTab => each.id === id)
    const started = shown?.chat.shown && shown.chat.sessionId === about
    return { tabs: next, held: started && held ? [...new Set([...held, about])] : held }
  }
  if (name === "hide") return { tabs: hideArtifactChat(tabs, id), held }
  if (name === "answer") return held === null ? { tabs, held: ["s1"] } : undefined
  if (name === "answerWithout") return held === null ? { tabs, held: [] } : undefined
  if (!held?.includes(about)) return undefined
  return { tabs: dropSession(tabs, about), held: held.filter((each) => each !== about) }
}

function exploreChats(show: typeof showArtifactChat) {
  const chatIn = ({ tabs }: Chats) =>
    tabs.tabs.find((each): each is ArtifactTab => each.kind === "artifact")?.chat
  return checkReachable<Chats>({
    initial: { tabs: openArtifact(noTabs, plan), held: null },
    actions: [
      "show:n1",
      "show:n2",
      "hide",
      "answer",
      "answerWithout",
      "gone:s1",
      "gone:n1",
      "gone:n2",
    ],
    step: (state, action) => chatStep(state, action, show),
    invariants: [
      {
        name: "a chat shown is one that exists",
        check: (state) => {
          const chat = chatIn(state)
          return !chat?.shown || (state.held?.includes(chat.sessionId) ?? false)
        },
      },
      {
        name: "a new chat starts only when the one before is deleted",
        check: (state) => {
          const held = state.held ?? ["s1"]
          return chatIn(state)?.sessionId === "s1" || !held.includes("s1")
        },
      },
      {
        name: "one new chat at a time",
        check: ({ held }) => !(held?.includes("n1") && held.includes("n2")),
      },
    ],
  })
}

describe("[LIBTAB-003|property] the chat beside an artifact", () => {
  it("is the first chat while it exists, and otherwise one new chat", () => {
    const result = exploreChats(showArtifactChat)
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
    expect(result.visited).toBeGreaterThan(8)
  })

  it("catches a new chat started before the computer has answered", () => {
    const early = exploreChats((tabs, id, standing, fresh) =>
      showArtifactChat(tabs, id, standing === "unknown" ? "deleted" : standing, fresh),
    )
    expect(early.violation?.invariant).toBe("a chat shown is one that exists")
  })

  it("catches a new chat started beside one that is still there", () => {
    const second = exploreChats((tabs, id, standing, fresh) =>
      showArtifactChat(tabs, id, standing === "there" ? "deleted" : standing, fresh),
    )
    expect(second.violation).toBeDefined()
  })
})

describe("[LIBTAB-004|test] what an artifact tab keeps up with", () => {
  const id = idOf(plan)
  const tabOf = (tabs: ProjectTabs) =>
    tabs.tabs.find((each): each is ArtifactTab => each.id === id)

  it("takes a newer version's name without changing how it is read", () => {
    const read = readArtifact(openArtifact(noTabs, plan), id, { mode: "editing" })
    const seen = artifactSeen(read, id, { ...plan.file, version: 2, name: "trip.md" })
    expect(tabOf(seen)?.file.name).toBe("trip.md")
    expect(tabOf(seen)?.choices.mode).toBe("editing")
    expect(artifactSeen(seen, id, { ...plan.file, version: 2, name: "trip.md" })).toBe(
      seen,
    )
  })

  it("follows its new chat when that chat gets another id", () => {
    const started = showArtifactChat(openArtifact(noTabs, plan), id, "deleted", "n1")
    expect(tabOf(renameSession(started, "n1", "n2"))?.chat).toEqual({
      sessionId: "n2",
      shown: true,
    })
  })
})
