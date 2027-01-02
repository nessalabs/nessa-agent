import type { SignInAgent } from "../../provider-authentication/model/recovery"
import type { FollowConversationChoices } from "../adapters/agent-choices"
import type { AttachmentResources } from "../adapters/attachment-resources"
import type { SpeechNotices } from "../application/speech-notices"
import * as React from "react"
import {
  ArrowUp,
  CircleArrowUp,
  Download,
  KeyRound,
  Link2Off,
  Square,
} from "lucide-react"
import { AgentNotification } from "@nessa-ui/react/agent-notification"
import {
  ChatComposerAction,
  ChatComposerAttachments,
} from "@nessa-ui/react/chat-composer"
import { ChatTabs, type ChatTabItem } from "@nessa-ui/react/chat-tabs"
import { PillComposer, PillComposerRow } from "@nessa-ui/react/pill-composer"
import { ChatComposerMarkdownEditor } from "@nessa-ui/react/chat-composer-markdown-editor"
import {
  Sheet,
  SheetHandle,
  SheetHeader,
  SheetExpand,
  SheetTitle,
  SheetAction,
  SheetBody,
} from "@nessa-ui/react/sheet"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"

import {
  composerChips,
  ANSWER_HINT,
  askedDecision,
  ConversationTabMenu,
  ConversationDetails,
  AGENT_HUES,
  ConversationNotification,
  PermissionQuestion,
  PendingModelSwitch,
  pendingSwitch,
  shownModel,
  takesImages,
  keepsWorking,
  shownAccess,
  takesAccessPick,
  usePermissionAsks,
  waitsForAnswer,
  OpenCards,
  OpenNessa,
  ShownBoundary,
  Transcript,
  useConversation,
  useKeptPages,
  useOwnerAsks,
  waitsOnPerson,
  contentText,
  textContent,
  toEditor,
  AgentMessageMarkdown,
  writtenContent,
} from "../../conversation"
import { AskCard, useQuestionAsks } from "../../conversation/ask"
import { host, startResizeFromLeftEdge, type CompositorKind } from "../../host"
import { PanelAccessAsk } from "./access-ask"
import { AccessView } from "./access-view"
import { useAccessFocus } from "./use-access-focus"
import { usePanelAccess } from "./use-panel-access"
import { useHiddenPills, type OpenPillStorage } from "../adapters/hidden-pills"
import type { PanelAccessPort } from "../adapters/panel-access"
import { PANEL_ACCESS } from "../model/access"
import { inFront, PanelOwnerScreening, useOwnerQuestion } from "./owner-ask"
import { useSession } from "../../session"
import { useColorScheme } from "../adapters/color-scheme"
import { useFlushOnTurn } from "../adapters/compositor-flush"
import { useEdgeReveal } from "../adapters/edge-reveal"
import { useHostPanel } from "../adapters/host-panel"
import { useSurface, type Surface } from "../adapters/surface"
import { useTabShortcuts } from "../adapters/use-tab-shortcuts"
import { useUpdate } from "../adapters/use-update"
import { usePanelLinkNotice } from "../adapters/use-link-notice"
import { UPDATE_TAB_ID } from "../application/update-surface"
import {
  composerHidden,
  dropShowsDraft,
  keptTabId,
  keptTabOf,
  MESSAGES_TAB_ID,
  stripOrder,
  tabClosed,
} from "../application/messages-tab"
import { keepsUnsent } from "../application/unsent-tab"
import { tabAfter, tabAt } from "../application/tab-navigation"
import { UpdateTab } from "./update-tab"
import { MessagesTab } from "./messages-tab"
import { KeptPageTab, keptPageItem } from "./kept-page-tab"
import { useKeptPageTab } from "./use-kept-page-tab"
import { useMessagesTab } from "./use-messages-tab"
import { MessagesIcon } from "./messages-icon"
import { useComposer } from "./use-composer"
import { useQuotes } from "./use-quotes"
import { SpeechNotice } from "./speech-notice"
import { useSpeechNotice } from "./use-speech-notice"
import { QuoteSheet } from "./quote-sheet"
import { QuoteTile } from "./quote-tile"
import { useFileAttachments, type AttachmentDestination } from "./use-file-attachments"
import { useAttachmentUploads } from "./use-attachment-uploads"
import { useFolderDrop } from "./use-folder-drop"
import { useContentDrop } from "./use-content-drop"
import { useHostDrop } from "./use-host-drop"
import { ChatAttachmentTile } from "@nessa-ui/react/chat-bubbles"

