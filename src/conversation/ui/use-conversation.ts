import { useEffect } from "react"
import type { AskedDecision } from "../model/message-answer"
import {
  joinsRunningAnswer,
  isSaid,
  type ApprovalMode,
  type ConversationSelection,
  type AttachmentResource,
  type MessageContent,
} from "../model"
import type { AnswerOutcome } from "../model/access-approval"
import type { UploadChange, UploadedFile } from "../application/ports"
import { readyToSendAside } from "../application/queries/ready-aside"
import { heldAccessDue } from "../application/queries/access-pick"
import { waitingMessageDue } from "../application/queries/model-pick"
import { useFollowedChats } from "./use-followed-chats"
import { activeConversation } from "../application/queries/active-conversation"
import {
  renameConversation,
  attachFiles,
  removeFile,
  stageAttachment,
  takeUploadStep,
  closeTab,
  openConversation,
  chooseModel,
  openListed,
  sendDraft,
  setActive,
  moveActive,
  setDraft,
  setSelection,
  raiseAccess,
  pickAccess,
  applyHeldAccess,
  setUsageLimitAutoContinue,
  stopGenerating,
  sendAside,
  sendReadyAside,
  sendWaiting,
  waitingTakenBack,
  sayBesideDraft,
  quoteCommented,
  quoteRemoved,
} from "../adapters/store/slice"
import { isQuestionGone } from "../adapters/store/ask"
import { commandErrorCleared } from "../adapters/store/history"
import { useConversationDispatch, useConversationSelector } from "../adapters/store/hooks"
import { canUseGateway } from "../../session"
import type { RosterTarget } from "../application/queries/roster"

export function useConversation() {
  const dispatch = useConversationDispatch()
  const tabs = useConversationSelector((state) => state.conversation)
  const gatewayAvailable = useConversationSelector((state) =>
    canUseGateway(state.session),
  )
  const conversations = tabs.conversations
  const active = activeConversation(tabs)
  useFollowedChats(conversations, active.id, gatewayAvailable)
  useEffect(() => {
    if (!gatewayAvailable) return
    for (const item of conversations)
      if (readyToSendAside(item))
        void dispatch(sendReadyAside({ id: item.id, connected: true }))
  }, [dispatch, conversations, gatewayAvailable])
  useEffect(() => {
    if (!gatewayAvailable) return
    for (const item of conversations)
      if (heldAccessDue(item)) void dispatch(applyHeldAccess(item.id))
  }, [dispatch, conversations, gatewayAvailable])
  useEffect(() => {
    if (!gatewayAvailable) return
    for (const item of conversations)
      if (waitingMessageDue(item)) void dispatch(sendWaiting({ id: item.id }))
  }, [dispatch, conversations, gatewayAvailable])
  const steering =
    active.remote?.capabilities.steer === true &&
    active.remote.queueComplete &&
    joinsRunningAnswer({
      running: active.remote.running,
      waiting: active.remote.pending.filter(isSaid).length,
    })

  return {
    setApprovalMode: (id: string, mode: ApprovalMode) =>
      dispatch(pickAccess({ id, mode })),
    raiseAccess: (mode: ApprovalMode): Promise<"taken" | "changing" | "refused"> =>
      dispatch(raiseAccess({ id: active.id, mode })).unwrap(),
    setUsageLimitAutoContinue: (enabled: boolean) =>
      dispatch(setUsageLimitAutoContinue(enabled)).unwrap(),
    setSelection: (id: string, selection: ConversationSelection) =>
      dispatch(setSelection({ id, selection })),
    rename: (id: string, title: string) => dispatch(renameConversation({ id, title })),
    attachFiles: (files: AttachmentResource[], conversationId: string) =>
      dispatch(attachFiles({ files, conversationId })),
    removeFile: (id: string) => dispatch(removeFile(id)),
    changeUpload: (change: UploadChange): boolean => dispatch(takeUploadStep(change)),
    stageAttachment: async (
      input: {
        conversationId: string
        placementId: string
        file: UploadedFile
        bytes: Blob
      },
      signal: AbortSignal,
    ): Promise<void> => {
      const staging = dispatch(
        stageAttachment({
          id: input.conversationId,
          placementId: input.placementId,
          file: input.file,
          bytes: input.bytes,
        }),
      )
      const stop = () => staging.abort()
      if (signal.aborted) stop()
      signal.addEventListener("abort", stop, { once: true })
      try {
        await staging
      } finally {
        signal.removeEventListener("abort", stop)
      }
    },
    conversations,
    active,
    gatewayAvailable,
    moveActive: (direction: -1 | 1) => dispatch(moveActive(direction)),
    setActive: (id: string) => dispatch(setActive(id)),
    submit: async (content: MessageContent, asked?: AskedDecision): Promise<boolean> => {
      const finished = await dispatch(
        sendDraft({
          content,
          asked,
          id: active.id,
          connected: gatewayAvailable,
          steering,
        }),
      )
      if (!sendDraft.rejected.match(finished)) return true
      return finished.payload === undefined
    },
    sendAside: (content: MessageContent, selection?: ConversationSelection): boolean =>
      dispatch(
        sendAside({ id: active.id, content, connected: gatewayAvailable, selection }),
      ),
    sayBesideDraft: (content: MessageContent, asked?: AskedDecision): boolean =>
      dispatch(
        sayBesideDraft({
          id: active.id,
          content,
          connected: gatewayAvailable,
          steering,
          asked,
        }),
      ),
    answer: async (
      askId: string,
      content: MessageContent,
      asked?: AskedDecision,
    ): Promise<AnswerOutcome> => {
      const finished = await dispatch(
        sendDraft({
          content,
          besideDraft: true,
          answersAsk: askId,
          asked,
          id: active.id,
          connected: gatewayAvailable,
          steering,
        }),
      )
      if (!sendDraft.rejected.match(finished)) return "sent"
      return isQuestionGone(finished.payload) ? "gone" : "failed"
    },
    forgetListNotices: () => dispatch(commandErrorCleared()),
    openRow: (target: RosterTarget) => {
      if ("tabId" in target) dispatch(setActive(target.tabId))
      else dispatch(openListed(target))
    },
    openConversation: () => {
      dispatch(openConversation())
    },
    chooseModel: (agent: string, model: string) => {
      const selection: ConversationSelection = { agent, model, approvalMode: "ask" }
      dispatch(chooseModel(selection))
    },
    takeBack: (id: string, turnId: string) => dispatch(waitingTakenBack({ id, turnId })),
    closeConversation: (id: string) => {
      void dispatch(closeTab(id))
    },
    setDraft: (draft: MessageContent) => dispatch(setDraft({ draft })),
    commentOnQuote: (id: string, quoteId: string, comment: string) =>
      dispatch(quoteCommented({ id, quoteId, comment })),
    removeQuote: (id: string, quoteId: string) => dispatch(quoteRemoved({ id, quoteId })),
    stopGenerating: () => dispatch(stopGenerating()),
  }
}
