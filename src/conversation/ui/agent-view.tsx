import {
  MiniView,
  MiniViewAction,
  MiniViewNote,
  MiniViewTile,
} from "@nessa-ui/react/mini-view"
import { Undo2 } from "lucide-react"
import { useId, useRef, useState, type ReactNode } from "react"
import {
  endedDetail,
  type AgentView,
  type AgentViewAction,
  type MessageDraft,
} from "../model/agent-view"
import { sendingSaid } from "../model/sending"
import type { TimerPress } from "../model/view-timer"
import { useMessageEdit } from "./message-edits"
import { useRecipient } from "./use-recipient"
import { useSending } from "./use-sending"
import { TimerCard } from "./timer-card"
import { KeyAskCard } from "./key-ask"
import { NumberCard } from "./number-card"
import { PageCard } from "./page-card"
import { PullChecksCard } from "./pull-checks-card"
import { ViewActions } from "./view-actions"
import { FlightCard } from "./flight-card"
import { WeatherCard } from "./weather-card"
import "./agent-view.css"

export const initial = (name: string): string =>
  [...name.replace(/^[^\p{L}\p{N}]+/u, "")][0]?.toLocaleUpperCase() ?? "·"

type MessageCardProps = {
  view: AgentView
  pressing?: string
  disabled: boolean
  editable: boolean
  onPress: (action: AgentViewAction, turnId: string, words?: string) => void
}

function MessageCard({
  view,
  draft,
  pressing,
  disabled,
  editable,
  sessionId,
  onPress,
}: MessageCardProps & { draft: MessageDraft; sessionId?: string }) {
  const { name, address, note, picture } = useRecipient(draft)
  const [broken, setBroken] = useState<string>()
  const whose = note === undefined ? address : `${address} · ${note}`
  const { message, type, putBack, press } = useMessageEdit(view)
  const sending = useSending(view)
  const isSending = sending.now?.kind === "sending"
  const isSent = sending.now?.kind === "sent"
  const isGone = isSending || isSent
  const field = useRef<HTMLTextAreaElement>(null)
  const problemId = useId()
  const undoable = message.edited && !message.changedUnder
  const problem = message.tooLong
    ? "This message is too long to send"
    : message.changedUnder
      ? "The message changed"
      : isSent && pressing !== undefined
        ? undefined
        : sendingSaid(sending.now)
  const tile = (
    <span className="agent-view-face">
      <MiniViewTile tone="blue" className="agent-view-tile">
        {picture === undefined || picture === broken ? (
          initial(name)
        ) : (
          <img src={picture} alt="" onError={() => setBroken(picture)} />
        )}
      </MiniViewTile>
    </span>
  )
  if (view.state !== "open") {
    const ended = endedDetail(view, draft.text)
    return (
      <MiniViewNote
        data-view={view.viewId}
        data-view-state={view.state}
        className="agent-view-card"
        leading={tile}
        title={
          <span className="agent-view-title" title={name}>{`Message to ${name}`}</span>
        }
        detail={
          <>
            {whose === undefined ? null : (
              <span className="agent-view-title" title={whose}>
                {whose}
              </span>
            )}
            <span className="agent-view-sent" title={ended}>
              {ended}
            </span>
          </>
        }
      />
    )
  }
  const sends = view.actions?.find((action) => action.sends)
  const choose = async (action: AgentViewAction) => {
    if (action.sends && sessionId !== undefined) {
      const ended = await sending.send(sessionId, message.words ?? draft.text)
      if (ended.kind !== "sent") return
      onPress(action, press(), ended.text === draft.text ? undefined : ended.text)
      return
    }
    onPress(action, press(), message.words)
  }
  const takeTheirs = () => {
    putBack()
    field.current?.focus()
  }
  return (
    <MiniView
      label={`Message to ${name}`}
      data-view={view.viewId}
      data-view-state={view.state}
      className="agent-view-card agent-view"
    >
      <header className="agent-view-to">
        {tile}
        <span className="agent-view-name nessa-text-4">
          <span className="agent-view-person" title={name}>
            {name}
          </span>
          {whose === undefined ? null : (
            <span className="agent-view-subject">{whose}</span>
          )}
          {draft.subject === undefined ? null : (
            <span className="agent-view-subject">{draft.subject}</span>
          )}
        </span>
        {editable ? (
          <MiniViewAction
            size="round"
            emphasis="quiet"
            label="Undo changes"
            title="Undo changes"
            className="agent-view-undo"
            data-idle={!undoable || undefined}
            disabled={!undoable || isGone || pressing !== undefined}
            onClick={takeTheirs}
          >
            <Undo2 />
          </MiniViewAction>
        ) : null}
      </header>
      <div className="agent-view-words" data-text={message.text}>
        <textarea
          ref={field}
          aria-label={`Message to ${name}`}
          aria-describedby={problem === undefined ? undefined : problemId}
          placeholder="Write a message"
          rows={1}
          readOnly={!editable || isGone || pressing !== undefined}
          value={sending.now?.kind === "sent" ? sending.now.text : message.text}
          onChange={(event) => type(event.target.value)}
        />
      </div>
      {problem === undefined ? null : (
        <div className="agent-view-problem nessa-text-3">
          <p id={problemId} role="status">
            {problem}
          </p>
          {message.changedUnder ? (
            <MiniViewAction
              size="small"
              emphasis="quiet"
              disabled={pressing !== undefined}
              onClick={takeTheirs}
            >
              Use the new one
            </MiniViewAction>
          ) : null}
        </div>
      )}
      <ViewActions
        actions={view.actions}
        pressing={isSending ? sends?.id : pressing}
        only={isSent ? sends?.id : undefined}
        disabled={disabled || !message.sendable}
        onChoose={(action) => void choose(action)}
      />
    </MiniView>
  )
}

export function AgentViewCard({
  view,
  pressing,
  disabled = false,
  editable = true,
  sessionId,
  opensPage = true,
  giving,
  onPress,
  onTimer,
}: Omit<MessageCardProps, "disabled" | "editable"> & {
  disabled?: boolean
  editable?: boolean
  sessionId?: string
  opensPage?: boolean
  giving?: ReactNode
  onTimer: (press: TimerPress) => Promise<void>
}) {
  if (view.kind === "timer" && view.timer)
    return (
      <TimerCard view={view} facts={view.timer} disabled={disabled} onTimer={onTimer} />
    )
  if (view.key) return <KeyAskCard view={view} ask={view.key} giving={giving} />
  if (view.checks)
    return <PullChecksCard view={view} pull={view.checks} sessionId={sessionId} />
  if (view.figure) return <NumberCard viewId={view.viewId} figure={view.figure} />
  if (view.weather) return <WeatherCard view={view} weather={view.weather} />
  if (view.flight) return <FlightCard view={view} flight={view.flight} />
  if (view.page?.file)
    return (
      <PageCard
        view={view}
        page={view.page}
        file={view.page.file}
        sessionId={sessionId}
        opensPage={opensPage}
        pressing={pressing}
        disabled={disabled}
        onPress={onPress}
      />
    )
  if (view.kind !== "message" || !view.message)
    return <p className="agent-view-fallback">{view.fallback}</p>
  return (
    <MessageCard
      view={view}
      draft={view.message}
      pressing={pressing}
      disabled={disabled}
      editable={editable}
      sessionId={sessionId}
      onPress={onPress}
    />
  )
}
