import { useKeptClear } from "../../../ui/clear-places"
import { modelChanging, modelRequesting } from "../../adapters/store/model-commands"
import { QuietNote } from "../../../ui/quiet-note"
import type { ComposerModel } from "../../../model/composer-options"
import {
  useNextModel,
  useRememberedValue,
  useSessionModels,
} from "../../adapters/store/remembered-session"
import { entry, type ComposerSelection } from "../../application/workspace-state"
import { WorkspaceSendRecovery } from "../send-failure"
import { commentOnlyShareSentence } from "../failure-copy"
import {
  memo,
  useCallback,
  useLayoutEffect,
  useRef,
  useState,
  type ComponentProps,
} from "react"
import { SurfaceBoundary } from "../../../lazy/lazy-surface"
import { useHasRoom } from "../../adapters/dom/width"
import { playArrival, type Arrival } from "../../adapters/dom/arrival"
import { Composer } from "../../../ui/composer"
import { SessionPendingSwitch } from "./pending-model-switch"
import { modelPickerNote } from "./composer-model"
import {
  changeModel as requestModel,
  commentOn,
  sendMessage,
  setComposerText,
  stopTurn,
} from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import {
  selectAtWork,
  selectCanChooseModel,
  selectComposerDraft,
  selectOutbox,
  selectTakesMessages,
  selectTranscript,
} from "../../adapters/store/selectors"
import { offers, type Viewer } from "../../model/viewer"
import { useAway, useOwnerName, useViewer } from "./use-viewer"
import { agentName, agentOf, type ModelRef } from "../../model/workspace-index"
import { Home } from "../../../ui/home"
import { ChatCorner, cornerRoom } from "../chat-views/chat-corner"
import { Transcript } from "../transcript/transcript"
import { useSecretStep, withoutTheTellingLine } from "../../../secrets"
import { useComposerVoice, VoiceDock } from "../../../voice"
import { useComposerDictation } from "../../../dictation"
import { useChatAsk } from "./use-chat-ask"
import { useComposerAccess } from "./composer-access"
import { useComposerBase } from "./composer-base"
import { ComposerCompanions } from "./composer-companions"
import { useComposerImages } from "./composer-images"
import { useComposerQuotes } from "./composer-quotes"
import { useUnsendable } from "./composer-unsendable"
import { useComposerProfile } from "./composer-profile"
import { useSendWaits } from "../use-send-waits"
import { HandoverBar, HandoverNote } from "../handover/handover-bar"
import { ChatTray } from "../tray/chat-tray"
import { PlanSightingProvider } from "../transcript/plan-in-chat"
import "./conversation.css"

const nothing = () => {}

function useComposerText(sessionId: string) {
  const dispatch = useWorkspaceDispatch()
  const live = useWorkspaceSelector((state) => selectComposerDraft(state, sessionId))
  const draft = useRememberedValue(sessionId, live)
  const onTextChange = useCallback(
    (next: string) => dispatch(setComposerText({ sessionId, text: next })),
    [dispatch, sessionId],
  )
  return { draft, onTextChange }
}

function useComposerActions(sessionId: string) {
  const dispatch = useWorkspaceDispatch()
  const canChangeLive = useWorkspaceSelector((state) =>
    selectCanChooseModel(state, sessionId),
  )
  const canChangeModel = useRememberedValue(sessionId, canChangeLive)
  const send = useCallback(
    (selection: ComposerSelection) =>
      void dispatch(
        sendMessage({
          sessionId,
          initiator: "person",
          selection,
        }),
      ),
    [dispatch, sessionId],
  )
  const changeModel = useCallback(
    (model: ModelRef) => void dispatch(requestModel({ sessionId, model })),
    [dispatch, sessionId],
  )
  return { send, changeModel: canChangeModel ? changeModel : undefined }
}

function useStop(sessionId: string) {
  const dispatch = useWorkspaceDispatch()
  const workingLive = useWorkspaceSelector((state) => selectAtWork(state, sessionId))
  const working = useRememberedValue(sessionId, workingLive)
  const [stopping, setStopping] = useState(false)
  const stop = useCallback(() => {
    setStopping(true)
    void dispatch(stopTurn({ sessionId, initiator: "person" })).finally(() =>
      setStopping(false),
    )
  }, [dispatch, sessionId])
  return working ? { stop, stopping } : undefined
}

