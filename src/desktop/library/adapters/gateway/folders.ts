import {
  LibraryErrorCode,
  NessaLibraryError,
  type ArtifactFolder,
  type ArtifactPlace,
  type LibraryApi,
} from "@nessa/client/internal"
import { cloudChangesMs, type Follow } from "../../../cloud/adapters/gateway/follow"
import {
  CloudRefused,
  inRun,
  refusalOf,
  type CloudRefusal,
} from "../../../cloud/model/refusal"
import type { ArtifactSource } from "../../../workspace/application/ports"
import type { FolderSource } from "../../application/ports"
import type { FolderChange, LibraryFolder } from "../../model/library-folders"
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

interface Listed {
  readonly read: number
  readonly folders: readonly LibraryFolder[]
}

export function gatewayFolders(ports: GatewayFoldersPorts): FolderSource {
  const followers = new Set<() => void>()
  const listed = new Map<string, Listed>()
  let reads = 0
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

  const listAt = async (gatewayId: string, read: number): Promise<Listed> => {
    const library = await apiAt(gatewayId)
    const found: ArtifactFolder[] = []
    let cursor: string | undefined
    do {
      const page = await library.folders(cursor === undefined ? {} : { cursor })
      found.push(...page.folders)
      cursor = page.next
    } while (cursor !== undefined)
    const folders = found.map(({ folderId, name, channelId, reach }) => ({
      gatewayId,
      folderId,
      name,
      reach: reach === "group" ? reach : ("own" as const),
      ...(channelId === undefined ? {} : { channelId }),
    }))
    const answer = { read, folders }
    if ((listed.get(gatewayId)?.read ?? 0) < read) listed.set(gatewayId, answer)
    return answer
  }

  const folders = () =>
    answered(async () => {
      const gatewayIds = ports.gatewayIds()
      for (const known of listed.keys())
        if (!gatewayIds.includes(known)) listed.delete(known)
      const read = ++reads
      const answers = await Promise.allSettled(
        gatewayIds.map((gatewayId) => listAt(gatewayId, read)),
      )
      const refused = answers.find((answer) => answer.status === "rejected")
      if (refused && answers.every((answer) => answer.status === "rejected"))
        throw refused.reason
      return gatewayIds.flatMap((gatewayId, at) => {
        const answer = answers[at]
        const held = answer?.status === "fulfilled" ? answer.value : listed.get(gatewayId)
        return held?.folders ?? []
      })
    })

  const lookAgain = () => {
    stopLooking = ports.after(cloudChangesMs, () => {
      lookAgain()
      tellAll()
    })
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
        await library.renameFolder({
          requestId,
          folderId,
          expectedName: change.from,
          name: change.name,
        })
        return
      }
      case "delete": {
        const { gatewayId, folderId } = change.folder
        await (await apiAt(gatewayId)).deleteFolder({ requestId, folderId })
        return
      }
      case "renameArtifact": {
        const { gatewayId, artifactId } = change.artifact
        const library = await apiAt(gatewayId)
        await library.renameArtifact({
          requestId,
          artifactId,
          expectedName: change.from,
          name: change.name,
        })
      }
    }
  }

  return {
    folders,
    change: (requestId, change) =>
      answered(() => carryOut(requestId, change)).finally(tellAll),
    move: (requestId, { artifact: { gatewayId, artifactId }, to, channelId }) =>
      answered(async () => {
        if (to !== null && to.gatewayId !== gatewayId)
          throw new CloudRefused({ kind: "not_allowed" })
        const library = await apiAt(gatewayId)
        const place = placeOf(to ?? (channelId === undefined ? {} : { channelId }))
        const { change } = await library.moveArtifact({ requestId, artifactId, place })
        return change
      }).finally(tellAll),
    make: (requestId, { gatewayId, name, ...home }) =>
      answered(async (): Promise<LibraryRow> => {
        const library = await apiAt(gatewayId)
        const place = placeOf(home)
        const made = await library.createArtifact({ requestId, name, place })
        const { version: first, change } = await ports.newest({
          gatewayId,
          artifactId: made.artifactId,
        })
        const { artifactId, title, version, digest, mimeType, size, recordedAt } = first
        return {
          gatewayId,
          artifactId,
          name: made.name,
          ...(title === undefined ? {} : { title }),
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
  [LibraryErrorCode.ArtifactStorageFull]: {
    kind: "limit_reached",
    limit: "artifact_storage",
  },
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
  const refusal: CloudRefusal =
    cause.refusal === undefined
      ? { kind: cause.isMalformed ? "malformed" : "unanswered" }
      : refusals[cause.refusal]
  return inRun(refusal, cause.runId)
}

async function answered<Answer>(ask: () => Promise<Answer>): Promise<Answer> {
  try {
    return await ask()
  } catch (cause) {
    throw cause instanceof CloudRefused ? cause : new CloudRefused(refusalFrom(cause))
  }
}
