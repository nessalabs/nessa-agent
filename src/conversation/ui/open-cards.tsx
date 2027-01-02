import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react"
import { AlarmClock, Bell, ChevronRight, KeyRound, ListEnd, Pause, X } from "lucide-react"
import { MiniViewTile } from "@nessa-ui/react/mini-view"
import { useNow } from "../../clock"
import { isSaid, type AgentView, type Conversation } from "../model"
import { isTextMessage } from "../model/agent-view"
import { mostUrgentFirst, pillMark, waitsForPerson } from "../model/open-views"
import { leftOf, timeLeftText, type ViewClock } from "../model/view-timer"
import { initial } from "./agent-view"
import { ConversationQueue } from "./conversation-queue"
import { ConversationViews } from "./conversation-views"
import { OpenNessa } from "./open-nessa"
import { ShownBoundary } from "./shown-boundary"
import { TextMessagesIcon } from "./text-messages-icon"
import { useViewsInSight } from "./use-views-in-sight"
import "./open-cards.css"

const QUEUE = "queue"
const REST = "rest"
const EXIT_MS = 240
const UNDO_MS = 6_000
const SETTLED_MS = 1_800

function TimeLeft({ clock }: { clock: ViewClock }) {
  return timeLeftText(leftOf(clock, useNow(250)))
}

function TimerFace({ clock, label }: { clock: ViewClock; label: string | undefined }) {
  const rang = clock.state === "finished"
  return (
    <>
      <MiniViewTile tone="orange" className="open-card-tile">
        {rang ? (
          <Bell />
        ) : clock.state === "paused" ? (
          <Pause fill="currentColor" />
        ) : (
          <AlarmClock />
        )}
      </MiniViewTile>
      <b data-rang={rang || undefined}>
        {rang ? "Time’s up" : <TimeLeft clock={clock} />}
      </b>
      <span>{label}</span>
    </>
  )
}

function Face({ view }: { view: AgentView }) {
  if (view.clock) return <TimerFace clock={view.clock} label={view.timer?.label} />
  if (view.key)
    return (
      <>
        <MiniViewTile className="open-card-tile">
          <KeyRound />
        </MiniViewTile>
        <b className="open-card-who">{view.key.service}</b>
        <span className="open-card-state">Needs a key</span>
      </>
    )
  const to = view.message?.to ?? ""
  return (
    <>
      {isTextMessage(view) ? (
        <TextMessagesIcon className="open-card-app" aria-hidden="true" size={22} />
      ) : (
        <MiniViewTile tone="blue" className="open-card-tile">
          {initial(to)}
        </MiniViewTile>
      )}
      <b className="open-card-who">{to}</b>
      <span className="open-card-state">Not sent</span>
    </>
  )
}

function nameOf(view: AgentView): string {
  return view.timer?.label ?? view.key?.service ?? view.message?.to ?? "card"
}

function HidePill({ name, onHide }: { name: string; onHide: () => void }) {
  return (
    <button
      type="button"
      className="open-card-hide"
      aria-label={`Hide ${name}`}
      title="Hide"
      onClick={onHide}
    >
      <X aria-hidden="true" />
    </button>
  )
}

function QueueFace({ count }: { count: number }) {
  return (
    <>
      <MiniViewTile className="open-card-tile">
        <ListEnd />
      </MiniViewTile>
      <b>Queued</b>
      <span>{count === 1 ? "1 message" : `${count} messages`}</span>
    </>
  )
}

type OpenCardsProps = {
  conversation: Conversation
  gatewayAvailable: boolean
  chat: RefObject<HTMLElement | null>
  hidden: readonly string[]
  onHide: (mark: string) => void
  onOpenNessa?: (() => void) | undefined
  onReturnFocus: () => void
}

export function OpenCards(props: OpenCardsProps) {
  return (
    <ShownBoundary of={props.conversation} what="card" className="pt-1.5 pb-2.5">
      <Cards {...props} />
    </ShownBoundary>
  )
}

