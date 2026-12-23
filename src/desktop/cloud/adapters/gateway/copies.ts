import {
  CopiesErrorCode,
  NessaCopiesError,
  copiesBounds,
  type ArtifactCopyState,
  type CopiesApi,
  type CopyComputer as ComputerWithCopies,
} from "@nessa/client/internal"
import { artifactKindOf } from "../../../workspace/model/artifacts"
import type { CopiesSource } from "../../application/ports"
import { artifactRefKey, type ArtifactRef } from "../../model/artifact-ref"
import type {
  CopiesStanding,
  CopyComputer,
  CopyingState,
  CopyKey,
  CopyRow,
  CopyRows,
  CopyState,
  OpenedCopy,
} from "../../model/copies"
import {
  CloudRefused,
  inRun,
  refusalOf,
  type CloudRefusal,
  type CloudRefusalKind,
} from "../../model/refusal"
import { cloudChangesMs, type Follow } from "./follow"

export interface CopiesClient {
  readonly copies?: CopiesApi
}

export interface GatewayCopiesPorts {
  readonly connected: () => Promise<CopiesClient>
  readonly clientOf: (gatewayId: string) => Promise<CopiesClient>
  readonly changes: readonly Follow[]
  readonly after: (ms: number, run: () => void) => () => void
}

export const askedAgainMs = { moving: 5_000, resting: cloudChangesMs }
type Pace = keyof typeof askedAgainMs

export function gatewayCopies(ports: GatewayCopiesPorts): CopiesSource {
  const followers = new Set<() => void>()
  const listed = new Map<string, CopyRow>()
  let waiting: { readonly pace: Pace; readonly stop: () => void } | undefined
  const tellAll = () => [...followers].forEach((changed) => changed())
  const waitAt = (pace: Pace) => {
    waiting?.stop()
    const stop = ports.after(askedAgainMs[pace], () => {
      waitAt("resting")
      tellAll()
    })
    waiting = { pace, stop }
  }
  const sawMoving = () => {
    if (waiting?.pace === "resting") waitAt("moving")
  }
  const here = () => apiOf(ports.connected)
  const of = (gatewayId: string) => apiOf(() => ports.clientOf(gatewayId))

  const rows = async (computerId: string, after?: string): Promise<CopyRows> =>
    answered(async () => {
      const page = await (
        await here()
      ).list({
        computerId,
        ...(after === undefined ? {} : { cursor: after }),
      })
      const found = page.copies.map(
        ({ artifactId, name, mimeType, size, version, copiedAt }): CopyRow => ({
          computerId,
          artifactId,
          version,
          name,
          kind: artifactKindOf({ mimeType, name }),
          mimeType,
          size,
          copiedAt,
        }),
      )
      found.forEach((row) => listed.set(copyId(row), row))
      return { rows: found, ...(page.next === undefined ? {} : { next: page.next }) }
    })

  const rowOf = async (copy: CopyKey): Promise<CopyRow> => {
    let after: string | undefined
    do {
      const known = listed.get(copyId(copy))
      if (known) return known
      const page = await rows(copy.computerId, after)
      after = page.next
    } while (after !== undefined)
    const last = listed.get(copyId(copy))
    if (last) return last
    throw new CloudRefused({ kind: "gone" })
  }

  return {
    standing: () =>
      answered(async (): Promise<CopiesStanding> => {
        const api = await here()
        const { lastCopiedAt, ...status } = await api.status()
        if (isMoving[status.state]) sawMoving()
        const others = status.state === "off" ? [] : await computersOf(api)
        return {
          ...status,
          ...(lastCopiedAt === undefined ? {} : { copiedAt: lastCopiedAt }),
          computers: others,
        }
      }),
    statesOf: (artifacts) =>
      answered(async () => {
        const found = await Promise.all(
          [...byGateway(artifacts)].map(([gatewayId, own]) =>
            statesAt(gatewayId, own, () => of(gatewayId)),
          ),
        )
        const states = new Map(found.flat())
        if ([...states.values()].includes("waiting")) sawMoving()
        return states
      }),
    rows,
    open: (copy) =>
      answered(async (): Promise<OpenedCopy> => {
        const row = await rowOf(copy)
        const { computerId, artifactId, version } = copy
        const api = await here()
        const bytes = new Uint8Array(row.size)
        for (let offset = 0; offset < row.size;) {
          const { data } = await api.read({ computerId, artifactId, version, offset })
          const piece = Uint8Array.from(atob(data), (each) => each.charCodeAt(0))
          if (piece.length === 0 || offset + piece.length > row.size)
            throw new CloudRefused({ kind: "malformed" })
          bytes.set(piece, offset)
          offset += piece.length
        }
        return { row, bytes }
      }),
    change: (requestId, change) =>
      answered(async () => {
        if (change.kind === "keep_all") {
          await (await here()).set({ requestId, on: change.on })
        } else {
          const { gatewayId, artifactId } = change.artifact
          const api = await of(gatewayId)
          await api.setArtifact({ requestId, artifactId, copy: change.on })
        }
      }).finally(tellAll),
    follow: (changed) => {
      const tell = () => changed()
      followers.add(tell)
      if (!waiting) waitAt("resting")
      const stops = ports.changes.map((follow) => follow(tell))
      return () => {
        stops.forEach((stop) => stop())
        followers.delete(tell)
        if (followers.size > 0) return
        waiting?.stop()
        waiting = undefined
      }
    },
  }
}

