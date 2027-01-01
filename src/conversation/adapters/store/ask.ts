import { createAsyncThunk } from "@reduxjs/toolkit"

import type { SessionScreen } from "@nessa/client/internal"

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
  showError,
  wordsKept,
  type ThunkConfig,
} from "./slice"

export interface AskPicture {
  readonly bytes: Blob
  digest(bytes: Blob): Promise<string>
  resources(): AttachmentResource[]
}

export interface AskScreen {
  readonly app: string
  readonly shown?: SessionScreen["shown"]
  begin(
    turn: string,
    serverId: string,
    isPictured: boolean,
  ): Promise<Pick<SessionScreen, "missed">>
  over(turn: string): Promise<void>
}

export interface SendAskArg {
  readonly serverId: string | null
  readonly words: string
  readonly picture: AskPicture | null
  readonly screen: AskScreen | null
  isPanelOpen(): Promise<boolean>
  isConnected(): boolean
  chose(serverId: string): void
  handedOver(): Promise<void>
}

const READS = 3

const isGone = (error: unknown) =>
  error instanceof SubmissionRefusedError &&
  (error.reason === "conversation-deleted" || error.reason === "conversation-not-found")

export const sendAsk = createAsyncThunk<boolean, SendAskArg, ThunkConfig>(
  "conversation/sendAsk",
  async (ask, { dispatch, getState, extra, signal }) => {
    const tabs = () => getState().conversation
    const chat = (id: string) => tabs().conversations.find((item) => item.id === id)
    const files = (id: string) =>
      chat(id)?.draft.filter((part) => part.type === "file").length
    const takesPictures = (id: string) => chat(id)?.remote?.capabilities.imageInput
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
        const before = files(id)
        try {
          dispatch(attachFiles({ files: ask.picture.resources(), conversationId: id }))
        } catch (error) {
          console.warn("Ask: the picture could not be kept", error)
        }
        if (files(id) === before)
          dispatch(
            showError({
              id,
              message:
                "This message can’t hold another file, so the picture of your screen was left out.",
            }),
          )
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
      const isPanelOpen = await ask.isPanelOpen()
      const id = open()
      if (!isPanelOpen) activate(id)
      if (ask.picture) {
        for (let read = 0; read < READS && takesPictures(id) === undefined; read += 1)
          await dispatch(refollowConversation(id))
        const { bytes, digest } = ask.picture
        if (takesPictures(id) !== false) {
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
    const sent = { isRefused: false }
    const { screen } = ask
    const missed = await screen?.begin(executionId, serverId, image.length > 0)
    await ask.handedOver()
    const finished = await dispatch(
      sendDraft({
        id,
        content: [{ type: "text", text: ask.words }, ...image],
        besideDraft: true,
        leavesAsks: true,
        neverWaits: true,
        executionId,
        ...(screen
          ? {
              screen: {
                app: screen.app,
                reach: "all",
                ...(screen.shown ? { shown: screen.shown } : {}),
                ...missed,
              },
            }
          : {}),
        refused: () => void (sent.isRefused = true),
        connected: ask.isConnected(),
      }),
    )
    if (!sendDraft.rejected.match(finished)) return true
    const turn = chat(id)?.turns.find(
      (turn) => turn.from === "user" && turn.turnId === executionId,
    )
    const isUncertain = turn?.from === "user" && turn.receipt === "unknown"
    if (screen && !isUncertain) await screen.over(executionId)
    if (finished.payload !== undefined) return keep()
    if (!sent.isRefused || (turn?.from === "user" && turn.restored)) {
      activate(open())
      return false
    }
    if (turn) dispatch(failedTurnDiscarded({ id, turnId: turn.id }))
    return keep()
  },
)

export const isQuestionGone = (refused: unknown): boolean =>
  (refused as { kind?: string } | undefined)?.kind === "question-changed"

export interface AnswerAskArg {
  readonly serverId: string
  readonly askId: string
  readonly label: string
  readonly executionId: string
  readonly screen: SessionScreen | null
  readonly connected: boolean
}

export interface ReplyArg {
  readonly serverId: string
  readonly text: string
  readonly executionId: string
  readonly screen: SessionScreen | null
  readonly connected: boolean
}

type FromCard = "sent" | "gone" | "refused" | "unsure"

export const answerAsk = createAsyncThunk<FromCard, AnswerAskArg, ThunkConfig>(
  "conversation/answerAsk",
  ({ askId, label, ...to }, { dispatch }) =>
    dispatch(sendFromCard({ ...to, text: label, asks: { answersAsk: askId } })).unwrap(),
)

export const sendReply = createAsyncThunk<FromCard, ReplyArg, ThunkConfig>(
  "conversation/sendReply",
  (reply, { dispatch }) =>
    dispatch(sendFromCard({ ...reply, asks: { leavesAsks: true } })).unwrap(),
)

const sendFromCard = createAsyncThunk<
  FromCard,
  ReplyArg & {
    readonly asks: { readonly answersAsk: string } | { readonly leavesAsks: true }
  },
  ThunkConfig
>("conversation/sendFromCard", async (words, { dispatch, getState }) => {
  const { serverId, text, asks, executionId, screen, connected } = words
  const holding = () =>
    getState().conversation.conversations.find(
      (item) => item.serverConversationId === serverId,
    )
  const isOpenedHere = !holding()
  if (isOpenedHere) dispatch(openAsked({ serverConversationId: serverId, title: null }))
  const id = holding()?.id
  if (id === undefined) return "refused"
  const sent = { isRefused: false }
  const finished = await dispatch(
    sendDraft({
      id,
      content: [{ type: "text", text }],
      besideDraft: true,
      ...asks,
      neverWaits: true,
      executionId,
      ...(screen ? { screen } : {}),
      refused: () => void (sent.isRefused = true),
      connected,
    }),
  )
  if (!sendDraft.rejected.match(finished)) return "sent"
  if (finished.payload === undefined && !sent.isRefused) return "unsure"
  const turn = holding()?.turns.find(
    (turn) => turn.from === "user" && turn.turnId === executionId,
  )
  if (turn) dispatch(failedTurnDiscarded({ id, turnId: turn.id, withDraft: true }))
  const failure = turn?.from === "user" ? turn.failure : undefined
  const isChatGone =
    failure === "conversation-deleted" || failure === "conversation-not-found"
  if (isChatGone && isOpenedHere) dispatch(closeConversation(id))
  return isChatGone || isQuestionGone(finished.payload) ? "gone" : "refused"
})
