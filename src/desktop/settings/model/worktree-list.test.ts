import { expect, it } from "vitest"
import machines from "../../../../protocol/product/areas/machines/schema.json"
import {
  grouped,
  keptWords,
  MOST_REMOVED_SHOWN,
  ofProject,
  removalWords,
  removedWords,
  restoralWords,
  usedWords,
  type Removal,
  type Restoral,
  type Worktree,
  type WorktreeContents,
} from "./worktree-list"

const one = (chat: string, stands: Worktree["stands"], removedAtMs?: number) => ({
  sessionId: chat,
  project: "/code/web",
  branch: `nessa/${chat}`,
  folder: `/own/${chat}`,
  stands,
  ...(removedAtMs === undefined ? {} : { removedAtMs }),
})
const MB = 1024 ** 2

it("[WTLIST-005|unit|the-newest-removed] shows the ones removed last, and says that there are more", () => {
  const removed = Array.from({ length: MOST_REMOVED_SHOWN + 1 }, (_, at) =>
    one(`gone${at}`, "removed", at),
  )
  const all = [one("a", "used"), one("b", "kept"), ...removed]
  const groups = grouped({ all, areMore: false })
  expect(groups.used.map(({ sessionId }) => sessionId)).toEqual(["a"])
  expect(groups.kept.map(({ sessionId }) => sessionId)).toEqual(["b"])
  expect(groups.removed[0]?.sessionId).toBe(`gone${MOST_REMOVED_SHOWN}`)
  expect(groups.removed).toHaveLength(MOST_REMOVED_SHOWN)
  expect(groups.areMoreRemoved).toBe(true)
  const shown = grouped({ all, areMore: false }, true)
  expect(shown.removed).toHaveLength(MOST_REMOVED_SHOWN + 1)
  expect(shown.areMoreRemoved).toBe(false)
})

it("[PROJWT-001|unit|whose-it-is] goes by the chat's project, and by the folder once the chat is gone", () => {
  const at = (chat: string, project: string) => ({ ...one(chat, "kept"), project })
  const all = [
    at("here", "/code/other"),
    at("there", "/code/web"),
    at("gone", "/code/web"),
    at("gone-beside", "/code/web-old"),
    at("gone-inside", "/code"),
  ]
  const chats = new Map([
    ["here", "web"],
    ["there", "api"],
  ])
  const shown = (folder?: string) =>
    ofProject(
      { all, areMore: true },
      {
        id: "web",
        projectOf: (chat) => chats.get(chat),
        ...(folder ? { folder } : {}),
      },
    )
  const names = (folder?: string) => shown(folder).all.map(({ sessionId }) => sessionId)
  expect(names("/code/web")).toEqual(["here", "gone", "gone-inside"])
  expect(names("/code/web/")).toEqual(["here", "gone", "gone-inside"])
  expect(names()).toEqual(["here"])
  expect(shown().areMore).toBe(true)
  const onWindows = (folder: string) =>
    ofProject(
      { all: [at("gone", "C:/code/web")], areMore: false },
      { id: "web", folder, projectOf: () => undefined },
    ).all.length
  expect(onWindows("C:\\code\\web\\app")).toBe(1)
  expect(onWindows("C:\\code\\web-old")).toBe(0)
})

it("[WTLIST-005|unit|sizes-as-they-come] says a size only once it is known", () => {
  const used = [one("a", "used"), one("b", "used")]
  const first = new Map<string, WorktreeContents | "unread">([
    ["a", { freesBytes: 100 * MB }],
  ])
  expect(usedWords(used, first)).toBe("2 worktrees")
  expect(usedWords(used, new Map([...first, ["b", { freesBytes: 20 * MB }]]))).toBe(
    "2 worktrees · 120 MB",
  )
  expect(usedWords(used, new Map([...first, ["b", "unread"]]))).toBe("2 worktrees")
  expect(keptWords(undefined)).toBe("Its chat was deleted")
  expect(keptWords("unread")).toBe("Its chat was deleted")
  expect(keptWords({ freesBytes: 5 * MB })).toBe("Its chat was deleted · 5 MB")
  expect(keptWords({ freesBytes: 5 * MB, heldBy: "git_at_work" })).toBe(
    "Git isn’t finished in it · 5 MB",
  )
})

it("[WTCLEAR-005|unit|the-day-it-goes] says when a kept one goes, unless it can't", () => {
  const goes = Date.UTC(2027, 0, 7, 12)
  expect(keptWords({ freesBytes: 5 * MB }, goes, "en")).toBe(
    "Its chat was deleted · 5 MB · goes after Jan 7",
  )
  expect(keptWords({ heldBy: "git_at_work" }, goes, "en")).toBe(
    "Git isn’t finished in it",
  )
  expect(keptWords({ freesBytes: 5 * MB }, undefined, "en")).not.toContain("goes")
})

it("[WTLIST-005|unit|why-it-stays] has words for every answer that is not done", () => {
  const { WorktreeRemoval, WorktreeRestoral } = machines.$defs
  const quiet = ["done", "not_kept", "not_removed"]
  for (const outcome of WorktreeRemoval.enum as Removal[])
    expect(removalWords(outcome) === undefined, outcome).toBe(quiet.includes(outcome))
  for (const outcome of WorktreeRestoral.enum as Restoral[])
    expect(restoralWords(outcome) === undefined, outcome).toBe(quiet.includes(outcome))
  expect(removedWords(Date.UTC(2026, 11, 30, 12), "en")).toBe("Removed Dec 30")
  expect(removedWords(undefined)).toBe("Removed")
})
