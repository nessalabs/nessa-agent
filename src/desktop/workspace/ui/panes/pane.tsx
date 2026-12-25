import {
  memo,
  useCallback,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import { hasNativeHost } from "../../../../host"
import {
  openBrowserTab,
  sendMessage,
  toggleChatDetails,
} from "../../adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../adapters/store/hooks"
import {
  selectChatDetailsCard,
  selectFocusedPaneKey,
  selectPaneSession,
} from "../../adapters/store/selectors"
import { FrontPaneContext } from "../../../ui/composer-field"
import type { ComposerSelection } from "../../application/workspace-state"
import { usePaneRecord } from "../../adapters/store/remembered-session"
import { settleOnReshape } from "../../adapters/dom/home-shape"
import { retireHomeFocus } from "../../adapters/dom/focus"
import { FocusedSliver, PaneFocusMark } from "./pane-focus-mark"
import { captureArrival, type Arrival } from "../../adapters/dom/arrival"
import { usePictureInConversationsPreference } from "../../../adapters/window-preferences"
import type { PaneFrame } from "../../../split-panes"
import type { PanePlacement } from "../../../split-panes/model/pane-sizing"
import { Conversation, PaneHome } from "./conversation"
import { ChatDetailsHost } from "./chat-details-host"
import { PaneHeader } from "./pane-header"
import { useFilledAfterFirstPaint } from "./use-filled-after-first-paint"
import { usePaneFocus } from "./use-pane-focus"

/**
 * One pane: its header, and a new session's home or a conversation. It
 * subscribes to which session it shows. Focus is a mark on the article
 * (`PaneFocusMark`), so a click that moves it does not render this pane; the
 * session's own content is read further down, so a reply streaming here
 * renders this pane's transcript and nothing else.
 *
 * A session or another pane carried over it (`split-panes/adapters/dom/drag.ts`)
 * lands by zone: a side splits, the middle opens in place or swaps. Sending a
 * new session's first message replaces its home with the conversation; the
 * workspace's focus owner follows the removed field.
 *
 * Its header's chat details button opens a card under it, inside the chat,
 * ending above the composer. It is this pane's: it stays as the pane shows
 * another chat, and shows that chat's.
 */
export const Pane = memo(function Pane({
  placement,
  frame,
  multi,
  heldSession,
}: {
  placement: PanePlacement
  /** What the grid puts on the pane's root: where it is placed, and its names (`SplitPanes`). */
  frame: PaneFrame
  multi: boolean
  /** The session a closed pane's box was painted with, until that box goes. */
  heldSession?: string
}) {
  const key = placement.key
  const dispatch = useWorkspaceDispatch()
  const store = useWorkspaceStore()
  const focusHandlers = usePaneFocus(key)
  const inFront = useCallback(
    () => selectFocusedPaneKey(store.getState()) === key,
    [store, key],
  )
  const liveSession = useWorkspaceSelector((state) => selectPaneSession(state, key)) ?? ""
  const sessionId = liveSession || heldSession || ""
  // The layout selector waits a frame when the column count changes, so this
  // pane hears the record disappear before it is told the id to keep. The id
  // it was showing covers that frame.
  const shownId = useRef(sessionId)
  if (sessionId) shownId.current = sessionId
  const id = sessionId || shownId.current
  const record = usePaneRecord(id, liveSession)
  const sessionTitle = record.session?.title
  const listed = sessionTitle !== undefined
  const showHome = record.home
  const [headingVisible, setHeadingVisible] = useState(false)
  const card = useWorkspaceSelector((state) => selectChatDetailsCard(state, key))
  const contextId = useId()
  const contextAvailable = listed && !showHome
  const contextShown = card !== null && contextAvailable
  const context = useMemo(
    () => ({
      available: contextAvailable,
      shown: contextShown,
      id: contextId,
      onToggle: () => dispatch(toggleChatDetails({ pane: key, instant: false })),
    }),
    [contextAvailable, contextShown, contextId, dispatch, key],
  )
  const filled = useFilledAfterFirstPaint()

  const homeRef = useRef<HTMLDivElement>(null)
  const [arriving, setArriving] = useState<{
    sessionId: string
    from: Arrival
  } | null>(null)
  if (arriving && arriving.sessionId !== id) setArriving(null)
  const arrival = arriving?.sessionId === id ? arriving.from : null
  const finishArrival = useCallback(() => setArriving(null), [])
  // The session shown now, for the callbacks below: they keep their identity
  // for the pane's life, so the memoised home and conversation they are
  // handed render only for what they show, never because this pane did.
  const shownRef = useRef(id)
  shownRef.current = id
  const sendFromHome = useCallback(
    (shown: string, selection: ComposerSelection) => {
      if (selectPaneSession(store.getState(), key) !== shown) return
      const home = homeRef.current
      const from = captureArrival(home)
      const restoreFocus = retireHomeFocus(
        home,
        () =>
          shownRef.current === shown &&
          homeRef.current === home &&
          selectPaneSession(store.getState(), key) === shown,
      )
      setArriving(from ? { sessionId: shown, from } : null)
      void dispatch(
        sendMessage({
          sessionId: shown,
          initiator: "person",
          selection,
        }),
      ).then((outcome) => {
        if (outcome === "not-asked" || outcome === "too-long") {
          restoreFocus()
          setArriving((current) => (current?.from === from ? null : current))
        }
      })
    },
    [dispatch, key, store],
  )
  // A new session's home settles when its pane changes its shape, not as it appears.
  const homeShown = filled && showHome
  useLayoutEffect(() => {
    const home = homeRef.current
    if (!homeShown || !home) return
    return settleOnReshape(home)
  }, [homeShown, id])
  const [picture] = usePictureInConversationsPreference()
  const pictured = picture === "on"
  return (
    <article
      className="workspace-pane workspace-session-pane"
      {...frame}
      aria-label={sessionTitle ?? (showHome ? "New chat" : "Empty pane")}
      {...focusHandlers}
    >
      <PaneFocusMark paneKey={key} multi={multi} />
      {pictured && filled && listed && !showHome ? <FocusedSliver paneKey={key} /> : null}
      <PaneHeader
        pane={key}
        sessionId={id}
        multi={multi}
        titleShown={listed && !headingVisible}
        context={context}
        openBrowser={hasNativeHost() ? () => dispatch(openBrowserTab(id)) : undefined}
      />
      <div
        className="workspace-pane-body"
        data-split-through
        data-details={contextShown || undefined}
      >
        <FrontPaneContext value={inFront}>
          {!filled ? null : showHome ? (
            <div
              key={`home-${id}`}
              ref={homeRef}
              className="workspace-pane-home"
              data-split-keeps="middle"
            >
              <PaneHome sessionId={id} onSend={sendFromHome} greets={!multi} />
            </div>
          ) : null}
          {filled && listed ? (
            <Conversation
              key={id}
              sessionId={id}
              onHeadingVisible={setHeadingVisible}
              arrival={arrival}
              onArrivalDone={finishArrival}
            />
          ) : null}
        </FrontPaneContext>
        {filled && contextAvailable ? (
          <ChatDetailsHost id={contextId} sessionId={id} card={card} />
        ) : null}
      </div>
    </article>
  )
})
