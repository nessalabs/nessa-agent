import {
  docPieceBytes,
  fromBase64,
  toBase64,
  type ClientGroups,
  type ConnectionState,
  type DocsKeepResult,
  type DocsListener,
} from "@nessa/client/internal"
import { joinBytes } from "../../model/delivery"
import type { DocsConnection } from "./doc-link"

const readsAtOnce = 4

export interface JoinedDoc {
  readonly liveId: string
  readonly writer: number
  readonly canWrite: boolean
  readonly head: number
  readonly parts: number
}

export interface GatewayDocs {
  personKey(): Promise<Uint8Array>
  keep(artifactId: string, numbers: number): Promise<DocsKeepResult>
  join(artifactId: string, have?: Uint8Array): Promise<JoinedDoc>
  state(joined: JoinedDoc): Promise<Uint8Array>
  change(liveId: string, update: Uint8Array): Promise<number | undefined>
  presence(liveId: string, at: Uint8Array | null): Promise<void>
  saveVersion(liveId: string): Promise<number>
  leave(liveId: string): Promise<void>
  follow(listener: DocsListener): () => void
}

export interface DocClient extends Pick<ClientGroups, "cloud"> {
  readonly docs: Pick<GatewayDocs, "follow">
  readonly connectionState: ConnectionState
  onConnectionStateChange(handler: (state: ConnectionState) => void): () => void
}

export function gatewayDocs({
  cloud,
  docs,
}: Pick<DocClient, "cloud" | "docs">): GatewayDocs {
  return {
    keep: (artifactId, numbers) => cloud.keepDoc({ artifactId, numbers }),
    personKey: async () => fromBase64((await cloud.getDocPersonKey()).key),
    join: async (artifactId, have) => {
      const known = have !== undefined && have.length <= docPieceBytes
      const { liveId, writerId, canWrite, head, parts } = await cloud.joinDoc({
        artifactId,
        ...(known ? { have: toBase64(have) } : {}),
      })
      return { liveId, writer: writerId, canWrite, head, parts }
    },
    state: async ({ liveId, parts }) => {
      const read: Uint8Array[] = []
      let next = 0
      const reader = async () => {
        while (next < parts) {
          const part = next++
          const { data } = await cloud.getDocPart({ liveId, part })
          read[part] = fromBase64(data)
        }
      }
      try {
        await Promise.all(Array.from({ length: readsAtOnce }, reader))
      } catch (cause) {
        next = parts
        throw cause
      }
      return joinBytes(read)
    },
    change: async (liveId, update) => {
      const pieces = Math.max(1, Math.ceil(update.length / docPieceBytes))
      let seq: number | undefined
      for (let piece = 0; piece < pieces; piece += 1) {
        const from = piece * docPieceBytes
        const answer = await cloud.changeDoc({
          liveId,
          data: toBase64(update.subarray(from, from + docPieceBytes)),
          piece,
          ...(piece + 1 < pieces ? { more: true } : {}),
        })
        seq = answer.seq
      }
      return seq
    },
    presence: async (liveId, at) => {
      await cloud.setDocPresence({ liveId, data: toBase64(at ?? new Uint8Array()) })
    },
    saveVersion: (liveId) => saveDocVersion(cloud, liveId),
    leave: async (liveId) => {
      await cloud.leaveDoc({ liveId })
    },
    follow: (listener) => docs.follow(listener),
  }
}

export async function saveDocVersion(
  cloud: Pick<DocClient["cloud"], "saveDocVersion">,
  liveId: string,
): Promise<number> {
  return (await cloud.saveDocVersion({ liveId })).version
}

export function docsConnection(client: DocClient): DocsConnection {
  return {
    docs: gatewayDocs(client),
    get connectionState() {
      return client.connectionState
    },
    onConnectionStateChange: (handler) => client.onConnectionStateChange(handler),
  }
}
