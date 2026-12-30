import type { FileAttachment } from "../../conversation"
import {
  attachFiles,
  closeConversation,
  openConversation,
  openListed,
  removeFile,
  sendDraft,
  setActive,
  wordsKept,
} from "../../conversation/adapters/store/slice"
import type { CommandFailure } from "../../conversation/model"
import { canUseGateway } from "../../session"
import type { AppStore, RootState } from "../../store"
import type { AttachmentResources } from "./attachment-resources"

const KEY = "nessa.ask-chat"
const CONNECT_MS = 30_000
const UPLOAD_MS = 60_000

type Outcome = "sent" | "kept" | "gone"

export interface AskChatPorts {
  readonly store: AppStore
  readonly resources: Pick<AttachmentResources, "add">
  readonly storage: Pick<Storage, "getItem" | "setItem" | "removeItem">
  readonly timers: {
    setTimeout(run: () => void, ms: number): unknown
    clearTimeout(handle: unknown): void
  }
}

const isGone = (failure: CommandFailure | undefined) =>
  failure === "conversation-deleted" || failure === "conversation-not-found"

export function askChat({ store, resources, storage, timers }: AskChatPorts) {
  let tab: string | undefined
  const chat = (id: string) =>
    store.getState().conversation.conversations.find((item) => item.id === id)
  const placed = (id: string, placementId: string) =>
    chat(id)?.draft.find(
      (part): part is FileAttachment =>
        part.type === "file" && part.placementId === placementId,
    )

  function until(holds: (state: RootState) => boolean, ms: number): Promise<boolean> {
    if (holds(store.getState())) return Promise.resolve(true)
    return new Promise((resolve) => {
      const finish = (held: boolean) => {
        stop()
        timers.clearTimeout(timer)
        resolve(held)
      }
      const stop = store.subscribe(() => {
        if (holds(store.getState())) finish(true)
      })
      const timer = timers.setTimeout(() => finish(false), ms)
    })
  }

  function open(): string {
    const saved = storage.getItem(KEY)
    if (tab !== undefined && chat(tab)) store.dispatch(setActive(tab))
    else if (saved)
      store.dispatch(openListed({ serverConversationId: saved, title: null }))
    else {
      const { conversations, activeId } = store.getState().conversation
      const active = conversations.find((item) => item.id === activeId)
      const isBlank = active && !active.serverConversationId && active.draft.length === 0
      if (!isBlank) store.dispatch(openConversation())
    }
    tab = store.getState().conversation.activeId
    return tab
  }

  function forget(id: string, hadDraft: boolean): void {
    storage.removeItem(KEY)
    tab = undefined
    if (chat(id) && !hadDraft) store.dispatch(closeConversation(id))
  }

  function place(id: string, picture: File): string | undefined {
    const before = new Set(
      chat(id)?.draft.flatMap((part) => (part.type === "file" ? [part.placementId] : [])),
    )
    store.dispatch(attachFiles({ files: resources.add([picture]), conversationId: id }))
    return chat(id)?.draft.flatMap((part) =>
      part.type === "file" && !before.has(part.placementId) ? [part.placementId] : [],
    )[0]
  }

  const imagesOf = (id: string) => chat(id)?.remote?.capabilities.imageInput

  async function upload(id: string, placementId: string): Promise<Outcome> {
    await until(() => {
      const file = placed(id, placementId)
      if (!file || file.upload.status === "failed") return true
      const images = imagesOf(id)
      return images === false || (file.upload.status === "stored" && images === true)
    }, UPLOAD_MS)
    const file = placed(id, placementId)
    if (!file) return "gone"
    if (file.upload.status === "failed")
      return file.upload.reason === "conversation-deleted" ? "gone" : "kept"
    if (imagesOf(id) === false) {
      store.dispatch(setActive(id))
      store.dispatch(removeFile(placementId))
      return "sent"
    }
    return file.upload.status === "stored" && imagesOf(id) ? "sent" : "kept"
  }

  async function ask(id: string, words: string, picture: File | null): Promise<Outcome> {
    const placementId = picture ? place(id, picture) : undefined
    const uploaded =
      placementId === undefined
        ? picture
          ? "kept"
          : "sent"
        : await upload(id, placementId)
    if (uploaded === "kept") store.dispatch(wordsKept({ id, words }))
    if (uploaded !== "sent") return uploaded
    const file = placementId === undefined ? undefined : placed(id, placementId)
    const finished = await store.dispatch(
      sendDraft({
        id,
        content: [{ type: "text", text: words }, ...(file ? [file] : [])],
        besideDraft: true,
        connected: canUseGateway(store.getState().session),
      }),
    )
    if (!sendDraft.rejected.match(finished)) return "sent"
    if (finished.payload !== undefined) {
      store.dispatch(wordsKept({ id, words }))
      return "kept"
    }
    return isGone(chat(id)?.failure) ? "gone" : "kept"
  }

  return async (words: string, picture: File | null): Promise<boolean> => {
    await until((state) => canUseGateway(state.session), CONNECT_MS)
    for (let left = 2; left > 0; left -= 1) {
      const id = open()
      const hadDraft = (chat(id)?.draft.length ?? 0) > 0
      const outcome = await ask(id, words, picture)
      if (outcome !== "gone") {
        const serverId = chat(id)?.serverConversationId
        if (serverId) storage.setItem(KEY, serverId)
        return outcome === "sent"
      }
      forget(id, hadDraft)
    }
    store.dispatch(wordsKept({ id: open(), words }))
    return false
  }
}
