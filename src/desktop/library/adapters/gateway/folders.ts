import {
  LibraryErrorCode,
  NessaLibraryError,
  type ArtifactFolder,
  type ArtifactPlace,
  type LibraryApi,
} from "@nessa/client"
import { cloudChangesMs, type Follow } from "../../../cloud/adapters/gateway/follow"
import { CloudRefused, refusalOf, type CloudRefusal } from "../../../cloud/model/refusal"
import type { ArtifactSource } from "../../../workspace/application/ports"
import type { FolderSource } from "../../application/ports"
import {
  folderKey,
  type FolderChange,
  type LibraryFolder,
} from "../../model/library-folders"
import type { FolderRef } from "../../model/library-place"
import type { LibraryRow } from "../../model/library-row"

export interface LibraryClient {
  readonly library?: LibraryApi
}

export interface GatewayFoldersPorts {
  readonly gatewayIds: () => readonly string[]
  readonly clientOf: (gatewayId: string) => Promise<LibraryClient>
  readonly newest: ArtifactSource["newest"]
  readonly changes: readonly Follow[]
  readonly after: (ms: number, run: () => void) => () => void
}

type Listed = LibraryFolder & { readonly change: number }

export function gatewayFolders(ports: GatewayFoldersPorts): FolderSource {
  const followers = new Set<() => void>()
  const listed = new Map<string, readonly Listed[]>()
  let renaming: { readonly requestId: string; readonly expected: number } | undefined
  let stopLooking: (() => void) | undefined
  const tellAll = () => [...followers].forEach((changed) => changed())

  const apiAt = async (gatewayId: string) => {
    const client = await ports.clientOf(gatewayId).catch((cause: unknown) => {
      throw cause instanceof CloudRefused ? cause : new CloudRefused({ kind: "offline" })
    })
    const { library } = client
    if (!library) throw new CloudRefused({ kind: "not_available" })
    return library
  }

  const listAt = async (gatewayId: string): Promise<readonly Listed[]> => {
    const library = await apiAt(gatewayId)
    const found: ArtifactFolder[] = []
    let cursor: string | undefined
    do {
      const page = await library.folders(cursor === undefined ? {} : { cursor })
      found.push(...page.folders)
      cursor = page.next
    } while (cursor !== undefined)
    const folders = foldersOn(gatewayId, found)
    listed.set(gatewayId, folders)
    return folders
  }

  const folders = () =>
    answered(async () => {
      const gatewayIds = ports.gatewayIds()
      for (const known of listed.keys())
        if (!gatewayIds.includes(known)) listed.delete(known)
      const reads = await Promise.allSettled(gatewayIds.map(listAt))
      const refused = reads.find((read) => read.status === "rejected")
      if (refused && reads.every((read) => read.status === "rejected"))
        throw refused.reason
      return gatewayIds.flatMap((gatewayId) => listed.get(gatewayId) ?? [])
    })

  const lookAgain = () => {
    stopLooking = ports.after(cloudChangesMs, () => {
      lookAgain()
      const before = heldNow(listed)
      void folders().then(
        () => {
          if (heldNow(listed) !== before) tellAll()
        },
        () => undefined,
      )
    })
  }

  const expectedOf = async (requestId: string, folder: FolderRef) => {
    if (renaming?.requestId === requestId) return renaming.expected
    const named = (all: readonly Listed[] | undefined) =>
      all?.find((each) => each.folderId === folder.folderId)
    const held =
      named(listed.get(folder.gatewayId)) ?? named(await listAt(folder.gatewayId))
    if (!held) throw new CloudRefused({ kind: "gone" })
    renaming = { requestId, expected: held.change }
    return held.change
  }

  const carryOut = async (requestId: string, change: FolderChange): Promise<void> => {
    switch (change.kind) {
      case "create": {
        const library = await apiAt(change.gatewayId)
        const place = placeOf(change)
        await library.createFolder({ requestId, name: change.name, place })
        return
      }
      case "rename": {
        const { gatewayId, folderId } = change.folder
        const library = await apiAt(gatewayId)
        const expectedChange = await expectedOf(requestId, change.folder)
        await library.renameFolder({
          requestId,
          folderId,
          expectedChange,
          name: change.name,
        })
        return
      }
      case "delete": {
        const { gatewayId, folderId } = change.folder
        await (await apiAt(gatewayId)).deleteFolder({ requestId, folderId })
        return
      }
      case "move": {
        const { gatewayId, artifactId } = change.artifact
        if (change.to !== null && change.to.gatewayId !== gatewayId)
          throw new CloudRefused({ kind: "not_allowed" })
        const place = placeOf(change.to ?? change)
        const library = await apiAt(gatewayId)
        await library.moveArtifact({
          requestId,
          artifactId,
          place,
        })
        return
      }
      case "renameArtifact": {
        const { gatewayId, artifactId } = change.artifact
        const library = await apiAt(gatewayId)
        await library.renameArtifact({
          requestId,
          artifactId,
          expectedChange: change.expected,
          name: change.name,
        })
      }
    }
  }

  return {
    folders,
    change: (requestId, change) =>
      answered(() => carryOut(requestId, change)).finally(tellAll),
    make: (requestId, { gatewayId, name, ...home }) =>
      answered(async (): Promise<LibraryRow> => {
        const library = await apiAt(gatewayId)
        const place = placeOf(home)
        const made = await library.createArtifact({ requestId, name, place })
        const { version: first, change } = await ports.newest({
          gatewayId,
          artifactId: made.artifactId,
        })
        const { artifactId, version, digest, mimeType, size, recordedAt } = first
        return {
          gatewayId,
          artifactId,
          name: made.name,
          mimeType,
          kind: "document",
          size,
          version,
          digest,
          recordedAt,
          publisher: "person",
          reach: "own",
          change,
          ...made.place,
        }
      }).finally(tellAll),
    follow: (changed) => {
      const tell = () => changed()
      followers.add(tell)
      if (!stopLooking) lookAgain()
      const stops = ports.changes.map((follow) => follow(tell))
      return () => {
        stops.forEach((stop) => stop())
        followers.delete(tell)
        if (followers.size > 0) return
        stopLooking?.()
        stopLooking = undefined
      }
    },
  }
}

