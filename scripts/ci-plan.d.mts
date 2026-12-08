export type WorkspaceMember = {
  readonly name: string
  readonly dir: string
}

export type WorkspaceGraph = {
  readonly members: readonly WorkspaceMember[]
  readonly dependents: ReadonlyMap<string, ReadonlySet<string>>
}

export function readWorkspace(root: string): WorkspaceGraph
