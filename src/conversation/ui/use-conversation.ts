import { useEffect, useState } from "react"
import {
  type ApprovalMode,
  type ConversationSelection,
  type AttachmentResource,
  type MessageContent,
} from "../model"
import type { AnswerOutcome } from "../model/access-approval"
import type { UploadChange, UploadedFile } from "../application/ports"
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
  controlConversation,
  raiseAccess,
  setUsageLimitAutoContinue,
  stopGenerating,
  followConversation,
  unfollowConversation,
  type PermissionAnswer,
} from "../adapters/store/slice"
import { commandErrorCleared } from "../adapters/store/history"
import { useConversationDispatch, useConversationSelector } from "../adapters/store/hooks"
import { canUseGateway } from "../../session"
import type { RosterTarget } from "../application/queries/roster"

export function useConversation() {
  const [deliveryMode, setDeliveryMode] = useState<"queue" | "steer">("queue")
  const dispatch = useConversationDispatch()
  const tabs = useConversationSelector((state) => state.conversation)
  const gatewayAvailable = useConversationSelector((state) =>
    canUseGateway(state.session),
  )
  const conversations = tabs.conversations
  const active = activeConversation(tabs)
  useEffect(() => {
    if (!active.serverReady || !gatewayAvailable) return
    void dispatch(followConversation(active.id))
    return () => {
      void dispatch(unfollowConversation(active.id))
    }
  }, [dispatch, active.id, active.serverReady, gatewayAvailable])

  return {
    setApprovalMode: (id: string, mode: ApprovalMode) =>
      dispatch(controlConversation({ id, control: { kind: "setApprovalMode", mode } })),
    raiseAccess: (mode: ApprovalMode): Promise<"taken" | "changing" | "refused"> =>
      dispatch(raiseAccess({ id: active.id, mode })).unwrap(),
    setUsageLimitAutoContinue: (enabled: boolean) =>
      dispatch(setUsageLimitAutoContinue(enabled)).unwrap(),
    setSelection: (id: string, selection: ConversationSelection) =>
      dispatch(setSelection({ id, selection })),
    rename: (id: string, title: string) => dispatch(renameConversation({ id, title })),
    deliveryMode,
    setDeliveryMode,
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
    submit: async (
      content: MessageContent,
      turnDown: readonly PermissionAnswer[] = [],
    ): Promise<boolean> => {
      const finished = await dispatch(
        sendDraft({
          content,
          id: active.id,
          connected: gatewayAvailable,
          steering:
            turnDown.length > 0
              ? active.remote?.capabilities.steer === true
              : deliveryMode === "steer" && active.phase !== "idle",
          turnDown,
        }),
      )
      if (!sendDraft.rejected.match(finished)) return true
      return finished.payload === undefined
    },
    sayBesideDraft: (content: MessageContent) =>
      void dispatch(
        sendDraft({
          content,
          besideDraft: true,
          id: active.id,
          connected: gatewayAvailable,
          steering: deliveryMode === "steer" && active.phase !== "idle",
        }),
      ),
    answer: async (askId: string, content: MessageContent): Promise<AnswerOutcome> => {
      const finished = await dispatch(
        sendDraft({
          content,
          besideDraft: true,
          answersAsk: askId,
          id: active.id,
          connected: gatewayAvailable,
          steering: deliveryMode === "steer" && active.phase !== "idle",
        }),
      )
      if (!sendDraft.rejected.match(finished)) return "sent"
      const refused = finished.payload as { kind?: string } | undefined
      return refused?.kind === "question-changed" ? "gone" : "failed"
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
    closeConversation: (id: string) => {
      void dispatch(closeTab(id))
    },
    setDraft: (draft: MessageContent) => dispatch(setDraft({ draft })),
    stopGenerating: () => dispatch(stopGenerating()),
  }
}
