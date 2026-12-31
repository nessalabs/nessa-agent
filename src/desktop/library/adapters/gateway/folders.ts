import {
  LibraryErrorCode,
  failedRun,
  refusalAmong,
  refusalCode,
  type ArtifactFolder,
  type ArtifactPlace,
  type ClientGroups,
} from "@nessa/client/internal"
import { cloudChangesMs, type Follow } from "../../../cloud/adapters/gateway/follow"
import { notAnswered } from "../../../cloud/adapters/gateway/not-answered"
import { CloudRefused, inRun, type CloudRefusal } from "../../../cloud/model/refusal"
import type { ArtifactSource } from "../../../workspace/application/ports"
import type { FolderSource } from "../../application/ports"
import type { FolderChange, LibraryFolder } from "../../model/library-folders"
import type { LibraryRow } from "../../model/library-row"

export type LibraryCalls = Pick<ClientGroups, "artifacts">

export interface GatewayFoldersPorts {
  readonly gatewayIds: () => readonly string[]
  readonly clientOf: (gatewayId: string) => Promise<LibraryCalls>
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
    const calls = await ports.clientOf(gatewayId).catch((cause: unknown) => {
      throw cause instanceof CloudRefused ? cause : new CloudRefused({ kind: "offline" })
    })
    return calls.artifacts
  }

  const listAt = async (gatewayId: string, read: number): Promise<Listed> => {
    const library = await apiAt(gatewayId)
    const found: ArtifactFolder[] = []
    let cursor: string | undefined
    do {
      const page = await library.listFolders(
        cursor === undefined ? {} : { after: cursor },
      )
      found.push(...page.items)
      cursor = page.next
    } while (cursor !== undefined)
    const folders = found.map(({ folderId, name, projectId: channelId, reach }) => ({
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
        const place = placeOf({ projectId: change.channelId })
        await library.createFolder({ name: change.name, place }, { requestId })
        return
      }
      case "rename": {
        const { gatewayId, folderId } = change.folder
        const library = await apiAt(gatewayId)
        await library.renameFolder(
          { folderId, ifName: change.from, name: change.name },
          { requestId },
        )
        return
      }
      case "delete": {
        const { gatewayId, folderId } = change.folder
        await (await apiAt(gatewayId)).deleteFolder({ folderId }, { requestId })
        return
      }
      case "renameArtifact": {
        const { gatewayId, artifactId } = change.artifact
        const library = await apiAt(gatewayId)
        await library.rename(
          { artifactId, ifName: change.from, name: change.name },
          { requestId },
        )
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
        const place = placeOf(
          to ?? (channelId === undefined ? {} : { projectId: channelId }),
        )
        const { revision: change } = await library.move(
          { artifactId, place },
          { requestId },
        )
        return change
      }).finally(tellAll),
    make: (requestId, { gatewayId, name, ...home }) =>
      answered(async (): Promise<LibraryRow> => {
        const library = await apiAt(gatewayId)
        const place = placeOf({ folderId: home.folderId, projectId: home.channelId })
        const made = await library.createBlank({ name, place }, { requestId })
        const { version: first, change } = await ports.newest({
          gatewayId,
          artifactId: made.artifactId,
        })
        const {
          artifactId,
          title,
          version,
          digest,
          mediaType: mimeType,
          size,
          recordedAt,
        } = first
        return {
          gatewayId,
          artifactId,
          name: made.name,
          ...(title === undefined ? {} : { title }),
          mediaType: mimeType,
          kind: "document",
          size,
          version,
          digest,
          recordedAtMs: recordedAt,
          publisher: "person",
          reach: "own",
          revision: change,
          ...(made.place.folderId === undefined ? {} : { folderId: made.place.folderId }),
          ...(made.place.projectId === undefined
            ? {}
            : { channelId: made.place.projectId }),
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

function placeOf({ folderId, projectId: channelId }: ArtifactPlace): ArtifactPlace {
  if (folderId !== undefined) return { folderId }
  return channelId === undefined ? {} : { projectId: channelId }
}

const libraryRefusal = refusalAmong(LibraryErrorCode)

const refusals: Readonly<Record<LibraryErrorCode, CloudRefusal>> = {
  [LibraryErrorCode.InvalidRequest]: { kind: "not_allowed" },
  [LibraryErrorCode.ArtifactNotFound]: { kind: "gone" },
  [LibraryErrorCode.FolderNotFound]: { kind: "gone" },
  [LibraryErrorCode.ProjectNotFound]: { kind: "gone" },
  [LibraryErrorCode.SessionNotFound]: { kind: "gone" },
  [LibraryErrorCode.RevisionMoved]: { kind: "changed_since" },
  [LibraryErrorCode.FolderCycle]: { kind: "not_allowed" },
  [LibraryErrorCode.DifferentOwner]: { kind: "not_allowed" },
  [LibraryErrorCode.TypeChanged]: { kind: "not_allowed" },
  [LibraryErrorCode.LibraryLimitReached]: { kind: "limit_reached", limit: "library" },
  [LibraryErrorCode.ArtifactStorageFull]: {
    kind: "limit_reached",
    limit: "artifact_storage",
  },
  [LibraryErrorCode.LinkLimitReached]: { kind: "limit_reached", limit: "library" },
  [LibraryErrorCode.KeptPageLimitReached]: { kind: "limit_reached", limit: "library" },
  [LibraryErrorCode.RequestReused]: { kind: "not_allowed" },
  [LibraryErrorCode.Unavailable]: { kind: "unavailable" },
}

const beforeTheLibrary: ReadonlyMap<string | undefined, CloudRefusal> = new Map([
  ["not_allowed", { kind: "not_allowed" }],
  ["not_supported", { kind: "not_available" }],
  ["busy", { kind: "unavailable" }],
])

function refusalFrom(cause: unknown): CloudRefusal {
  if (cause instanceof CloudRefused) return cause.refusal
  const code = libraryRefusal(cause)
  const refusal =
    code === undefined
      ? (beforeTheLibrary.get(refusalCode(cause)) ?? notAnswered(cause))
      : refusals[code]
  return inRun(refusal, failedRun(cause))
}

async function answered<Answer>(ask: () => Promise<Answer>): Promise<Answer> {
  try {
    return await ask()
  } catch (cause) {
    throw cause instanceof CloudRefused ? cause : new CloudRefused(refusalFrom(cause))
  }
}