const noModels: readonly ComposerModel[] = []
export const PaneHome = memo(function PaneHome({
  sessionId,
  onSend,
  greets = true,
}: {
  sessionId: string
  greets?: boolean
  onSend: (sessionId: string, selection: ComposerSelection) => void
}) {
  const model = useNextModel(sessionId)
  const models = useSessionModels(sessionId)
  const { changeModel } = useComposerActions(sessionId)
  const { draft, onTextChange } = useComposerText(sessionId)
  const access = useComposerAccess(sessionId)
  const base = useComposerBase(sessionId)
  const images = useComposerImages(sessionId)
  const voice = useComposerVoice(sessionId)
  const dictation = useComposerDictation(sessionId)
  const quotes = useComposerQuotes(sessionId)
  const sendHeld = useSendWaits(sessionId)
  const unsendable = useUnsendable(draft, quotes.quotes, sessionId, images.images)
  const secrets = useSecretStep({
    sessionId,
    draft,
    attached: [...images.images, ...quotes.quotes],
    onSend: sendHeld
      ? undefined
      : (going) =>
          onSend(sessionId, {
            draft: going,
            imageIds: images.images.map((image) => image.id),
            quoteIds: quotes.quotes.map((quote) => quote.id),
          }),
  })
  const profile = useComposerProfile(sessionId)

  return (
    <Home
      greets={greets}
      model={model}
      models={models}
      profile={profile}
      onSend={secrets.onSend}
      unsendable={secrets.note ?? unsendable}
      onModelChange={changeModel}
      access={access}
      base={base}
      images={images}
      quotes={quotes}
      text={draft?.text ?? ""}
      onTextChange={onTextChange}
      voice={voice}
      dictation={dictation}
      voiceDock={
        <>
          <ConversationVoice sessionId={sessionId} />
          {secrets.panel}
        </>
      }
      composerClassName="workspace-dock"
    />
  )
})

const ConversationBody = memo(function ConversationBody({
  sessionId,
  onHeadingVisible,
  arrival = null,
  onArrivalDone = nothing,
}: {
  sessionId: string
  onHeadingVisible: (visible: boolean) => void
  arrival?: Arrival | null
  onArrivalDone?: () => void
}) {
  const viewer = useViewer(sessionId)
  const given = offers("conversation", viewer)
  const isTakingLive = useWorkspaceSelector((state) =>
    selectTakesMessages(state, sessionId),
  )
  const isTaking = useRememberedValue(sessionId, isTakingLive)
  const keptClear = useKeptClear()
  const scrollRef = useRef<HTMLDivElement>(null)
  const conversationRef = useRef<HTMLDivElement>(null)
  const [cornerHigh, setCornerHigh] = useState(0)
  const hasRoom = useHasRoom(conversationRef, cornerRoom)
  const [jumpSlot, setJumpSlot] = useState<HTMLDivElement | null>(null)
  useLayoutEffect(() => {
    const conversation = conversationRef.current
    if (conversation && arrival) return playArrival(conversation, arrival, onArrivalDone)
  }, [arrival, onArrivalDone])

  return (
    <div
      ref={conversationRef}
      className="workspace-conversation"
      data-split-through
      data-viewer={viewer}
    >
      <PlanSightingProvider>
        <Transcript
          sessionId={sessionId}
          scrollRef={scrollRef}
          onHeadingVisible={onHeadingVisible}
          jumpSlot={jumpSlot}
          own={given.own}
          asksOnBox={isTaking}
          footRoom={cornerHigh}
        />
        <div ref={keptClear} className="workspace-dock" data-split-keeps="foot">
          {given.own && hasRoom ? (
            <ChatCorner
              sessionId={sessionId}
              chat={conversationRef}
              scroller={scrollRef}
              onHeight={setCornerHigh}
            />
          ) : null}
          {given.own ? (
            <>
              <ChatTray key={sessionId} sessionId={sessionId} jumpSlot={setJumpSlot} />
              {isTaking ? (
                <>
                  <ConversationVoice sessionId={sessionId} />
                  <SessionPendingSwitch sessionId={sessionId} />
                  <HandoverNote sessionId={sessionId} />
                  <DockComposer sessionId={sessionId} />
                </>
              ) : (
                <HandoverBar sessionId={sessionId} />
              )}
            </>
          ) : (
            <GuestFoot sessionId={sessionId} viewer={viewer} />
          )}
        </div>
      </PlanSightingProvider>
    </div>
  )
})

function ConversationVoice({ sessionId }: { sessionId: string }) {
  const model = useNextModel(sessionId)
  const agent = model ? agentOf(model) : undefined
  return (
    <VoiceDock
      sessionId={sessionId}
      agent={agent}
      agentName={agent ? agentName(agent) : undefined}
    />
  )
}

