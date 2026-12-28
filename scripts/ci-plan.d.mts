export type WorkspaceMember = {
  readonly name: string
  readonly dir: string
}

export type WorkspaceGraph = {
  readonly members: readonly WorkspaceMember[]
  readonly dependents: ReadonlyMap<string, ReadonlySet<string>>
}

export function readWorkspace(root: string): WorkspaceGraph
export function memberOf(graph: WorkspaceGraph, path: string): WorkspaceMember | undefined
export function reachableDependents(
  startNames: Iterable<string>,
  graph: WorkspaceGraph,
): string[]
