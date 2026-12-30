import { createAsyncThunk } from "@reduxjs/toolkit"

import { SubmissionRefusedError } from "../../application/ports"
import type { AttachmentResource, MessagePart } from "../../model"
import {
  attachFiles,
  bindConversation,
  closeConversation,
  failedTurnDiscarded,
  openAsked,
  openConversation,
  refollowConversation,
  sendDraft,
  setActive,
  wordsKept,
  type ThunkConfig,
} from "./slice"

export interface AskPicture {
  readonly bytes: Blob
  digest(bytes: Blob): Promise<string>
  resources(): AttachmentResource[]
}

export interface SendAskArg {
  readonly serverId: string | null
  readonly words: string
  readonly picture: AskPicture | null
  readonly isShown: boolean
  isConnected(): boolean
  chose(serverId: string): void
  handedOver(): Promise<void>
}

const isGone = (error: unknown) =>
  error instanceof SubmissionRefusedError &&
  (error.reason === "conversation-deleted" || error.reason === "conversation-not-found")

export const sendAsk = createAsyncThunk<boolean, SendAskArg, ThunkConfig>(
  "conversation/sendAsk",
  async (ask, { dispatch, getState, extra, signal }) => {
    const tabs = () => getState().conversation
    const chat = (id: string) => tabs().conversations.find((item) => item.id === id)
    const holding = (serverId: string) =>
      tabs().conversations.find((item) => item.serverConversationId === serverId)
    let serverId = ask.serverId ?? crypto.randomUUID()
    let isMade = ask.serverId !== null

    const activate = (id: string) => {
      const { activeId } = tabs()
      dispatch(setActive(id))
      const left = chat(activeId)
      if (
        activeId !== id &&
        left &&
        !left.serverConversationId &&
        left.draft.length === 0 &&
        left.turns.length === 0
      )
        dispatch(closeConversation(activeId))
    }

    const open = (): string => {
      if (isMade) dispatch(openAsked({ serverConversationId: serverId, title: null }))
      else if (!holding(serverId)) {
        const { activeId } = tabs()
        dispatch(openConversation())
        dispatch(bindConversation({ id: tabs().activeId, serverId }))
        dispatch(setActive(activeId))
      }
      const id = holding(serverId)?.id
      if (id === undefined) throw new Error("The chat for asks did not open.")
      return id
    }

    const keep = async (): Promise<boolean> => {
      const id = open()
      ask.chose(serverId)
      activate(id)
      dispatch(wordsKept({ id, words: ask.words }))
      if (ask.picture) {
        try {
          dispatch(attachFiles({ files: ask.picture.resources(), conversationId: id }))
        } catch (error) {
          console.warn("Ask: the picture could not be kept", error)
        }
      }
      await ask.handedOver()
      return false
    }

    const make = async () => {
      const made = await extra.conversation.create(serverId, holding(serverId)?.selection)
      if (made.sessionId !== serverId)
        throw new Error("Gateway returned a different conversation identity.")
    }

    if (!ask.isConnected()) return keep()
    let image: MessagePart[] = []
    try {
      await make().catch(async (error: unknown) => {
        if (!isGone(error)) throw error
        const deleted = holding(serverId)
        if (deleted?.draft.length === 0) dispatch(closeConversation(deleted.id))
        isMade = false
        serverId = crypto.randomUUID()
        await make()
      })
      isMade = true
      ask.chose(serverId)
      const id = open()
      if (ask.isShown) activate(id)
      if (ask.picture) {
        await dispatch(refollowConversation(id))
        const { bytes, digest } = ask.picture
        if (chat(id)?.remote?.capabilities.imageInput !== false) {
          const file = {
            digest: await digest(bytes),
            mediaType: bytes.type,
            size: bytes.size,
          }
          const stored = await extra.conversation.stageAttachment(
            serverId,
            file,
            bytes,
            signal,
          )
          image = [{ type: "image-reference", ...stored }]
        }
      }
    } catch (error) {
      console.warn("Ask: the chat for asks did not take it", error)
      return keep()
    }

    const id = open()
    const executionId = crypto.randomUUID()
    await ask.handedOver()
    const finished = await dispatch(
      sendDraft({
        id,
        content: [{ type: "text", text: ask.words }, ...image],
        besideDraft: true,
        leavesAsks: true,
        executionId,
        connected: ask.isConnected(),
      }),
    )
    if (!sendDraft.rejected.match(finished)) return true
    if (finished.payload !== undefined) return keep()
    const failed = chat(id)?.turns.find(
      (turn) => turn.from === "user" && turn.turnId === executionId,
    )
    if (failed?.from !== "user" || failed.receipt !== "failed" || failed.restored) {
      activate(id)
      return false
    }
    dispatch(failedTurnDiscarded({ id, turnId: failed.id }))
    return keep()
  },
)
