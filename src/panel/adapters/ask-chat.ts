import { sendAsk } from "../../conversation"
import { canUseGateway } from "../../session"
import type { AppStore } from "../../store"
import type { Ask } from "../application/send-asks"
import type { AttachmentResources } from "./attachment-resources"

const KEY = "nessa.ask-chat"
const CONNECT_MS = 30_000

export interface AskChatPorts {
  readonly store: AppStore
  readonly resources: Pick<AttachmentResources, "add">
  readonly storage: Pick<Storage, "getItem" | "setItem">
  readonly digest: (bytes: Blob) => Promise<string>
  readonly timers: {
    setTimeout(run: () => void, ms: number): unknown
    clearTimeout(handle: unknown): void
  }
}

export function askChat({ store, resources, storage, digest, timers }: AskChatPorts) {
  const isConnected = () => canUseGateway(store.getState().session)

  function connected(): Promise<void> {
    if (isConnected()) return Promise.resolve()
    return new Promise((resolve) => {
      const finish = () => {
        stop()
        timers.clearTimeout(timer)
        resolve()
      }
      const stop = store.subscribe(() => {
        if (isConnected()) finish()
      })
      const timer = timers.setTimeout(finish, CONNECT_MS)
    })
  }

  return async (
    ask: Ask,
    picture: File | null,
    handedOver: () => Promise<void>,
  ): Promise<boolean> => {
    await connected()
    const { serverId, isSent } = await store
      .dispatch(
        sendAsk({
          serverId: storage.getItem(KEY),
          words: ask.words,
          picture: picture && {
            bytes: picture,
            digest,
            resources: () => resources.add([picture]),
          },
          isShown: !ask.isPanelOpen,
          isConnected,
          handedOver,
        }),
      )
      .unwrap()
    storage.setItem(KEY, serverId)
    return isSent
  }
}