import { approvalLabel, ComposerTray } from "./composer-tray"
import { agentMark, ComposerModelPicker, modelName } from "./composer-model-picker"
import { useBindCatalogFallback, useConversationChoices } from "./use-agent-choices"
import { AttachmentDropZone } from "./attachment-drop-zone"
import { AttachmentNotices, AttachmentReadingStatus } from "./attachment-notices"
import { AttachmentTile } from "./attachment-tile"
import { AttachmentIcon } from "./attachment-icon"
import { ComposerNotices } from "./composer-notices"
import { startupNotice } from "./startup-notice"
import { usePanelStartup } from "./use-panel-startup"
import { WaveformIcon } from "./waveform-icon"

const AttachmentPreview = React.lazy(() => import("./attachment-preview"))
const PastedMarkdown = React.memo(AgentMessageMarkdown)

function panelClass(surface: Surface, compositor: CompositorKind): string {
  const base = "nessa-panel flex min-h-0 flex-col"
  if (surface !== "clear") {
    return `${base} relative overflow-hidden rounded-[18px] border`
  }
  return compositor === "layout"
    ? `${base} overflow-visible border-0`
    : `${base} relative overflow-visible rounded-[18px] border`
}

export function App({
  access: accessPort,
  attachmentResources,
  canChoosePaths,
  digest,
  onSignOut,
  onOpenNessa,
  sessionError,
  followConversationChoices,
  onProviderSignIn,
  canSignInToProvider,
  speechNotices,
  openPillStorage,
}: {
  access?: PanelAccessPort | undefined
  attachmentResources: AttachmentResources
  canChoosePaths: boolean
  digest: (bytes: Blob) => Promise<string>
  onSignOut?: () => void
  onOpenNessa?: () => void
  sessionError?: string
  followConversationChoices: FollowConversationChoices
  onProviderSignIn?: (provider: SignInAgent) => Promise<void>
  canSignInToProvider?: (provider: SignInAgent) => Promise<boolean>
  speechNotices?: SpeechNotices
  openPillStorage: OpenPillStorage
}) {
  const scheme = useColorScheme()
  const ground = scheme === "dark" ? "ink" : "paper"
  const [surface, toggleSurface] = useSurface()
  const [hiddenPills, hidePill] = useHiddenPills(openPillStorage)
  const edge = useEdgeReveal()
  const chat = useConversation()
  const asks = useOwnerAsks()
  const choices = useConversationChoices(chat.gatewayAvailable, followConversationChoices)
  const selectedAgent =
    choices?.catalog.items.find(
      (agent) => agent.agent === chat.active.selection?.agent,
    ) ??
    (!chat.active.selection && !chat.active.serverConversationId
      ? (choices?.catalog.items.find((agent) => agent.agent === choices.chosenAgent) ??
        choices?.catalog.items.find(
          (agent) => agent.agent === choices.catalog.defaultAgent,
        ))
      : undefined)
  const selectedModel =
    selectedAgent?.models.find(
      (model) => model.modelId === chat.active.selection?.model,
    ) ??
    (!chat.active.selection
      ? selectedAgent?.models.find(
          (model) => model.modelId === selectedAgent.defaultModel,
        )
      : undefined)
  useBindCatalogFallback({
    id: chat.active.id,
    selection: chat.active.selection,
    serverConversationId: chat.active.serverConversationId,
    agent: selectedAgent?.agent,
    model: selectedModel?.modelId,
    setSelection: chat.setSelection,
  })
  const selection = chat.active.selection
  const shown = shownModel(chat.active)
  const modelValue = shown
    ? { agent: shown.agent, model: shown.modelId }
    : !chat.active.serverConversationId && selectedAgent && selectedModel
      ? { agent: selectedAgent.agent, model: selectedModel.modelId }
      : undefined
  const switching = pendingSwitch(chat.active)
  const selectedApprovalMode =
    selection &&
    selection.agent === selectedAgent?.agent &&
    selection.model === selectedModel?.modelId
      ? selection.approvalMode
      : "ask"
  const modeChange = chat.active.remote?.approvalModeChange
  const modeStatus = modeChange
    ? `${modeChange.status === "recovery_required" ? "Recovery required" : "Changing"}: ${approvalLabel(modeChange.requestedMode)}`
    : undefined
  const [tabDetails, setTabDetails] = React.useState<{
    id: string
    rename: boolean
  } | null>(null)
  const detailsConversation = chat.conversations.find(
    (item) => item.id === tabDetails?.id,
  )
  const attachments = useFileAttachments(chat, attachmentResources)
  const uploads = useAttachmentUploads(chat, attachmentResources, digest)
  const folderDrop = useFolderDrop(
    attachments.captureDestination,
    attachments.addFiles,
    attachments.refuse,
  )
  const session = useSession()
  const startup = usePanelStartup(session)
  const update = useUpdate()
  const { messages, move: moveMessages } = useMessagesTab(() => chat.forgetListNotices())
  const link = usePanelLinkNotice()
  const ownerAsk = chat.active.serverConversationId
    ? asks.get(chat.active.serverConversationId)?.ask
    : undefined
  const access = usePanelAccess(
    PANEL_ACCESS,
    accessPort,
    chat.active.phase !== "idle" ||
      chat.active.remote?.running === true ||
      [
        chat.active.remote?.permissions,
        chat.active.remote?.reviewsWaiting,
        chat.active.remote?.questions,
        chat.active.remote?.questionsWaiting,
      ].some((waiting) => waiting !== undefined && waiting.length > 0) ||
      ownerAsk !== undefined ||
      sessionError !== undefined ||
      startup.status?.state === "failed",
  )
  const kept = useKeptPages()
  const keptTab = useKeptPageTab(kept.pages, chat.active.id)
  const keptPage = keptTab.page
  const covered = composerHidden(update.viewing, messages, keptPage !== undefined)
  const asksAccess = access.shown && !covered
  const drawn = !access.shown && !covered
  const speech = useSpeechNotice(speechNotices)
  const permissions = usePermissionAsks(chat.active, {
    gatewayAvailable: chat.gatewayAvailable,
    drawn,
  })
  const questioned = permissions.total === 0 && ownerAsk?.access === undefined
  const agentQuestions = useQuestionAsks(chat.active, {
    gatewayAvailable: chat.gatewayAvailable,
    drawn: drawn && questioned,
  })
  const asked = ownerAsk && askedDecision(ownerAsk)
  const answerDecision = (askId: string, text: string) =>
    chat.answer(askId, textContent(text), asked)
  const decision = useOwnerQuestion(questioned ? ownerAsk : undefined, answerDecision, {
    gatewayAvailable: chat.gatewayAvailable,
    drawn: drawn && questioned && !agentQuestions.front && !agentQuestions.loading,
  })
  const questions = inFront(agentQuestions, decision)
  const named = questioned ? questions.named(chat.active.draft) : undefined
  const answersHere =
    named !== undefined || (questioned && questions.takesWords(chat.active.draft))
  const {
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
  } = useComposer(
    {
      ...chat,
      submit: (content) => chat.submit(content, asked),
    },
    (id) => {
      if (!attachments.isPending(id) && !folderDrop.isPending(id)) return false
      attachments.refuse({ reason: "sending-while-reading" })
      return true
    },
    attachments.draftSent,
    modelValue && { ...modelValue, approvalMode: "ask" },
    questions.say,
  )
  const { listRef, askForAccess } = useAccessFocus({
    ask: access.ask,
    isListDrawn: asksAccess,
    isComposerDrawn: drawn,
    focusComposer,
  })
  const quotes = useQuotes(chat, focusComposer, asked)
  const closeSheets = () => {
    closePaste()
    quotes.close()
  }
  const revealDraft = React.useEffectEvent((target: string = chat.active.id) => {
    if (!dropShowsDraft(messages, keptPage !== undefined, target, chat.active.id))
      return false
    moveMessages("leave")
    keptTab.leave()
    return true
  })
  const intoDraft =
    <A extends unknown[], R>(add: (...args: A) => R) =>
    (...args: A) => {
      revealDraft()
      return add(...args)
    }
  const intoItsDraft =
    <A, R>(add: (what: A, destination: AttachmentDestination) => R) =>
    (what: A, destination: AttachmentDestination) => {
      if (attachments.isCurrent(destination)) revealDraft(destination.conversationId)
      return add(what, destination)
    }
  const focusRevealed = () => {
    if (revealDraft()) requestAnimationFrame(focusComposer)
    else focusComposer()
  }
  const contentDrop = useContentDrop({
    addFolderEntries: intoDraft(folderDrop.addFolderEntries),
    addImageUrl: intoDraft(attachments.addImageUrl),
    focusComposer: focusRevealed,
    pasteAttachment,
  })
  const hostDrop = useHostDrop({
    captureDestination: attachments.captureDestination,
    addChosenFiles: intoItsDraft(attachments.addChosenFiles),
    addImageUrl: intoItsDraft(attachments.addImageUrl),
    consumeDropDestination: attachments.consumeDropDestination,
    focusComposer: focusRevealed,
    pasteAttachment,
    refuse: intoItsDraft(attachments.refuse),
  })
  const showConversation = React.useEffectEvent((show: () => void) => {
    closeSheets()
    update.setViewing(false)
    moveMessages("leave")
    keptTab.leave()
    show()
  })
  const openTab = React.useEffectEvent(() =>
    showConversation(() => {
      chat.openConversation()
      focusComposer()
    }),
  )
  const closeActiveTab = React.useEffectEvent(() => {
    closeSheets()
    switch (tabClosed(update.viewing, messages, keptPage !== undefined)) {
      case "update":
        return update.close()
      case "messages":
        return moveMessages("close")
      case "kept-page":
        keptTab.leave()
        requestAnimationFrame(focusComposer)
        return
      case "conversation":
        return chat.closeConversation(chat.active.id)
    }
  })
  const stripIds = React.useMemo(
    () =>
      stripOrder(
        messages,
        chat.conversations.map((item) => item.id),
        kept.pages.map((page) => page.artifactId),
        update.tab ? UPDATE_TAB_ID : null,
      ),
    [messages, chat.conversations, kept.pages, update.tab],
  )
  const selectedId = update.viewing
    ? UPDATE_TAB_ID
    : messages === "viewing"
      ? MESSAGES_TAB_ID
      : keptPage
        ? keptTabId(keptPage.artifactId)
        : chat.active.id

  const showTab = React.useEffectEvent((id: string | undefined) => {
    if (id === undefined) return
    if (id === UPDATE_TAB_ID) {
      closeSheets()
      moveMessages("leave")
      keptTab.leave()
      update.setViewing(true)
      return
    }
    if (id === MESSAGES_TAB_ID) {
      closeSheets()
      update.setViewing(false)
      keptTab.leave()
      moveMessages("show")
      return
    }
    const page = keptTabOf(id)
    if (page !== undefined) {
      closeSheets()
      update.setViewing(false)
      moveMessages("leave")
      keptTab.show(page)
      return
    }
    showConversation(() => chat.setActive(id))
  })

  const activateTab = React.useEffectEvent(
    (target: { index?: number; conversationId?: string }) => {
      const named = target.conversationId
      if (named && chat.conversations.some((item) => item.id === named)) {
        showConversation(() => chat.setActive(named))
        return
      }
      if (typeof target.index !== "number") return
      showTab(tabAt(stripIds, target.index))
    },
  )
  const moveActiveTab = React.useEffectEvent((direction: -1 | 1) =>
    showTab(tabAfter(stripIds, selectedId, direction)),
  )
  useHostPanel(surface, toggleSurface, composerRef)
  useTabShortcuts({ openTab, closeActiveTab, moveActiveTab, activateTab })
  useFlushOnTurn(
    host.flushOnTurn,
    `${chat.active.id}:${chat.active.phase}:${chat.active.turns.length}`,
  )

  const transcriptRegion = React.useRef<HTMLDivElement>(null)
  const setUsageLimitAutoContinueRef = React.useRef(chat.setUsageLimitAutoContinue)
  setUsageLimitAutoContinueRef.current = chat.setUsageLimitAutoContinue
  const handleUsageLimitAutoContinue = React.useCallback(
    (enabled: boolean) => setUsageLimitAutoContinueRef.current(enabled),
    [],
  )

  const sayRef = React.useRef(chat.sayBesideDraft)
  sayRef.current = (content) => chat.sayBesideDraft(content, asked)
  const handleSendAgain = React.useCallback(
    (words: string) => sayRef.current(writtenContent(words)),
    [],
  )

  const takeBackRef = React.useRef(chat.takeBack)
  takeBackRef.current = chat.takeBack
  const activeId = chat.active.id
  const handleTakeBack = React.useCallback(
    (turnId: string) => void takeBackRef.current(activeId, turnId),
    [activeId],
  )

  const generating = chat.active.phase !== "idle"
  const asking = permissions.total > 0 || ownerAsk?.access !== undefined
  const runningAgent = chat.active.remote?.agent ?? modelValue?.agent
  const agent = runningAgent ? agentMark(runningAgent).name : "the agent"

  const conversationTabs: ChatTabItem[] = chat.conversations.map((item) => ({
    id: item.id,
    title: item.title,
    closeable: true,
    loading: keepsWorking(item) && !waitsForAnswer(item),
    ...(waitsForAnswer(item) ||
    (item.serverConversationId && waitsOnPerson(asks.get(item.serverConversationId))) ||
    keepsUnsent(item, chat.active.id)
      ? { badgeCount: 1 }
      : {}),
    icon: (
      <RandomAvatar
        seed={item.id}
        hues={AGENT_HUES}
        ground={ground}
        busy={keepsWorking(item) && !waitsForAnswer(item)}
        speed={2}
        className="size-5 rounded-full"
      />
    ),
  }))
  const tabItems = new Map<string, ChatTabItem>(
    conversationTabs.map((item) => [item.id, item]),
  )
  tabItems.set(MESSAGES_TAB_ID, {
    id: MESSAGES_TAB_ID,
    title: "Messages",
    kind: "history",
    closeable: true,
    icon: <MessagesIcon className="nessa-messages-icon" />,
  })
  for (const page of kept.pages)
    tabItems.set(
      keptTabId(page.artifactId),
      keptPageItem(
        page,
        page === keptPage ? undefined : kept.dropRefused(page.artifactId),
      ),
    )
  if (update.tab)
    tabItems.set(UPDATE_TAB_ID, {
      id: UPDATE_TAB_ID,
      title: "Update",
      closeable: update.tab.closeable,
      icon: <span aria-hidden="true" className="nessa-update-tab-dot" />,
    })
  const tabs = stripIds.flatMap((id) => {
    const item = tabItems.get(id)
    return item ? [item] : []
  })

  return (
    <div className="nessa-stage" data-host={host.kind}>
      <div
        role="presentation"
        onPointerDown={(event) => {
          if (host.capturePointerOnWestHandle) {
            event.currentTarget.setPointerCapture(event.pointerId)
          }
          edge.holdResize()
          void startResizeFromLeftEdge()
        }}
        onPointerUp={edge.releaseResize}
        className={host.westHandleClass}
      />
      <AttachmentDropZone
        onFiles={intoDraft(attachments.addFiles)}
        onRefused={intoDraft(attachments.refuse)}
      >
        <div
          ref={edge.panelRef}
          data-nessa-root
          data-content-dragging={contentDrop.dragging || hostDrop.dragging || undefined}
          {...contentDrop.handlers}
          data-surface={surface}
          data-host={host.kind}
          data-frost={host.frost}
          data-compositor={host.compositor}
          className={panelClass(surface, host.compositor)}
          onPointerMove={edge.onPointerMove}
          onPointerLeave={edge.onPointerLeave}
        >
          <input
            ref={attachments.inputRef}
            type="file"
            multiple
            className="hidden"
            aria-label="Choose attachments"
            onChange={(event) => {
              const files = Array.from(event.currentTarget.files ?? [])
              event.currentTarget.value = ""
              attachments.completeBrowserPicker(files)
            }}
          />
          <div
            ref={edge.glowRef}
            aria-hidden="true"
            hidden={surface === "clear" && host.compositor === "layout"}
            className="nessa-edge-reveal pointer-events-none"
          />
          <div
            data-tauri-drag-region="deep"
            className="nessa-chrome shrink-0 px-2 pt-2 pb-1"
          >
            <ChatTabs
              variant="dots"
              wrapTab={(tab, node) =>
                tab.id === UPDATE_TAB_ID ||
                tab.id === MESSAGES_TAB_ID ||
                keptTabOf(tab.id) !== undefined ? (
                  node
                ) : (
                  <ConversationTabMenu
                    key={tab.id}
                    onDetails={() =>
                      showConversation(() => {
                        chat.setActive(tab.id)
                        setTabDetails({ id: tab.id, rename: false })
                      })
                    }
                    onRename={() => setTabDetails({ id: tab.id, rename: true })}
                  >
                    {node}
                  </ConversationTabMenu>
                )
              }
              label="Conversations"
              tabs={tabs}
              value={selectedId}
              onValueChange={(id) => showTab(id)}
              onClose={(id) => {
                closeSheets()
                if (id === UPDATE_TAB_ID) {
                  update.close()
                  return
                }
                if (id === MESSAGES_TAB_ID) {
                  moveMessages("close")
                  return
                }
                const page = keptTabOf(id)
                if (page !== undefined) {
                  kept.drop(page)
                  return
                }
                chat.closeConversation(id)
              }}
              onNew={() => openTab()}
              newTabLabel="New conversation"
              trailing={
                <button
                  type="button"
                  data-slot="chat-tabs-messages"
                  aria-label="Messages"
                  title="Messages"
                  aria-pressed={messages === "viewing"}
                  onClick={() => showTab(MESSAGES_TAB_ID)}
                  className="nessa-messages-open"
                >
                  <MessagesIcon className="nessa-messages-icon" />
                </button>
              }
            />
          </div>

          <div
            ref={transcriptRegion}
            className="nessa-transcript-region relative flex min-h-0 flex-1 flex-col"
          >
            <ShownBoundary
              key={selectedId}
              of={chat.active}
              what="chat"
              className="m-auto p-4"
            >
              {update.viewing && update.tab ? (
                <UpdateTab tab={update.tab} onRetry={update.install} />
              ) : messages === "viewing" ? (
                <MessagesTab
                  onSelect={(target) => showConversation(() => chat.openRow(target))}
                  onNew={() => openTab()}
                />
              ) : keptPage ? (
                <KeptPageTab page={keptPage} />
              ) : asksAccess ? (
                <AccessView ref={listRef} access={access} />
              ) : (
                <>
                  <OpenNessa value={onOpenNessa}>
                    <Transcript
                      key={chat.active.id}
                      conversation={chat.active}
                      ground={ground}
                      animateMount={host.animateMount}
                      streamText={host.streamText}
                      emptyState={host.emptyState}
                      statusLabel={session.statusLabel}
                      gatewayAvailable={chat.gatewayAvailable}
                      onOpenPaste={openPaste}
                      onOpenQuote={quotes.openSent}
                      onReply={quotes.reply}
                      onProviderSignIn={onProviderSignIn}
                      canSignInToProvider={canSignInToProvider}
                      onUsageLimitAutoContinue={handleUsageLimitAutoContinue}
                      onSendAgain={handleSendAgain}
                      onTakeBack={handleTakeBack}
                      agentName={agent}
                      ownerAsked={ownerAsk !== undefined}
                    />
                  </OpenNessa>

                  {attachments.viewed && (
                    <Sheet
                      className="nessa-detail-sheet"
                      label={attachments.viewed.resource.name}
                      onClose={attachments.close}
                      onReturnFocus={focusComposer}
                    >
                      <SheetHandle />
                      <SheetHeader>
                        <SheetExpand />
                        <SheetTitle>{attachments.viewed.resource.name}</SheetTitle>
                        <SheetAction>Done</SheetAction>
                      </SheetHeader>
                      <SheetBody>
                        <React.Suspense fallback={<p role="status">Loading preview…</p>}>
                          <AttachmentPreview file={attachments.viewed} />
                        </React.Suspense>
                      </SheetBody>
                    </Sheet>
                  )}
                  {!attachments.viewed && viewedPaste === null && quotes.passage && (
                    <QuoteSheet
                      passage={quotes.passage}
                      onComment={quotes.comment}
                      onRemove={quotes.removeViewed}
                      onClose={quotes.close}
                      onReturnFocus={focusComposer}
                    />
                  )}
                  {!attachments.viewed &&
                    viewedPaste?.conversationId === chat.active.id && (
                      <Sheet
                        className="nessa-detail-sheet"
                        label="Pasted text"
                        onClose={closePaste}
                        onReturnFocus={focusComposer}
                      >
                        <SheetHandle />
                        <SheetHeader>
                          <SheetExpand />
                          <SheetTitle>Pasted text</SheetTitle>
                          <SheetAction>Done</SheetAction>
                        </SheetHeader>
                        <SheetBody>
                          <PastedMarkdown className="select-text min-w-0 [&_p]:whitespace-pre-wrap">
                            {viewedPaste.text}
                          </PastedMarkdown>
                        </SheetBody>
                      </Sheet>
                    )}
                </>
              )}
            </ShownBoundary>
          </div>
          {tabDetails && detailsConversation && (
            <ConversationDetails
              key={`${tabDetails.id}:${tabDetails.rename}`}
              conversation={detailsConversation}
              rename={tabDetails.rename}
              onClose={() => setTabDetails(null)}
              onRename={(title) => chat.rename(tabDetails.id, title)}
            />
          )}
          <div className="nessa-composer" hidden={!drawn || undefined}>
            <ComposerNotices
              link={
                link.notice ? (
                  <AgentNotification
                    className="mb-2"
                    state="disconnected"
                    icon={Link2Off}
                    title={link.notice.title}
                    description={link.notice.description}
                    dismissLabel="Dismiss"
                    onDismiss={link.dismiss}
                  />
                ) : null
              }
              update={
                update.notice ? (
                  <AgentNotification
                    className="mb-2"
                    state="disconnected"
                    icon={CircleArrowUp}
                    title="Update available"
                    description={update.notice.version}
                    retryIcon={Download}
                    retryLabel={update.notice.installLabel}
                    onRetry={update.install}
                    dismissLabel={update.notice.dismissLabel}
                    onDismiss={update.dismiss}
                  />
                ) : null
              }
              speech={
                speech.notice ? (
                  <SpeechNotice notice={speech.notice} onDismiss={speech.dismiss} />
                ) : null
              }
              attachments={
                <AttachmentNotices
                  canChoosePaths={canChoosePaths}
                  refusal={attachments.refusal}
                  files={attachments.files}
                  imageInput={takesImages(chat.active)}
                  onRetryUploads={(files) => files.forEach(uploads.retry)}
                  onChooseFiles={attachments.chooseFiles}
                  onDismissRefusal={attachments.clearRefusal}
                />
              }
              session={
                sessionError ? (
                  <AgentNotification
                    className="mb-2"
                    state="disconnected"
                    icon={KeyRound}
                    title="Chat needs attention"
                    description={sessionError}
                  />
                ) : null
              }
              conversation={
                <>
                  {startupNotice(startup.status, startup.retry) ?? (
                    <ConversationNotification
                      conversation={chat.active}
                      connection={session}
                      gatewayAvailable={chat.gatewayAvailable}
                    />
                  )}
                  {switching && choices ? (
                    <PendingModelSwitch
                      from={{
                        agent: switching.from.agent,
                        modelName:
                          chat.active.remote?.runtime?.modelName ??
                          modelName(choices.catalog, switching.from),
                      }}
                      to={{
                        agent: switching.to.agent,
                        modelName: modelName(choices.catalog, switching.to),
                      }}
                    />
                  ) : null}
                </>
              }
            />
            <OpenCards
              key={`open:${chat.active.id}`}
              conversation={chat.active}
              gatewayAvailable={chat.gatewayAvailable}
              chat={transcriptRegion}
              hidden={hiddenPills}
              onHide={hidePill}
              onOpenNessa={onOpenNessa}
              onReturnFocus={focusComposer}
            />
            <PillComposer
              key={`composer:${chat.active.id}`}
              expandable={
                !asking &&
                questions.front === undefined &&
                viewedPaste === null &&
                attachments.viewed === null &&
                quotes.passage === undefined
              }
              expanded={expanded}
              onExpandedChange={changeExpanded}
              generating={false}
              onSubmit={submit}
              onKeyDownCapture={takeReturn}
            >
              <ShownBoundary
                of={chat.active}
                what="question"
                className="px-2.5 pt-2.5 pb-2"
              >
                <PermissionQuestion
                  asks={permissions}
                  agent={agent}
                  gatewayAvailable={chat.gatewayAvailable}
                  onEnd={focusComposer}
                />
              </ShownBoundary>
              <ShownBoundary
                of={chat.active}
                what="question"
                className="px-2.5 pt-2.5 pb-2"
              >
                <PanelAccessAsk
                  key={`access:${chat.active.id}`}
                  chat={chat.active.id}
                  ask={ownerAsk}
                  agent={agent}
                  drawn={drawn && permissions.total === 0}
                  submit={answerDecision}
                  raiseAccess={chat.raiseAccess}
                  access={
                    chat.active.remote && !chat.active.remote.approvalModeChange
                      ? chat.active.remote.approvalMode
                      : undefined
                  }
                  underway={chat.active.remote?.approvalModeChange?.requestedMode}
                  revision={chat.active.revision}
                  working={generating || !!chat.active.remote?.running}
                  onEnd={focusComposer}
                />
              </ShownBoundary>
              {questioned && questions === decision ? (
                <ShownBoundary
                  of={chat.active}
                  what="question"
                  className="px-2.5 pt-2.5 pb-2"
                >
                  <PanelOwnerScreening ask={ownerAsk} />
                </ShownBoundary>
              ) : null}
              {questioned ? (
                <ShownBoundary
                  of={chat.active}
                  what="question"
                  className="px-2.5 pt-2.5 pb-2"
                >
                  <AskCard
                    asks={questions}
                    named={named}
                    gatewayAvailable={chat.gatewayAvailable}
                    onEnd={focusComposer}
                  />
                </ShownBoundary>
              ) : null}
              <AttachmentReadingStatus reading={attachments.pendingFiles.length > 0} />
              <ChatComposerAttachments>
                {quotes.quotes.map((quote) => (
                  <QuoteTile
                    key={quote.id}
                    quote={quote}
                    onOpen={() => quotes.open(quote.id)}
                    onRemove={() => quotes.remove(quote.id)}
                  />
                ))}
                {attachments.pendingFiles.map((file, index) => (
                  <span
                    key={index}
                    className="relative m-1 inline-flex"
                    aria-label={`Getting ${file.name} ready`}
                    aria-busy="true"
                  >
                    <ChatAttachmentTile
                      label={file.name}
                      imageSrc={file.previewUrl}
                      icon={<AttachmentIcon name={file.name} mimeType={file.mimeType} />}
                    />
                  </span>
                ))}
                {attachments.files.map((file) => (
                  <AttachmentTile
                    key={file.placementId}
                    file={file}
                    onOpen={() => attachments.open(file)}
                    onRemove={() => attachments.remove(file.placementId)}
                    onRetry={() => uploads.retry(file.placementId)}
                  />
                ))}
              </ChatComposerAttachments>
              <PillComposerRow>
                <ComposerTray
                  disabled={attachments.reading}
                  onChoose={attachments.chooseFiles}
                  onSignOut={onSignOut}
                  onAllowAccess={access.canAsk ? askForAccess : undefined}
                  onOpenNessa={onOpenNessa}
                  approval={
                    !chat.active.serverConversationId && selectedAgent && selectedModel
                      ? {
                          mode: selectedApprovalMode,
                          modes: selectedModel.approvalModes,
                          onChange: (approvalMode) =>
                            chat.setSelection(chat.active.id, {
                              agent: selectedAgent.agent,
                              model: selectedModel.modelId,
                              approvalMode,
                            }),
                        }
                      : chat.active.serverConversationId &&
                          chat.active.remote?.approvalMode &&
                          chat.active.remote.approvalModes
                        ? {
                            mode: shownAccess(
                              chat.active.accessHeld,
                              chat.active.remote.approvalMode,
                            ),
                            modes: chat.active.remote.approvalModes,
                            disabled: !takesAccessPick(chat.active),
                            status: modeStatus,
                            onChange: (approvalMode) =>
                              void chat.setApprovalMode(chat.active.id, approvalMode),
                          }
                        : undefined
                  }
                />
                <ChatComposerMarkdownEditor
                  key={`${chat.active.id}:${chat.active.draftReset ?? 0}`}
                  ref={setComposerRef}
                  defaultContent={toEditor(chat.active.draft)}
                  onContentChange={changeContent}
                  chips={composerChips}
                  onChipPress={pressChip}
                  pasteAttachmentMinLength={500}
                  onPasteAttachment={pasteAttachment}
                  onPasteFiles={(files) => void attachments.addFiles(files)}
                  placeholder={answersHere ? ANSWER_HINT : "Ask me anything"}
                  aria-label="Message"
                  maxHeight={240}
                />
                {choices && modelValue ? (
                  <ComposerModelPicker
                    catalog={choices.catalog}
                    value={modelValue}
                    valueName={
                      chat.active.stagedModel
                        ? undefined
                        : chat.active.remote?.runtime?.modelName
                    }
                    onChoose={({ agent, model }) => chat.chooseModel(agent, model)}
                  />
                ) : null}
                {answersHere && contentText(chat.active.draft).trim() ? (
                  <ChatComposerAction
                    className="nessa-composer-control"
                    aria-label="Answer"
                    title="Answer"
                    onClick={(event) => event.currentTarget.form?.requestSubmit()}
                  >
                    <ArrowUp aria-hidden="true" />
                  </ChatComposerAction>
                ) : generating ? (
                  <ChatComposerAction
                    className="nessa-composer-control"
                    aria-label="Stop active and queued work"
                    title="Stop active and queued work"
                    disabled={!chat.gatewayAvailable}
                    onClick={chat.stopGenerating}
                  >
                    <Square aria-hidden="true" className="fill-current" />
                  </ChatComposerAction>
                ) : (
                  <ChatComposerAction
                    className="nessa-composer-control"
                    aria-label="Start voice input"
                    title="Start voice input"
                  >
                    <WaveformIcon className="size-[18px]" />
                  </ChatComposerAction>
                )}
              </PillComposerRow>
            </PillComposer>
          </div>
        </div>
      </AttachmentDropZone>
    </div>
  )
}
