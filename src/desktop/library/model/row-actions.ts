import type { CopyState } from "../../cloud/model/copies"
import type { PageLink } from "../../publish/model/page"
import type { FolderMoves, LibraryFolder } from "./library-folders"

export type RowAction =
  | { readonly kind: "open" }
  | { readonly kind: "chat" }
  | { readonly kind: "copyLink"; readonly url: string }
  | { readonly kind: "pageSettings"; readonly page: PageLink }
  | { readonly kind: "sync"; readonly on: boolean }
  | { readonly kind: "setUpSyncing" }
  | { readonly kind: "rename" }
  | { readonly kind: "moveTo"; readonly folders: readonly LibraryFolder[] }
  | { readonly kind: "moveOut"; readonly folder: LibraryFolder }

export interface RowFacts {
  readonly opens: boolean
  readonly inChat: boolean
  readonly page: PageLink | undefined
  readonly copy: CopyState | undefined
  readonly moves: FolderMoves
  readonly renames: boolean
  readonly pageSettings: boolean
  readonly canCopy: boolean
}

const syncActions: Readonly<Record<CopyState, RowAction | undefined>> = {
  off: { kind: "setUpSyncing" },
  only_here: { kind: "sync", on: true },
  failed: { kind: "sync", on: true },
  waiting: { kind: "sync", on: false },
  copied: { kind: "sync", on: false },
  not_copyable: undefined,
}

export function rowActions(facts: RowFacts): readonly (readonly RowAction[])[] {
  return [
    [
      ...(facts.opens ? [{ kind: "open" } as const] : []),
      ...(facts.inChat ? [{ kind: "chat" } as const] : []),
    ],
    cloudActions(facts),
    folderActions(facts),
  ].filter((group) => group.length > 0)
}

function cloudActions({
  page,
  copy,
  pageSettings,
  canCopy,
}: RowFacts): readonly RowAction[] {
  if (page)
    return [
      ...(canCopy && page.url !== undefined
        ? [{ kind: "copyLink", url: page.url } as const]
        : []),
      ...(pageSettings ? [{ kind: "pageSettings", page } as const] : []),
    ]
  const sync = copy === undefined ? undefined : syncActions[copy]
  return sync ? [sync] : []
}

function folderActions({
  renames,
  moves: { to, outOf },
}: RowFacts): readonly RowAction[] {
  return [
    ...(renames ? [{ kind: "rename" } as const] : []),
    ...(to.length > 0 ? [{ kind: "moveTo", folders: to } as const] : []),
    ...(outOf ? [{ kind: "moveOut", folder: outOf } as const] : []),
  ]
}