function placeOf({ folderId, channelId }: ArtifactPlace): ArtifactPlace {
  if (folderId !== undefined) return { folderId }
  return channelId === undefined ? {} : { channelId }
}

function foldersOn(
  gatewayId: string,
  found: readonly ArtifactFolder[],
): readonly Listed[] {
  const byId = new Map(found.map((folder) => [folder.folderId, folder]))
  const projectOf = (folder: ArtifactFolder): string | undefined => {
    const passed = new Set<string>()
    let at: ArtifactFolder | undefined = folder
    while (at?.place.folderId !== undefined && !passed.has(at.folderId)) {
      passed.add(at.folderId)
      at = byId.get(at.place.folderId)
    }
    return at?.place.channelId
  }
  return found.map((folder) => {
    const channelId = projectOf(folder)
    return {
      gatewayId,
      folderId: folder.folderId,
      name: folder.name,
      change: folder.change,
      ...(channelId === undefined ? {} : { channelId }),
    }
  })
}

function heldNow(listed: ReadonlyMap<string, readonly Listed[]>): string {
  return JSON.stringify(
    [...listed.values()]
      .flat()
      .map((folder) => [folderKey(folder), folder.change, folder.channelId]),
  )
}

const refusals: Readonly<Record<LibraryErrorCode, CloudRefusal>> = {
  [LibraryErrorCode.NotAvailableYet]: { kind: "not_available" },
  [LibraryErrorCode.InvalidRequest]: { kind: "not_allowed" },
  [LibraryErrorCode.ArtifactNotFound]: { kind: "gone" },
  [LibraryErrorCode.FolderNotFound]: { kind: "gone" },
  [LibraryErrorCode.ProjectNotFound]: { kind: "gone" },
  [LibraryErrorCode.ConversationNotFound]: { kind: "gone" },
  [LibraryErrorCode.StaleChange]: { kind: "changed_since" },
  [LibraryErrorCode.FolderCycle]: { kind: "not_allowed" },
  [LibraryErrorCode.DifferentOwner]: { kind: "not_allowed" },
  [LibraryErrorCode.TypeChanged]: { kind: "not_allowed" },
  [LibraryErrorCode.LibraryLimitReached]: { kind: "limit_reached", limit: "library" },
  [LibraryErrorCode.LinksFull]: { kind: "limit_reached", limit: "library" },
  [LibraryErrorCode.SubscriptionCapacity]: { kind: "unavailable" },
  [LibraryErrorCode.SubscriptionDuplicate]: { kind: "not_allowed" },
  [LibraryErrorCode.UnknownSubscription]: { kind: "gone" },
  [LibraryErrorCode.RequestConflict]: { kind: "not_allowed" },
  [LibraryErrorCode.AttachmentCleanupUnavailable]: { kind: "unavailable" },
  [LibraryErrorCode.LibraryStorageUnavailable]: { kind: "unavailable" },
  [LibraryErrorCode.LibraryAuditUnavailable]: { kind: "unavailable" },
}

function refusalFrom(cause: unknown): CloudRefusal {
  if (!(cause instanceof NessaLibraryError)) return refusalOf(cause)
  if (cause.refusal !== undefined) return refusals[cause.refusal]
  return { kind: cause.isMalformed ? "malformed" : "unanswered" }
}

async function answered<Answer>(ask: () => Promise<Answer>): Promise<Answer> {
  try {
    return await ask()
  } catch (cause) {
    throw cause instanceof CloudRefused ? cause : new CloudRefused(refusalFrom(cause))
  }
}