function Cards({
  conversation,
  gatewayAvailable,
  chat,
  hidden,
  onHide,
  onOpenNessa,
  onReturnFocus,
}: OpenCardsProps) {
  const now = useNow(1_000)
  const sight = useViewsInSight(chat)
  const [shown, setShown] = useState<string>()
  const [leaving, setLeaving] = useState<string>()
  const [still, setStill] = useState(false)
  const [hiding, setHiding] = useState(false)
  const place = useRef<HTMLDivElement>(null)
  const room = useRef<HTMLDivElement>(null)
  const openedBy = useRef<string>(undefined)

  const views = conversation.turns.flatMap((turn) =>
    turn.from === "assistant" ? (turn.views ?? []) : [],
  )
  const queued = conversation.remote?.pending.filter(isSaid).length ?? 0
  const away = mostUrgentFirst(
    views.filter(
      (view) =>
        waitsForPerson(view, now) &&
        sight.get(view.viewId) === "out" &&
        !hidden.includes(pillMark(view)),
    ),
  )
  const items: { id: string; face: ReactNode; view?: AgentView }[] = [
    ...away.map((view) => ({ id: view.viewId, face: <Face view={view} />, view })),
    ...(queued > 0 ? [{ id: QUEUE, face: <QueueFace count={queued} /> }] : []),
  ]
  const [first, ...rest] = items

  const card = views.find(({ viewId }) => viewId === shown)
  const settled = card !== undefined && !waitsForPerson(card, now)
  const open =
    shown === REST
      ? rest.length > 0
      : shown === QUEUE
        ? queued > 0
        : card !== undefined && sight.get(card.viewId) !== "in"
  const inRoom = open && shown !== QUEUE

  const giveFocusBack = useCallback(() => {
    const pills = place.current?.querySelectorAll<HTMLElement>("[data-pill]") ?? []
    const opener = [...pills].find((pill) => pill.dataset["pill"] === openedBy.current)
    const back = opener ?? pills[0]
    if (back) back.focus()
    else onReturnFocus()
  }, [onReturnFocus])

  const openFrom = (pill: string, id: string) => {
    openedBy.current = pill
    setShown(id)
  }

  const close = useCallback(
    (returnFocus: boolean) => {
      if (shown !== QUEUE) setLeaving(shown)
      setShown(undefined)
      if (returnFocus || room.current?.contains(document.activeElement)) giveFocusBack()
    },
    [shown, giveFocusBack],
  )

  const hide = (view: AgentView) => {
    onHide(pillMark(view))
    if (shown === view.viewId) close(false)
    setHiding(true)
  }

  useEffect(() => {
    if (!hiding) return
    setHiding(false)
    giveFocusBack()
  }, [hiding, giveFocusBack])

  useEffect(() => {
    if (shown !== undefined && !open) close(false)
  }, [shown, open, close])

  useEffect(() => {
    if (leaving === undefined) return
    const done = setTimeout(() => setLeaving(undefined), EXIT_MS)
    return () => clearTimeout(done)
  }, [leaving])

  const undoable = card?.clock?.state === "cancelled"
  useEffect(() => {
    if (!settled) return
    const done = setTimeout(
      () => close(document.activeElement === document.body),
      undoable ? UNDO_MS : SETTLED_MS,
    )
    return () => clearTimeout(done)
  }, [settled, undoable, close])

  useEffect(() => {
    if (!inRoom) return
    const outside = (event: PointerEvent) => {
      if (place.current?.contains(event.target as Node)) return
      setStill(false)
      close(false)
    }
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented || event.isComposing) return
      event.preventDefault()
      setStill(true)
      close(true)
    }
    document.addEventListener("pointerdown", outside)
    document.addEventListener("keydown", escape)
    return () => {
      document.removeEventListener("pointerdown", outside)
      document.removeEventListener("keydown", escape)
    }
  }, [inRoom, close])

  const drawnId = inRoom ? shown : leaving
  const drawn = views.find(({ viewId }) => viewId === drawnId)
  const othersShown = open && shown !== first?.id
  const [second, ...third] = rest
  const showOthers = () =>
    othersShown || !second
      ? close(false)
      : openFrom(REST, third.length > 0 ? REST : second.id)

  return (
    <div
      ref={place}
      className="open-cards"
      onClickCapture={({ detail }) => setStill(detail === 0)}
    >
      <div
        ref={room}
        className="open-cards-room"
        data-open={inRoom || undefined}
        data-still={still || undefined}
        inert={!inRoom}
      >
        <div>
          {drawn ? (
            <div className="open-cards-pad">
              <OpenNessa value={onOpenNessa}>
                <ConversationViews
                  conversation={conversation}
                  views={[drawn]}
                  gatewayAvailable={gatewayAvailable}
                />
              </OpenNessa>
            </div>
          ) : drawnId === REST ? (
            <div className="open-cards-pad">
              <ul className="open-cards-list" aria-label="Also open in this chat">
                {rest.map(({ id, face, view }) => (
                  <li key={id}>
                    <button
                      type="button"
                      onClick={() => {
                        openFrom(REST, id)
                        giveFocusBack()
                      }}
                    >
                      {face}
                      {view ? null : <ChevronRight aria-hidden="true" />}
                    </button>
                    {view ? (
                      <HidePill name={nameOf(view)} onHide={() => hide(view)} />
                    ) : null}
                  </li>
                ))}
              </ul>
            </div>
          ) : null}
        </div>
      </div>
      {first ? (
        <div className="open-cards-row" role="group" aria-label="Still open in this chat">
          <div
            key={first.id}
            className="open-card-pill"
            data-open={(open && shown === first.id) || undefined}
          >
            <button
              type="button"
              className="open-card-opens"
              data-pill={first.id}
              aria-expanded={open && shown === first.id}
              onClick={() =>
                open && shown === first.id ? close(false) : openFrom(first.id, first.id)
              }
            >
              {first.face}
            </button>
            {first.view ? (
              <HidePill
                name={nameOf(first.view)}
                onHide={() => first.view && hide(first.view)}
              />
            ) : null}
          </div>
          {rest.length > 0 ? (
            <button
              type="button"
              className="open-card-pill open-card-count"
              data-pill={REST}
              aria-label={`${rest.length} more`}
              aria-expanded={othersShown}
              onClick={showOthers}
            >
              +{rest.length}
            </button>
          ) : null}
        </div>
      ) : null}
      {open && shown === QUEUE ? (
        <ConversationQueue
          conversation={conversation}
          gatewayAvailable={gatewayAvailable}
          onClose={() => close(false)}
          onReturnFocus={giveFocusBack}
        />
      ) : null}
    </div>
  )
}