async function apiOf(connect: () => Promise<CopiesClient>): Promise<CopiesApi> {
  const { copies } = await connect().catch((cause: unknown) => {
    throw cause instanceof CloudRefused ? cause : new CloudRefused({ kind: "offline" })
  })
  if (!copies) throw new CloudRefused({ kind: "not_available" })
  return copies
}

async function computersOf(api: CopiesApi): Promise<readonly CopyComputer[]> {
  const found: CopyComputer[] = []
  let after: string | undefined
  do {
    const answer = await api.computers(after)
    found.push(...answer.computers.map(anotherComputer))
    after = answer.next
  } while (after !== undefined)
  return found
}

function anotherComputer({
  computerId,
  name,
  copies,
  lastCopiedAt,
}: ComputerWithCopies): CopyComputer {
  return {
    computerId,
    name,
    here: false,
    copies,
    ...(lastCopiedAt === undefined ? {} : { copiedAt: lastCopiedAt }),
  }
}

async function statesAt(
  gatewayId: string,
  artifactIds: readonly string[],
  connect: () => Promise<CopiesApi>,
): Promise<readonly (readonly [string, CopyState])[]> {
  const keyOf = (artifactId: string) => artifactRefKey({ gatewayId, artifactId })
  try {
    const api = await connect()
    const { foundAtOnce } = copiesBounds
    const batches: Promise<{ artifactId: string; state: ArtifactCopyState }[]>[] = []
    for (let from = 0; from < artifactIds.length; from += foundAtOnce) {
      const asked = api.find(artifactIds.slice(from, from + foundAtOnce))
      batches.push(asked.then(({ copies }) => copies))
    }
    const found = (await Promise.all(batches)).flat()
    return found.map(({ artifactId, state }) => [keyOf(artifactId), state] as const)
  } catch (cause) {
    const { kind } = refusalFrom(cause)
    if (kind !== "signed_out" && kind !== "not_available" && !isSomebodyElses(cause))
      throw cause
    return artifactIds.map((artifactId) => [keyOf(artifactId), "off"] as const)
  }
}

function byGateway(artifacts: readonly ArtifactRef[]): Map<string, string[]> {
  const found = new Map<string, string[]>()
  for (const { gatewayId, artifactId } of artifacts) {
    const own = found.get(gatewayId)
    if (own) own.push(artifactId)
    else found.set(gatewayId, [artifactId])
  }
  return found
}

function copyId({ computerId, artifactId, version }: CopyKey): string {
  return `${computerId} ${artifactId} ${version}`
}

const isMoving: Readonly<Record<CopyingState, boolean>> = {
  off: false,
  starting: true,
  copying: true,
  up_to_date: false,
  waiting: true,
  full: false,
  stopping: true,
}

const refusals: Readonly<Record<CopiesErrorCode, CloudRefusalKind>> = {
  [CopiesErrorCode.NotAvailableYet]: "not_available",
  [CopiesErrorCode.InvalidRequest]: "malformed",
  [CopiesErrorCode.VaultLocked]: "locked",
  [CopiesErrorCode.NessaCloudNotConfigured]: "not_available",
  [CopiesErrorCode.NessaCloudNotConnected]: "signed_out",
  [CopiesErrorCode.NessaCloudUpstreamUnavailable]: "unavailable",
  [CopiesErrorCode.AccountKeyMissing]: "locked",
  [CopiesErrorCode.ArtifactNotFound]: "gone",
  [CopiesErrorCode.ComputerNotFound]: "gone",
  [CopiesErrorCode.CopyNotFound]: "gone",
  [CopiesErrorCode.NotCopyable]: "not_available",
  [CopiesErrorCode.RequestConflict]: "changed_since",
  [CopiesErrorCode.CopyUnreadable]: "not_available",
  [CopiesErrorCode.CopiesStorageUnavailable]: "unavailable",
  [CopiesErrorCode.CopiesAuditUnavailable]: "unavailable",
}

function isSomebodyElses(cause: unknown): boolean {
  return cause instanceof NessaCopiesError && cause.code === "forbidden"
}

function kindOf(cause: NessaCopiesError): CloudRefusal {
  if (isSomebodyElses(cause)) return { kind: "not_your_account" }
  if (cause.refusal === undefined)
    return { kind: cause.isMalformed ? "malformed" : "unanswered" }
  return { kind: refusals[cause.refusal] } as CloudRefusal
}

function refusalFrom(cause: unknown): CloudRefusal {
  if (!(cause instanceof NessaCopiesError)) return refusalOf(cause)
  return inRun(kindOf(cause), cause.runId)
}

async function answered<Answer>(ask: () => Promise<Answer>): Promise<Answer> {
  try {
    return await ask()
  } catch (cause) {
    throw cause instanceof CloudRefused ? cause : new CloudRefused(refusalFrom(cause))
  }
}