const DockComposer = memo(function DockComposer({ sessionId }: { sessionId: string }) {
  const model = useNextModel(sessionId)
  const models = useSessionModels(sessionId)
  const { send, changeModel } = useComposerActions(sessionId)
  const { draft, onTextChange } = useComposerText(sessionId)
  const stop = useStop(sessionId)
  const voice = useComposerVoice(sessionId)
  const dictation = useComposerDictation(sessionId)
  const access = useComposerAccess(sessionId)
  const base = useComposerBase(sessionId)
  const images = useComposerImages(sessionId)
  const quotes = useComposerQuotes(sessionId)
  const nothingSaid = useWorkspaceSelector((state) => {
    const transcript = selectTranscript(state, sessionId)
    return (
      transcript?.messages.length === 0 &&
      transcript.history === undefined &&
      selectOutbox(state, sessionId).length === 0
    )
  })
  const modelChoiceLive = useWorkspaceSelector((state) =>
    entry(state.workspace.modelChoices, sessionId),
  )
  const modelChoice = useRememberedValue(sessionId, modelChoiceLive)
  const modelControlLive = useWorkspaceSelector(
    (state) => entry(state.workspace.transcripts, sessionId)?.modelControl,
  )
  const modelControl = useRememberedValue(sessionId, modelControlLive)
  const modelRequestLive = useWorkspaceSelector((state) =>
    modelRequesting(state.workspace, sessionId),
  )
  const modelRequest = useRememberedValue(sessionId, modelRequestLive)
  const modelBusyLive = useWorkspaceSelector((state) =>
    modelChanging(state.workspace, sessionId),
  )
  const modelBusy = useRememberedValue(sessionId, modelBusyLive)
  const modelNote = modelPickerNote(modelChoice, modelControl, modelBusy, models)
  const sendHeld = useSendWaits(sessionId)
  const unsendable = useUnsendable(draft, quotes.quotes, sessionId, images.images)
  const asking = useChatAsk(sessionId, draft?.text ?? "", onTextChange)
  const secrets = useSecretStep({
    sessionId,
    draft,
    attached: [...images.images, ...quotes.quotes],
    onSend: sendHeld
      ? undefined
      : (going) => {
          const isAlone = images.images.length + quotes.quotes.length === 0
          const said = asking.say(going?.text ?? "", isAlone)
          if (said === "held" && going)
            onTextChange(withoutTheTellingLine(going.text).text)
          if (said !== "message") return
          send({
            draft: going,
            imageIds: images.images.map((image) => image.id),
            quoteIds: quotes.quotes.map((quote) => quote.id),
          })
        },
  })
  const profile = useComposerProfile(sessionId)
  return (
    <>
      <WorkspaceSendRecovery sessionId={sessionId} />
      {secrets.panel}
      <Composer
        text={draft?.text ?? ""}
        onTextChange={onTextChange}
        page={false}
        model={model}
        models={models}
        onModelChange={changeModel}
        modelDisabled={modelRequest}
        modelNote={modelNote}
        onSend={secrets.onSend}
        unsendable={secrets.note ?? unsendable}
        profile={profile}
        onStop={stop}
        voice={voice}
        dictation={dictation}
        access={access}
        base={base}
        images={images}
        quotes={quotes}
        companions={<ComposerCompanions sessionId={sessionId} />}
        onPress={asking.onPress}
        {...(asking.ask ? { ask: asking.ask } : {})}
        placeholder={asking.placeholder ?? (nothingSaid ? "Ask something…" : "Reply…")}
      />
    </>
  )
})

function GuestFoot({
  sessionId,
  viewer,
}: {
  sessionId: string
  viewer: Viewer | "ended"
}) {
  const dispatch = useWorkspaceDispatch()
  const given = offers("conversation", viewer)
  const { send } = useComposerActions(sessionId)
  const { draft, onTextChange } = useComposerText(sessionId)
  const unsendable = useUnsendable(draft)
  const [refused, setRefused] = useState(false)
  const sendHeld = useSendWaits(sessionId)
  const away = useAway(sessionId)
  const ownerName = useOwnerName(sessionId)
  if (viewer === "ended")
    return <QuietNote data-shared-ended>Your access to this chat ended</QuietNote>
  if (away !== undefined)
    return (
      <QuietNote data-shared-away>
        {away} is away. This chat opens again when it’s back.
      </QuietNote>
    )
  if (!given.comment && !given.send)
    return (
      <QuietNote status={false} data-shared-read-only>
        Read only
      </QuietNote>
    )
  const text = draft?.text ?? ""
  return (
    <>
      {given.send ? <WorkspaceSendRecovery sessionId={sessionId} /> : null}
      <div role="status" aria-live="polite" aria-atomic="true">
        {given.comment && !given.send ? (
          <QuietNote status={false} data-shared-comment-only>
            {commentOnlyShareSentence(ownerName)}
          </QuietNote>
        ) : null}
      </div>
      {refused ? (
        <QuietNote data-shared-refused>That didn’t go through. Try again.</QuietNote>
      ) : null}
      <Composer
        text={text}
        onTextChange={onTextChange}
        page={false}
        model={undefined}
        models={noModels}
        settings={false}
        onSend={
          given.send && sendHeld
            ? undefined
            : () => {
                setRefused(false)
                if (given.send) send({ draft, imageIds: [] })
                else
                  void dispatch(commentOn({ sessionId, draft })).then((outcome) =>
                    setRefused(outcome !== "sent"),
                  )
              }
        }
        unsendable={unsendable}
        placeholder={given.comment ? "Comment…" : "Reply…"}
      />
    </>
  )
}

export const Conversation = memo(function Conversation(
  props: ComponentProps<typeof ConversationBody>,
) {
  return (
    <SurfaceBoundary key={props.sessionId} place="inline">
      <ConversationBody {...props} />
    </SurfaceBoundary>
  )
})
