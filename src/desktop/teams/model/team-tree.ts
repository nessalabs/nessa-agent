export interface Team {
  readonly groupId: string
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
  const byId = new Map(groups.map((group) => [group.groupId, group]))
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
      if (!seen.has(child.groupId)) total += 1 + count(child.groupId, seen)
    inside.set(id, total)
    return total
  }
  for (const group of groups) count(group.groupId, new Set())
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
  while (at && !seen.has(at.groupId)) {
    seen.add(at.groupId)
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
    for (const child of childrenOf(tree, at)) walk(child.groupId)
  }
  if (tree.byId.has(id)) walk(id)
  return out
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
    const inside = insideOf(tree, team.groupId)
    const unfolded = inside > 0 && open.has(team.groupId)
    rows.push({ team, depth, inside, open: unfolded })
    if (unfolded)
      for (const child of childrenOf(tree, team.groupId)) walk(child, depth + 1)
  }
  walk(tree.root, 0)
  return rows
}

export function initiallyOpen(tree: TeamTree): ReadonlySet<string> {
  return new Set([
    tree.root.groupId,
    ...childrenOf(tree, tree.root.groupId).map((team) => team.groupId),
  ])
}

export interface FoundTeam {
  readonly team: Team
  readonly above: readonly string[]
}

export function findTeams(tree: TeamTree, query: string): readonly FoundTeam[] {
  const wanted = query.trim().toLocaleLowerCase()
  if (wanted === "") return []
  return subtreeOf(tree, tree.root.groupId)
    .map((id) => tree.byId.get(id))
    .filter((team): team is Team => team !== undefined)
    .filter((team) => team.name.toLocaleLowerCase().includes(wanted))
    .map((team) => ({
      team,
      above: pathOf(tree, team.groupId)
        .slice(0, -1)
        .map((each) => each.name),
    }))
}

export function everyTeam(tree: TeamTree): readonly TeamRow[] {
  return visibleRows(tree, new Set(tree.byId.keys()))
}

export const peoplePageSize = 25

export function shownOf<T>(
  list: readonly T[],
  limit: boolean | number,
): { readonly shown: readonly T[]; readonly hidden: number } {
  if (limit === true) return { shown: list, hidden: 0 }
  const max = limit === false ? peopleShown : limit
  if (list.length <= max) return { shown: list, hidden: 0 }
  return { shown: list.slice(0, max), hidden: list.length - max }
}
