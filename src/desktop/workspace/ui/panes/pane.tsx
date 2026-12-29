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
  selectSideChatId,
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
import { SideChat } from "./side-chat"
import { useFilledAfterFirstPaint } from "./use-filled-after-first-paint"
import { usePaneFocus } from "./use-pane-focus"

export const Pane = memo(function Pane({
  placement,
  frame,
  multi,
  heldSession,
}: {
  placement: PanePlacement
  frame: PaneFrame
  multi: boolean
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
  const shownId = useRef(sessionId)
  if (sessionId) shownId.current = sessionId
  const id = sessionId || shownId.current
  const record = usePaneRecord(id, liveSession)
  const sessionTitle = record.session?.title
  const listed = sessionTitle !== undefined
  const showHome = record.home
  const sideChatId = useWorkspaceSelector((state) => selectSideChatId(state, id))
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
        data-side-chat={(filled && listed && sideChatId !== undefined) || undefined}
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
          {filled && listed && sideChatId !== undefined ? (
            <SideChat key={sideChatId} sessionId={id} sideChatId={sideChatId} />
          ) : null}
        </FrontPaneContext>
        {filled && contextAvailable ? (
          <ChatDetailsHost id={contextId} sessionId={id} card={card} />
        ) : null}
      </div>
    </article>
  )
})
