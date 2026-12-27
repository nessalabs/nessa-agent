import { describe, expect, it } from "vitest"
import {
  findTeams,
  initiallyOpen,
  everyTeam,
  pathOf,
  shownOf,
  insideOf,
  subtreeOf,
  teamTree,
  visibleRows,
  type TeamTree,
  type Team,
} from "./team-tree"

const team = (id: string, parentId: string | null, memberCount = 1): Team => ({
  groupId: id,
  parentId,
  name: id[0]!.toUpperCase() + id.slice(1),
  memberCount,
})

const groups = [
  team("labs", null, 9),
  team("design", "labs"),
  team("product", "design"),
  team("mobile", "product"),
  team("brand", "design"),
  team("platform", "labs"),
  team("gateway", "platform"),
  team("support", "labs"),
]

function tree(list: readonly Team[] = groups): TeamTree {
  const built = teamTree(list)
  if (!built) throw new Error("no root")
  return built
}

const ids = (rows: readonly { team: Team }[]) => rows.map((row) => row.team.groupId)

describe("team tree", () => {
  it("has no tree without a root", () => {
    expect(teamTree([team("design", "labs")])).toBeUndefined()
  })

  it("reads paths root first and subtrees in list order", () => {
    const t = tree()
    expect(pathOf(t, "mobile").map((each) => each.groupId)).toEqual([
      "labs",
      "design",
      "product",
      "mobile",
    ])
    expect(subtreeOf(t, "design")).toEqual(["design", "product", "mobile", "brand"])
    expect(subtreeOf(t, "nowhere")).toEqual([])
  })

  it("[GROUP-011|test|the-list-leaves-out-everyone] starts with the first teams open and deeper teams folded, without the team that holds everyone", () => {
    const t = tree()
    const rows = visibleRows(t, initiallyOpen(t))
    expect(ids(rows)).toEqual([
      "design",
      "product",
      "brand",
      "platform",
      "gateway",
      "support",
    ])
    const product = rows.find((row) => row.team.groupId === "product")
    expect(product).toMatchObject({ depth: 1, inside: 1, open: false })
    expect(rows.find((row) => row.team.groupId === "support")).toMatchObject({
      inside: 0,
      open: false,
    })
  })

  it("never draws a leaf as open, even when asked", () => {
    const t = tree()
    const rows = visibleRows(t, new Set(["labs", "support"]))
    expect(rows.find((row) => row.team.groupId === "support")?.open).toBe(false)
  })

  it("finds teams by name with the names above them", () => {
    const found = findTeams(tree(), "  MOB ")
    expect(found.map((each) => [each.team.groupId, each.above])).toEqual([
      ["mobile", ["Design", "Product"]],
    ])
    expect(findTeams(tree(), " ")).toEqual([])
    expect(findTeams(tree(), "labs")).toEqual([])
  })

  it("lists every team in tree order, whatever its depth", () => {
    const rows = everyTeam(tree())
    expect(ids(rows)).toEqual(subtreeOf(tree(), "labs").slice(1))
    expect(rows.find((each) => each.team.groupId === "mobile")?.depth).toBe(2)
  })

  it("shows five people and counts the rest", () => {
    const seven = [1, 2, 3, 4, 5, 6, 7]
    expect(shownOf(seven, false)).toEqual({ shown: [1, 2, 3, 4, 5], hidden: 2 })
    expect(shownOf(seven, true)).toEqual({ shown: seven, hidden: 0 })
    expect(shownOf([1, 2], false)).toEqual({ shown: [1, 2], hidden: 0 })
  })
})

describe("insideOf", () => {
  it("counts every team below, at any depth", () => {
    const at = tree()
    expect(insideOf(at, at.root.groupId)).toBe(subtreeOf(at, at.root.groupId).length - 1)
  })
})
