import { sendAsk } from "../../conversation"
import { canUseGateway } from "../../session"
import type { AppStore } from "../../store"
import type { Ask } from "../application/send-asks"
import type { AskedPlace } from "./asked-place"
import type { AttachmentResources } from "./attachment-resources"

const KEY = "nessa.ask-chat"
const CONNECT_MS = 30_000

export interface AskChatPorts {
  readonly store: AppStore
  readonly resources: Pick<AttachmentResources, "add">
  readonly storage: Pick<Storage, "getItem" | "setItem">
  readonly digest: (bytes: Blob) => Promise<string>
  readonly isPanelOpen: () => Promise<boolean>
  readonly place: Pick<AskedPlace, "begin" | "over">
  readonly timers: {
    setTimeout(run: () => void, ms: number): unknown
    clearTimeout(handle: unknown): void
  }
}

export function askChat({
  store,
  resources,
  storage,
  digest,
  isPanelOpen,
  place,
  timers,
}: AskChatPorts) {
  let unsaved: string | null = null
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

  function chose(serverId: string): void {
    try {
      storage.setItem(KEY, serverId)
      unsaved = null
    } catch (error) {
      unsaved = serverId
      console.warn("Ask: the chat for asks could not be remembered", error)
    }
  }

  return async (
    ask: Ask,
    picture: File | null,
    handedOver: () => Promise<void>,
  ): Promise<boolean> => {
    await connected()
    const { screen } = ask
    return store
      .dispatch(
        sendAsk({
          serverId: unsaved ?? storage.getItem(KEY),
          words: ask.words,
          picture: picture && {
            bytes: picture,
            digest,
            resources: () => resources.add([picture]),
          },
          screen: screen && {
            ...screen,
            begin: (turn, chat, isPictured) =>
              place.begin(ask.id, turn, {
                app: screen.app,
                near: ask.near,
                chat,
                isPictured,
              }),
            over: place.over,
          },
          isPanelOpen,
          isConnected,
          chose,
          handedOver,
        }),
      )
      .unwrap()
  }
}
