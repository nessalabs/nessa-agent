import { describe, expect, it } from "vitest"
import { summary } from "../../workspace/testing"
import { chatsGroups, chatsShown } from "./project-chats"

const sessions = [
  summary("lead", "p", 50),
  summary("ask", "p", 40, "needs-you"),
  summary("run-old", "p", 20, "running"),
  summary("run-new", "p", 60, "running"),
  summary("b", "p", 30, "idle", { title: "beta", startedAt: 1 }),
  summary("a", "p", 10, "idle", { title: "Alpha", startedAt: 5 }),
  summary("other", "q", 99),
]

const ids = (groups: ReturnType<typeof chatsGroups>) =>
  groups.map((group) => [group.id, group.sessions.map((session) => session.id)])

describe("the Chats tab's groups", () => {
  it("puts the coordinator alone first, then Needs you, Working and Earlier", () => {
    expect(
      ids(
        chatsGroups(sessions, {
          project: "p",
          lead: "lead",
          query: "",
          sort: "activity",
          models: [],
        }),
      ),
    ).toEqual([
      ["coordinator", ["lead"]],
      ["needs-you", ["ask"]],
      ["working", ["run-new", "run-old"]],
      ["earlier", ["b", "a"]],
    ])
  })

  it("[CHATREMIND-001|test|one-group-for-a-chat] puts a chat set aside under Set aside until its time, then under Reminders", () => {
    const reminders = new Map([
      ["lead", 5],
      ["ask", 90],
      ["run-old", null],
      ["b", 70],
      ["a", 10],
    ])
    const at = (now: number) =>
      ids(
        chatsGroups(sessions, {
          project: "p",
          lead: "lead",
          query: "",
          sort: "name",
          models: [],
          reminders,
          now,
        }),
      )
    expect(at(10)).toEqual([
      ["coordinator", ["lead"]],
      ["due", ["a"]],
      ["working", ["run-new"]],
      ["aside", ["b", "ask", "run-old"]],
    ])
    expect(at(90)).toEqual([
      ["coordinator", ["lead"]],
      ["due", ["a", "b", "ask"]],
      ["working", ["run-new"]],
      ["aside", ["run-old"]],
    ])
  })

  it("sorts every group but Working by the chosen order", () => {
    const by = (sort: "name" | "created") =>
      ids(
        chatsGroups(sessions, {
          project: "p",
          lead: "lead",
          query: "",
          sort,
          models: [],
        }),
      )
    expect(by("name")).toContainEqual(["earlier", ["a", "b"]])
    expect(by("created")).toContainEqual(["earlier", ["a", "b"]])
    expect(by("name")).toContainEqual(["working", ["run-new", "run-old"]])
  })

  it("leaves out other projects and what the search does not match", () => {
    expect(
      ids(
        chatsGroups(sessions, {
          project: "p",
          lead: "lead",
          query: "alp",
          sort: "activity",
          models: [],
        }),
      ),
    ).toEqual([["earlier", ["a"]]])
    expect(
      chatsGroups(sessions, {
        project: "p",
        lead: undefined,
        query: "",
        sort: "activity",
        models: [],
      })
        .flatMap((group) => group.sessions)
        .some((session) => session.channelId !== "p"),
    ).toBe(false)
  })

  it("lists the lead with the rest when the project has no coordinator", () => {
    expect(
      ids(
        chatsGroups(sessions, {
          project: "p",
          lead: undefined,
          query: "",
          sort: "activity",
          models: [],
        }),
      )[0],
    ).toEqual(["needs-you", ["ask"]])
  })
})

describe("[SPACE-006|unit] the chats a New tab lists in an app", () => {
  it("puts one that waits first, then the newest, and only the app's own", () => {
    const waits = { ...summary("waits", "own", 100), status: "needs-you" as const }
    const all = [
      summary("old", "own", 200),
      summary("elsewhere", "other", 900),
      waits,
      summary("new", "own", 800),
    ]
    const shown = (most: number) => chatsShown(all, "own", most).map(({ id }) => id)
    expect(shown(6)).toEqual(["waits", "new", "old"])
    expect(shown(2)).toEqual(["waits", "new"])
    expect(chatsShown(all, "none", 6)).toEqual([])
  })
})
