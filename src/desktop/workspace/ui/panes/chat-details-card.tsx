import { useEffect, useLayoutEffect, useRef, useState } from "react"
import { closeChatDetails } from "../../adapters/store/commands"
import { useWorkspaceDispatch } from "../../adapters/store/hooks"
import type { ChatDetailsCard as Card } from "../../model/chat-details"
import { ChatContext } from "../chrome/chat-context"
import "./chat-details-card.css"

const composerGap = 12
const headerGap = 2

export function cardPlace(
  pane: DOMRect,
  header: DOMRect | undefined,
  composer: DOMRect | undefined,
): { top: number; maxHeight: number } {
  const top = Math.max(0, header ? header.bottom - pane.top : 0) + headerGap
  const floor = (composer ? composer.top - pane.top : pane.height) - composerGap
  return { top, maxHeight: Math.max(0, floor - top) }
}

export function ChatDetailsCard({
  id,
  sessionId,
  card,
}: {
  id: string
  sessionId: string
  card: Card | null
}) {
  const [shown, setShown] = useState(card)
  if (card && card !== shown) setShown(card)
  const open = card !== null
  const ref = useRef<HTMLDivElement>(null)
  const scrollRef = useRef<HTMLDivElement>(null)
  const [place, setPlace] = useState<{ top: number; maxHeight: number } | null>(null)
  const [moreBelow, setMoreBelow] = useState(false)
  const dispatch = useWorkspaceDispatch()

  useLayoutEffect(() => {
    const node = ref.current
    const pane = node?.parentElement
    if (!open || !node || !pane) return
    const header = node
      .closest(".workspace-pane")
      ?.querySelector(".workspace-pane-header")
    const measure = () => {
      const composer = pane.querySelector(".desktop-composer")
      setPlace(
        cardPlace(
          pane.getBoundingClientRect(),
          header?.getBoundingClientRect(),
          composer?.getBoundingClientRect(),
        ),
      )
      const scroll = scrollRef.current
      if (scroll)
        setMoreBelow(scroll.scrollHeight - scroll.scrollTop - scroll.clientHeight > 2)
    }
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(pane)
    const composer = pane.querySelector(".desktop-composer")
    if (composer) observer.observe(composer)
    const content = scrollRef.current?.firstElementChild
    if (content) observer.observe(content)
    return () => observer.disconnect()
  }, [open, sessionId])

  useEffect(() => {
    if (!open) return
    const pane = ref.current?.closest(".workspace-pane")
    const button = () =>
      pane?.querySelector<HTMLElement>("[data-chat-context-button]") ?? null
    const onPointer = (event: PointerEvent) => {
      const target = event.target as Node | null
      if (!target || ref.current?.contains(target) || button()?.contains(target)) return
      dispatch(closeChatDetails())
    }
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented) return
      event.preventDefault()
      dispatch(closeChatDetails())
      button()?.focus()
    }
    document.addEventListener("pointerdown", onPointer, true)
    document.addEventListener("keydown", onKey)
    return () => {
      document.removeEventListener("pointerdown", onPointer, true)
      document.removeEventListener("keydown", onKey)
    }
  }, [open, dispatch])

  useEffect(() => {
    if (open) return
    let live = true
    const running = ref.current?.getAnimations?.() ?? []
    void Promise.allSettled(running.map((animation) => animation.finished)).then(() => {
      if (live) setShown(null)
    })
    return () => {
      live = false
    }
  }, [open])

  if (!shown) return null
  return (
    <div
      ref={ref}
      id={id}
      role="dialog"
      aria-label="Chat details"
      className="chat-details-card"
      data-chat-details-card=""
      data-state={open ? "open" : "closed"}
      data-instant={shown.instant || undefined}
      data-more-below={moreBelow || undefined}
      inert={!open}
      style={
        place ? { top: place.top, maxHeight: place.maxHeight } : { visibility: "hidden" }
      }
    >
      <div
        ref={scrollRef}
        className="chat-details-card-scroll"
        style={place ? { maxHeight: place.maxHeight } : undefined}
        onScroll={(event) => {
          const scroll = event.currentTarget
          setMoreBelow(scroll.scrollHeight - scroll.scrollTop - scroll.clientHeight > 2)
        }}
      >
        <ChatContext sessionId={sessionId} />
      </div>
    </div>
  )
}
