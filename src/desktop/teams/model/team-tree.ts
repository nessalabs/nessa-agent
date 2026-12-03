export interface Team {
  readonly id: string
  readonly parentId: string | null
  readonly name: string
  readonly memberCount: number
}

export interface TeamTree {
  readonly root: Team
  readonly byId: ReadonlyMap<string, Team>

  readonly children: ReadonlyMap<string, readonly Team[]>
  readonly inside: ReadonlyMap<string, number>
}

export const peopleShown = 5

export function teamTree(groups: readonly Team[]): TeamTree | undefined {
  const root = groups.find((group) => group.parentId === null)
  if (!root) return undefined
  const byId = new Map(groups.map((group) => [group.id, group]))
  const children = new Map<string, Team[]>()
  for (const group of groups) {
    if (group.parentId === null || !byId.has(group.parentId)) continue
    const siblings = children.get(group.parentId) ?? []
    children.set(group.parentId, [...siblings, group])
  }
  const inside = new Map<string, number>()
  const count = (id: string, seen: Set<string>): number => {
    const known = inside.get(id)
    if (known !== undefined) return known
    seen.add(id)
    let total = 0
    for (const child of children.get(id) ?? [])
      if (!seen.has(child.id)) total += 1 + count(child.id, seen)
    inside.set(id, total)
    return total
  }
  for (const group of groups) count(group.id, new Set())
  return { root, byId, children, inside }
}

export function insideOf(tree: TeamTree, id: string): number {
  return tree.inside.get(id) ?? 0
}

export function childrenOf(tree: TeamTree, id: string): readonly Team[] {
  return tree.children.get(id) ?? []
}

export function pathOf(tree: TeamTree, id: string): readonly Team[] {
  const path: Team[] = []
  const seen = new Set<string>()
  let at = tree.byId.get(id)
  while (at && !seen.has(at.id)) {
    seen.add(at.id)
    path.unshift(at)
    at = at.parentId === null ? undefined : tree.byId.get(at.parentId)
  }
  return path
}

export function subtreeOf(tree: TeamTree, id: string): readonly string[] {
  const out: string[] = []
  const seen = new Set<string>()
  const walk = (at: string) => {
    if (seen.has(at)) return
    seen.add(at)
    out.push(at)
    for (const child of childrenOf(tree, at)) walk(child.id)
  }
  if (tree.byId.has(id)) walk(id)
  return out
}

function heightOf(tree: TeamTree, id: string): number {
  return 1 + Math.max(0, ...childrenOf(tree, id).map((child) => heightOf(tree, child.id)))
}

export interface TeamRow {
  readonly team: Team
  readonly depth: number

  readonly inside: number
  readonly open: boolean
}

export function visibleRows(
  tree: TeamTree,
  open: ReadonlySet<string>,
): readonly TeamRow[] {
  const rows: TeamRow[] = []
  const walk = (team: Team, depth: number) => {
    const inside = insideOf(tree, team.id)
    const unfolded = inside > 0 && open.has(team.id)
    rows.push({ team, depth, inside, open: unfolded })
    if (unfolded) for (const child of childrenOf(tree, team.id)) walk(child, depth + 1)
  }
  walk(tree.root, 0)
  return rows
}

export function initiallyOpen(tree: TeamTree): ReadonlySet<string> {
  return new Set([tree.root.id, ...childrenOf(tree, tree.root.id).map((team) => team.id)])
}

export interface FoundTeam {
  readonly team: Team
  readonly above: readonly string[]
}

export function findTeams(tree: TeamTree, query: string): readonly FoundTeam[] {
  const wanted = query.trim().toLocaleLowerCase()
  if (wanted === "") return []
  return subtreeOf(tree, tree.root.id)
    .map((id) => tree.byId.get(id))
    .filter((team): team is Team => team !== undefined)
    .filter((team) => team.name.toLocaleLowerCase().includes(wanted))
    .map((team) => ({
      team,
      above: pathOf(tree, team.id)
        .slice(0, -1)
        .map((each) => each.name),
    }))
}

export interface MoveTarget {
  readonly team: Team
  readonly depth: number

  readonly current: boolean
}

export function moveTargets(
  tree: TeamTree,
  id: string,
  maxDepth = Number.POSITIVE_INFINITY,
): readonly MoveTarget[] {
  const team = tree.byId.get(id)
  if (!team || team.parentId === null) return []
  const excluded = new Set(subtreeOf(tree, id))
  const height = heightOf(tree, id)
  const out: MoveTarget[] = []
  const walk = (at: Team, depth: number) => {
    if (excluded.has(at.id)) return
    if (depth + 1 + height <= maxDepth)
      out.push({ team: at, depth, current: at.id === team.parentId })
    for (const child of childrenOf(tree, at.id)) walk(child, depth + 1)
  }
  walk(tree.root, 0)
  return out
}

export type DeleteBlock = "root" | "children" | "owns"

export function deleteBlock(
  tree: TeamTree,
  id: string,
  ownedCount: number,
): DeleteBlock | undefined {
  const team = tree.byId.get(id)
  if (!team || team.parentId === null) return "root"
  if (childrenOf(tree, id).length > 0) return "children"
  if (ownedCount > 0) return "owns"
  return undefined
}

export function shownOf<T>(
  list: readonly T[],
  all: boolean,
): { readonly shown: readonly T[]; readonly hidden: number } {
  if (all || list.length <= peopleShown) return { shown: list, hidden: 0 }
  return { shown: list.slice(0, peopleShown), hidden: list.length - peopleShown }
}
