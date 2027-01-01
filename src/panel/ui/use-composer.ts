import * as React from "react"
import type {
  ChatComposerContent,
  ChatComposerChip,
  ChatComposerEditorHandle,
} from "@nessa-ui/react/chat-composer-editor"
import {
  fromEditor,
  pastedTextLabel,
  type ConversationSelection,
  type MessageContent,
  type useConversation,
} from "../../conversation"
import { matchesAccelerator } from "../../host"
import type { PillComposerExpansionReason } from "@nessa-ui/react/pill-composer"
import { takesExpansion } from "../application/composer-expansion"

const SEND_ASIDE = "CmdOrCtrl+Enter"

export function useComposer(
  chat: ReturnType<typeof useConversation>,
  declinesPendingAttachment: (conversationId: string) => boolean,
  onDraftSent: (conversationId: string) => void,
  asideSelection: ConversationSelection | undefined,
  answersQuestion: (
    content: MessageContent,
    taken: () => void,
  ) => "taken" | "held" | "message",
) {
  const composerRef = React.useRef<ChatComposerEditorHandle>(null)
  const setComposerRef = React.useCallback((editor: ChatComposerEditorHandle | null) => {
    composerRef.current = editor
    editor?.focus()
  }, [])
  const focusComposer = React.useCallback(() => composerRef.current?.focus(), [])
  const [viewedPaste, setViewedPaste] = React.useState<{
    conversationId: string
    text: string
  } | null>(null)
  const closePaste = React.useCallback(() => setViewedPaste(null), [])
  const openPaste = React.useCallback(
    (text: string) => setViewedPaste({ conversationId: chat.active.id, text }),
    [chat.active.id],
  )
  const [expanded, setExpanded] = React.useState(false)

  const awaitingDraft = React.useRef<{ conversationId: string } | undefined>(undefined)
  React.useEffect(() => setExpanded(false), [chat.active.id])

  function written() {
    const editor = composerRef.current?.getContent()
    return editor
      ? fromEditor(editor)
      : chat.active.draft.filter(
          (part) => part.type === "text" || part.type === "pasted-text",
        )
  }

  function sendAside() {
    const from = chat.active.id
    if (declinesPendingAttachment(from)) return
    if (!chat.sendAside(written(), asideSelection)) return
    onDraftSent(from)
    setExpanded(false)
  }

  function submit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const content = written()
    if (declinesPendingAttachment(chat.active.id)) return
    const beside = chat.active.draft.filter(
      (part) => part.type !== "text" && part.type !== "pasted-text",
    )
    const answered = answersQuestion([...content, ...beside], () =>
      composerRef.current?.clear(),
    )
    if (answered !== "message") return
    const sending = chat.active.id
    const observation = { conversationId: sending }
    awaitingDraft.current = observation
    void chat.submit(content).then((taken) => {
      if (!taken) {
        if (awaitingDraft.current === observation) awaitingDraft.current = undefined
        return
      }
      onDraftSent(sending)
    })
  }

  React.useEffect(() => {
    if (
      awaitingDraft.current?.conversationId !== chat.active.id ||
      chat.active.draft.length > 0
    )
      return
    awaitingDraft.current = undefined
    setExpanded(false)
  }, [chat.active.id, chat.active.draft])

  function takeReturn(event: React.KeyboardEvent) {
    const isAside =
      !event.nativeEvent.isComposing &&
      event.target instanceof Element &&
      event.target.closest('[data-slot="chat-composer-editor"]') !== null &&
      matchesAccelerator(event, SEND_ASIDE)
    if (isAside) {
      event.preventDefault()
      event.stopPropagation()
      if (!event.repeat) sendAside()
      return
    }
    if (!event.repeat || event.key !== "Enter" || event.shiftKey) return
    event.preventDefault()
    event.stopPropagation()
  }
  function changeExpanded(next: boolean, reason: PillComposerExpansionReason) {
    if (takesExpansion(next, reason === "submit")) setExpanded(next)
  }
  function changeContent(content: ChatComposerContent) {
    chat.setDraft([
      ...fromEditor(content),
      ...chat.active.draft.filter((part) => part.type === "file"),
    ])
  }
  function pressChip(chip: ChatComposerChip) {
    if (chip.kind === "pasted-text" && chip.textValue !== undefined)
      openPaste(chip.textValue)
  }
  function pasteAttachment(text: string) {
    composerRef.current?.insertChip({
      id: crypto.randomUUID(),
      kind: "pasted-text",
      label: pastedTextLabel(text),
      textValue: text,
    })
  }
  return {
    expanded,
    changeExpanded,
    composerRef,
    setComposerRef,
    viewedPaste,
    closePaste,
    openPaste,
    focusComposer,
    submit,
    takeReturn,
    changeContent,
    pressChip,
    pasteAttachment,
  }
}
