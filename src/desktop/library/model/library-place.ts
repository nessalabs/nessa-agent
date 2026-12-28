import type { ArtifactRef } from "../../cloud/model/artifact-ref"
import type { ArtifactPlace } from "../../cloud/model/copies"

export type LibraryTab = "recents" | "artifacts" | "projects"

export type LibraryWhere = "any" | ArtifactPlace

export interface FolderRef {
  readonly gatewayId: string
  readonly folderId: string
}

export type LibraryNaming =
  | { readonly kind: "new" }
  | {
      readonly kind: "rename"
      readonly folder: FolderRef
      readonly from: string
    }
  | {
      readonly kind: "artifact"
      readonly artifact: ArtifactRef
      readonly from: string
      readonly title?: string
    }

export interface LibraryPlace {
  readonly tab: LibraryTab
  readonly project: string | null
  readonly folder: FolderRef | null
  readonly where: LibraryWhere
  readonly naming: LibraryNaming | null
}

export type LibraryPlaceEvent =
  | { readonly type: "tab"; readonly tab: LibraryTab }
  | { readonly type: "project"; readonly project: string }
  | { readonly type: "folder"; readonly folder: FolderRef }
  | { readonly type: "up" }
  | { readonly type: "top" }
  | { readonly type: "where"; readonly where: LibraryWhere }
  | { readonly type: "newFolder" }
  | {
      readonly type: "renameFolder"
      readonly folder: FolderRef & { readonly name: string }
    }
  | {
      readonly type: "renameArtifact"
      readonly artifact: ArtifactRef & { readonly name: string; readonly title?: string }
    }
  | { readonly type: "named" }
  | { readonly type: "folders"; readonly folders: readonly FolderRef[] }
  | {
      readonly type: "openAt"
      readonly tab?: LibraryTab
      readonly where?: LibraryWhere
      readonly project?: string | null
      readonly folder?: FolderRef | null
    }

export const libraryStart: LibraryPlace = {
  tab: "recents",
  project: null,
  folder: null,
  where: "any",
  naming: null,
}

export function projectPlace(project: string): LibraryPlace {
  return { ...libraryStart, tab: "artifacts", project }
}

export function sameFolder(a: FolderRef | null, b: FolderRef | null): boolean {
  return a === null || b === null
    ? a === b
    : a.gatewayId === b.gatewayId && a.folderId === b.folderId
}

export function browsingProjects(place: LibraryPlace): boolean {
  return place.tab === "projects" && place.project === null && place.folder === null
}

export function showsFolders(place: LibraryPlace): boolean {
  return place.folder === null && (place.project !== null || place.tab === "artifacts")
}

export function stepLibraryPlace(
  place: LibraryPlace,
  event: LibraryPlaceEvent,
): LibraryPlace {
  switch (event.type) {
    case "tab":
      return { ...place, tab: event.tab, project: null, folder: null, naming: null }
    case "project":
      return { ...place, project: event.project, folder: null, naming: null }
    case "folder":
      return showsFolders(place)
        ? { ...place, folder: event.folder, naming: null }
        : place
    case "up":
      return place.folder !== null
        ? { ...place, folder: null, naming: null }
        : { ...place, project: null, naming: null }
    case "top":
      return { ...place, project: null, folder: null, naming: null }
    case "where":
      return { ...place, where: event.where }
    case "newFolder":
      return {
        ...place,
        tab: place.project === null ? "artifacts" : place.tab,
        folder: null,
        where: "any",
        naming: { kind: "new" },
      }
    case "renameFolder":
      return showsFolders(place)
        ? {
            ...place,
            naming: { kind: "rename", folder: event.folder, from: event.folder.name },
          }
        : place
    case "renameArtifact": {
      const { gatewayId, artifactId, name, title } = event.artifact
      return {
        ...place,
        naming: {
          kind: "artifact",
          artifact: { gatewayId, artifactId },
          from: name,
          ...(title === undefined ? {} : { title }),
        },
      }
    }
    case "named":
      return place.naming === null ? place : { ...place, naming: null }
    case "folders":
      return withFolders(place, event.folders)
    case "openAt":
      return {
        ...libraryStart,
        tab: event.tab ?? "artifacts",
        where: event.where ?? "any",
        project: event.project ?? null,
        folder: event.folder ?? null,
      }
  }
}

function withFolders(place: LibraryPlace, folders: readonly FolderRef[]): LibraryPlace {
  const exists = (folder: FolderRef) => folders.some((each) => sameFolder(each, folder))
  const lostFolder = place.folder !== null && !exists(place.folder)
  const lostNaming = place.naming?.kind === "rename" && !exists(place.naming.folder)
  if (!lostFolder && !lostNaming) return place
  return {
    ...place,
    folder: lostFolder ? null : place.folder,
    naming: lostNaming ? null : place.naming,
  }
}
