import { describe, expect, it } from "vitest"
import { teamTree } from "../../teams"
import { isGone, scopeName } from "./scope-name"

const tree = teamTree([
  { groupId: "org", parentId: null, name: "Nessa Labs", memberCount: 1 },
  { groupId: "design", parentId: "org", name: "Design", memberCount: 1 },
])
const people = [{ principalId: "mira", name: "Mira" }]

describe("the name of whose cost it is", () => {
  it.each([
    [{ kind: "organization" }, "Nessa Labs"],
    [{ kind: "team", id: "design" }, "Design"],
    [{ kind: "team", id: "b5a84251" }, "Deleted group"],
    [{ kind: "person", id: "mira" }, "Mira"],
    [{ kind: "person", id: "b5a84251" }, "Former member"],
  ] as const)("[USAGE-009|test|gone-in-words] names %o as %s", (scope, name) => {
    expect(scopeName(scope, { tree, people })).toBe(name)
    expect(isGone(scope, { tree, people })).toBe(/^(Deleted|Former)/.test(name))
  })

  it.each([
    [{ kind: "team", id: "design" }, "Unnamed group"],
    [{ kind: "person", id: "mira" }, "Unnamed person"],
  ] as const)(
    "[USAGE-009|test|unread-is-not-gone] calls %o %s while nobody could read the names",
    (scope, name) => {
      const unread = { tree: undefined, people: undefined }
      expect(scopeName(scope, unread)).toBe(name)
      expect(isGone(scope, unread)).toBe(false)
    },
  )
})
