import type { FolderEntry, FolderListing, FolderRefusal } from "../model/folder-view"

export type FolderPlaceKind = "home" | "desktop" | "documents" | "downloads"

export interface FolderPlace {
  readonly kind: FolderPlaceKind
  readonly name: string
  readonly path: string
}

export type Answered<Value> =
  | { readonly ok: true; readonly value: Value }
  | { readonly ok: false; readonly why: FolderRefusal }

export interface FoundFolders {
  readonly entries: readonly FolderEntry[]
  readonly more: boolean
}

export interface MachineFoldersSource {
  places(machineId: string): Promise<Answered<readonly FolderPlace[]>>
  list(machineId: string, path: string): Promise<Answered<FolderListing>>
  search(machineId: string, path: string, words: string): Promise<Answered<FoundFolders>>
  create(machineId: string, path: string, name: string): Promise<Answered<FolderEntry>>
}
