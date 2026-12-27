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
import { memo, useCallback, useLayoutEffect, useRef, useState } from "react"
import { playArrival, type Arrival } from "../../adapters/dom/arrival"
import { Composer } from "../../../ui/composer"
import { PendingModelSwitch } from "./pending-model-switch"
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
import { Transcript } from "../transcript/transcript"
import { useSecretStep } from "../../../secrets"
import { useComposerVoice, VoiceDock } from "../../../voice"
import { useComposerAccess } from "./composer-access"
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

/** A session's unsent text, held in the workspace so it outlives a change of layout. */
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

/**
 * Stop, while the session's agent is at work (`atWork`): what the docked
 * composer's send button becomes. Held as asked until the stop settles, so
 * one press asks once; the turn's end arrives as the source's update.
 * A removed session keeps that Stop until its box goes. The transcript is
 * already gone, and the live read would turn the button back into Send
 * while the held conversation still shows the turn.
 */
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
/**
 * A new session's home in a pane: the window's scene, greeting and composer,
 * the composer wired to this session, so the model chosen here is the one it
 * keeps and its first message starts it. `onSend` lets the pane measure the
 * home before the conversation replaces it. Its composer sits in the dock's
 * box, so a small pane docks it at the foot as a conversation's
 * (`conversation.css`).
 */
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
  const images = useComposerImages(sessionId)
  const voice = useComposerVoice(sessionId)
  const quotes = useComposerQuotes(sessionId)
  const sendHeld = useSendWaits(sessionId)
  const unsendable = useUnsendable(draft, quotes.quotes, sessionId)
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
      images={images}
      quotes={quotes}
      text={draft?.text ?? ""}
      onTextChange={onTextChange}
      // Talk starts the chat by voice: the call's first send starts it, and
      // the call goes on in the conversation that then takes this home's place.
      voice={voice}
      voiceDock={
        <>
          <ConversationVoice sessionId={sessionId} />
          {secrets.panel}
        </>
      }
      // Docked as a conversation's composer is, where the pane is small (`conversation.css`).
      composerClassName="workspace-dock"
    />
  )
})

/**
 * A conversation in a pane: the transcript, and a composer docked at its
 * foot. The workspace's focus owner follows the field removed with a home;
 * this view does not focus or measure a second composer during that commit.
 */
export const Conversation = memo(function Conversation({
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
  const scrollRef = useRef<HTMLDivElement>(null)
  const conversationRef = useRef<HTMLDivElement>(null)
  const [jumpSlot, setJumpSlot] = useState<HTMLDivElement | null>(null)
  useLayoutEffect(() => {
    const conversation = conversationRef.current
    if (conversation && arrival) return playArrival(conversation, arrival, onArrivalDone)
  }, [arrival, onArrivalDone])

  return (
    // Its transcript and its composer are each a part of the pane to a drag's preview.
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
        />
        <div className="workspace-dock" data-split-keeps="foot">
          {given.own ? (
            <>
              <ChatTray key={sessionId} sessionId={sessionId} jumpSlot={setJumpSlot} />
              {isTaking ? (
                <>
                  <ConversationVoice sessionId={sessionId} />
                  <PendingModelSwitch sessionId={sessionId} />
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

/** The window's call, above the composer, when it talks to this conversation. */
function ConversationVoice({ sessionId }: { sessionId: string }) {
  // The call's light takes the colour of the agent the chat runs.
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

/** The docked composer, showing the model the session's next message is sent with. */
const DockComposer = memo(function DockComposer({ sessionId }: { sessionId: string }) {
  const model = useNextModel(sessionId)
  const models = useSessionModels(sessionId)
  const { send, changeModel } = useComposerActions(sessionId)
  const { draft, onTextChange } = useComposerText(sessionId)
  const stop = useStop(sessionId)
  const voice = useComposerVoice(sessionId)
  const access = useComposerAccess(sessionId)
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
  const unsendable = useUnsendable(draft, quotes.quotes, sessionId)
  const secrets = useSecretStep({
    sessionId,
    draft,
    attached: [...images.images, ...quotes.quotes],
    onSend: sendHeld
      ? undefined
      : (going) =>
          send({
            draft: going,
            imageIds: images.images.map((image) => image.id),
            quoteIds: quotes.quotes.map((quote) => quote.id),
          }),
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
        access={access}
        images={images}
        quotes={quotes}
        companions={<ComposerCompanions sessionId={sessionId} />}
        // In a conversation the field is a reply, and says so in fewer words than the home's question.
        placeholder={nothingSaid ? "Ask something…" : "Reply…"}
      />
    </>
  )
})

/**
 * The foot of a chat shared with the person, by what the share gives them:
 * Read only; a note its owner sees and its agent is never handed; a message
 * to its agent; or that their access ended. The owner's settings are not
 * offered, and a refused step leaves its words to send again.
 */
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
