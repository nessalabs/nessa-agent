import { describe, expect, it } from "vitest"
import {
  deleteBlock,
  findTeams,
  initiallyOpen,
  moveTargets,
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
  id,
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

const ids = (rows: readonly { team: Team }[]) => rows.map((row) => row.team.id)

describe("team tree", () => {
  it("has no tree without a root", () => {
    expect(teamTree([team("design", "labs")])).toBeUndefined()
  })

  it("reads paths root first and subtrees in list order", () => {
    const t = tree()
    expect(pathOf(t, "mobile").map((each) => each.id)).toEqual([
      "labs",
      "design",
      "product",
      "mobile",
    ])
    expect(subtreeOf(t, "design")).toEqual(["design", "product", "mobile", "brand"])
    expect(subtreeOf(t, "nowhere")).toEqual([])
  })

  it("starts with the root and its children open, deeper teams folded", () => {
    const t = tree()
    const rows = visibleRows(t, initiallyOpen(t))
    expect(ids(rows)).toEqual([
      "labs",
      "design",
      "product",
      "brand",
      "platform",
      "gateway",
      "support",
    ])
    const product = rows.find((row) => row.team.id === "product")
    expect(product).toMatchObject({ depth: 2, inside: 1, open: false })
    expect(rows.find((row) => row.team.id === "support")).toMatchObject({
      inside: 0,
      open: false,
    })
  })

  it("never draws a leaf as open, even when asked", () => {
    const t = tree()
    const rows = visibleRows(t, new Set(["labs", "support"]))
    expect(rows.find((row) => row.team.id === "support")?.open).toBe(false)
  })

  it("finds teams by name with the names above them", () => {
    const found = findTeams(tree(), "  MOB ")
    expect(found.map((each) => [each.team.id, each.above])).toEqual([
      ["mobile", ["Labs", "Design", "Product"]],
    ])
    expect(findTeams(tree(), " ")).toEqual([])
  })

  it("offers every team but the moved one and those under it", () => {
    const targets = moveTargets(tree(), "design")
    expect(ids(targets)).toEqual(["labs", "platform", "gateway", "support"])
    expect(targets.find((each) => each.team.id === "labs")?.current).toBe(true)
    expect(moveTargets(tree(), "labs")).toEqual([])
  })

  it("leaves out a target past the depth the host gives, and none without one", () => {
    const limit = 5
    const chain = [team("t0", null)]
    for (let at = 1; at < limit; at += 1) chain.push(team(`t${at}`, `t${at - 1}`))
    const deep = [...chain, team("pair", "t0"), team("pairchild", "pair")]
    const targets = ids(moveTargets(tree(deep), "pair", limit))
    expect(targets).toContain(`t${limit - 3}`)
    expect(targets).not.toContain(`t${limit - 2}`)
    expect(ids(moveTargets(tree(deep), "pair"))).toContain(`t${limit - 1}`)
  })

  it("says why a team can't be deleted, in the gateway's order", () => {
    const t = tree()
    expect(deleteBlock(t, "labs", 0)).toBe("root")
    expect(deleteBlock(t, "design", 2)).toBe("children")
    expect(deleteBlock(t, "brand", 1)).toBe("owns")
    expect(deleteBlock(t, "brand", 0)).toBeUndefined()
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
    expect(insideOf(at, at.root.id)).toBe(subtreeOf(at, at.root.id).length - 1)
  })
})
