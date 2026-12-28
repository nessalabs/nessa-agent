import { describe, expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import {
  addNewTab,
  artifactGone,
  artifactSeen,
  artifactTabId,
  chatFateLearned,
  chatStanding,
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
  chatSessions,
  dropSession,
  hideArtifactChat,
  hasNewChat,
  showArtifactChat,
  type ArtifactTab,
  type OpenedArtifact,
  type ProjectTabs,
} from "./project-tabs"
import { projectOfKey, tabIdOf } from "./page-panes"

const opened = (sessionId: string, artifactId: string, name: string): OpenedArtifact => ({
  gatewayId: "local",
  sessionId,
  file: {
    kind: "file",
    artifactId,
    version: 1,
    name,
    digest: artifactId,
    mediaType: "text/markdown",
    size: 1,
  },
})
const plan = opened("s1", "a1", "plan.md")
const page = opened("s2", "a2", "trip.html")
const idOf = ({ gatewayId, file }: OpenedArtifact) =>
  artifactTabId({ gatewayId, artifactId: file.artifactId })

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
      return showArtifactChat(tabs, at.tab, true, "")
    case "fresh": {
      const chat = artifactsOf(tabs).find((tab) => tab.id === at.tab)?.chat
      if (chat?.shown) return tabs
      return showArtifactChat(
        chatFateLearned(tabs, at.tab, chat?.sessionId ?? "", "deleted"),
        at.tab,
        false,
        `fresh-${at.tab}`,
      )
    }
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
          gatewayId: `${artifact.gatewayId}-${tabs.tabs.length}`,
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

type Kept = "listed" | "archived" | "deleted"
type Chats = {
  readonly tabs: ProjectTabs
  readonly chats: Readonly<Record<string, Kept>>
  readonly wrong: string | null
}
type Decide = typeof chatStanding

const chatOf = (tabs: ProjectTabs) => artifactsOf(tabs)[0]?.chat

function chatStep(state: Chats, action: string, decide: Decide): Chats | undefined {
  const id = idOf(plan)
  const { tabs, chats } = state
  const [name, about = ""] = action.split(":")
  const tab = artifactsOf(tabs)[0]
  if (!tab) return undefined
  const { sessionId } = tab.chat
  if (sessionId === null) return undefined
  if (name === "show") {
    if (tab.chat.shown || chats[about]) return undefined
    const standing = decide(tab, chats[sessionId] === "listed")
    const known =
      standing === "deleted" ? chatFateLearned(tabs, id, sessionId, "deleted") : tabs
    const next = showArtifactChat(known, id, standing === "there", about)
    if (chatOf(next)?.sessionId !== about) return { ...state, tabs: next }
    return {
      tabs: next,
      chats: { ...chats, [about]: "listed" },
      wrong: chats[sessionId] === "deleted" ? null : "a new chat beside one that exists",
    }
  }
  if (name === "hide") return { ...state, tabs: hideArtifactChat(tabs, id) }
  if (name === "learn") {
    const kept = chats[sessionId]
    if (kept === "listed") return undefined
    return {
      ...state,
      tabs: chatFateLearned(tabs, id, sessionId, kept === "deleted" ? "deleted" : "kept"),
    }
  }
  if (name === "late")
    return { ...state, tabs: chatFateLearned(tabs, id, "s0", "deleted") }
  const kept = chats[about]
  if (name === "list")
    return kept === "archived"
      ? { ...state, chats: { ...chats, [about]: "listed" } }
      : undefined
  const to = name === "archive" ? "archived" : "deleted"
  if (kept !== "listed" && !(kept === "archived" && to === "deleted")) return undefined
  return {
    ...state,
    tabs: kept === "listed" ? dropSession(tabs, about) : tabs,
    chats: { ...chats, [about]: to },
  }
}

const chatIds = ["s1", "n1", "n2"]

function exploreChats(decide: Decide) {
  return checkReachable<Chats>({
    initial: {
      tabs: openArtifact(noTabs, plan),
      chats: { s1: "archived" },
      wrong: null,
    },
    actions: [
      "show:n1",
      "show:n2",
      "hide",
      "learn",
      "late",
      ...chatIds.flatMap((id) => [`list:${id}`, `archive:${id}`, `delete:${id}`]),
    ],
    step: (state, action) => chatStep(state, action, decide),
    invariants: [
      {
        name: "a chat shown is one the window lists",
        check: ({ tabs, chats }) => {
          const chat = chatOf(tabs)
          return !chat?.shown || chats[chat.sessionId ?? ""] === "listed"
        },
      },
      {
        name: "a new chat starts only when the one before is deleted",
        check: ({ wrong }) => wrong === null,
      },
    ],
  })
}

describe("[LIBTAB-003|property] the chat beside an artifact", () => {
  it("is its own chat, and a new one only after a deletion the computer confirmed", () => {
    const result = exploreChats(chatStanding)
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
    expect(result.visited).toBeGreaterThan(20)
  })

  it.each([
    ["before the computer has answered", "unknown"],
    ["for a chat that is only archived", "unlisted"],
  ])("catches a new chat started %s", (_, mistaken) => {
    const early = exploreChats((tab, held) => {
      const standing = chatStanding(tab, held)
      return standing === mistaken ? "deleted" : standing
    })
    expect(early.violation?.invariant).toBe(
      "a new chat starts only when the one before is deleted",
    )
  })

  it("starts over when its own new chat was never kept, and not for an artifact that is gone", () => {
    const id = idOf(plan)
    const lost = (sessionId: string) => (tabs: ProjectTabs) =>
      chatFateLearned(hideArtifactChat(tabs, id), id, sessionId, "missing")
    const opened = openArtifact(noTabs, plan)
    expect(
      artifactsOf(lost("s1")(opened)).map((tab) => chatStanding(tab, false)),
    ).toEqual(["unlisted"])
    const deleted = chatFateLearned(opened, id, "s1", "deleted")
    const fresh = lost("n1")(showArtifactChat(deleted, id, false, "n1"))
    expect(chatOf(showArtifactChat(fresh, id, false, "n2"))?.sessionId).toBe("n2")
    const gone = showArtifactChat(artifactGone(deleted, id), id, false, "n1")
    expect(chatOf(gone)?.shown).toBe(false)
  })

  it("is a new one from the start for an artifact in no chat, and never the one it had", () => {
    const { sessionId: _, ...alone } = plan
    const id = idOf(plan)
    const [tab] = artifactsOf(openArtifact(noTabs, alone))
    expect(tab && chatStanding(tab, false)).toBe("deleted")
    expect(tab && hasNewChat(tab)).toBe(false)
    const fresh = showArtifactChat(openArtifact(noTabs, alone), id, false, "n1")
    expect(chatOf(fresh)).toEqual({ sessionId: "n1", shown: true, fate: null })
    expect(chatSessions(fresh)).toEqual(["n1"])
    expect(openArtifact(fresh, plan)).toBe(fresh)
  })
})

describe("[LIBTAB-001|test] an artifact tab's place", () => {
  it("reads back as its Space and tab, whatever its ids hold", () => {
    const id = artifactTabId({ gatewayId: "gw/one:c1", artifactId: "a/1" })
    expect(projectOfKey(`~library/${id}`)).toBe("~library")
    expect(tabIdOf(`~library/${id}`)).toBe(id)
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
    const file = { ...plan.file, version: 2, name: "trip.md", title: "Our trip" }
    const titled = artifactSeen(seen, id, file)
    expect(tabOf(titled)?.file.title).toBe("Our trip")
  })

  it("follows its new chat when that chat gets another id", () => {
    const started = showArtifactChat(
      chatFateLearned(openArtifact(noTabs, plan), id, "s1", "deleted"),
      id,
      false,
      "n1",
    )
    expect(tabOf(renameSession(started, "n1", "n2"))?.chat).toEqual({
      sessionId: "n2",
      shown: true,
      fate: null,
    })
  })
})
