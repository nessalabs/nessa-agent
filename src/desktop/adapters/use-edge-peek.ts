import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type RefObject,
} from "react"
import { inModal } from "../../dom/modal"
import {
  edgePeekHidden,
  stepEdgePeek,
  type EdgePeek,
  type EdgePeekEvent,
} from "../model/edge-peek"

const REVEAL_MS = 150
const HIDE_MS = 350
const HANDOFF_MS = 380

export function useEdgePeek(
  enabled: boolean,
  docked: boolean,
  surface?: RefObject<HTMLElement | null>,
) {
  const model = useRef<EdgePeek>(edgePeekHidden)
  const [state, setState] = useState<EdgePeek>(edgePeekHidden)
  const send = useCallback((event: EdgePeekEvent) => {
    const was = model.current
    const next = stepEdgePeek(was, event)
    model.current = next
    if (
      next.shown !== was.shown ||
      next.pending !== was.pending ||
      next.handedOff !== was.handedOff
    )
      setState(next)
  }, [])
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined)
  const pending = state.pending

  useEffect(() => {
    clearTimeout(timer.current)
    const due = {
      reveal: "reveal-due",
      hide: "hide-due",
      handoff: "handoff-due",
    } as const
    const delay = { reveal: REVEAL_MS, hide: HIDE_MS, handoff: HANDOFF_MS } as const
    if (pending) timer.current = setTimeout(() => send(due[pending]), delay[pending])
    return () => clearTimeout(timer.current)
  }, [pending, send])

  useEffect(() => {
    if (!enabled) send(docked ? "dock" : "dismiss")
  }, [enabled, docked, send])

  const ownsEscape = state.shown && state.pending !== "handoff"
  const owns = useRef(ownsEscape)
  useLayoutEffect(() => {
    owns.current = ownsEscape
  }, [ownsEscape])
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || !owns.current || event.defaultPrevented) return
      if (event.isComposing || inModal(event.target, surface?.current)) return
      event.preventDefault()
      event.stopPropagation()
      send("dismiss")
    }
    document.addEventListener("keydown", onKeyDown, true)
    return () => document.removeEventListener("keydown", onKeyDown, true)
  }, [send, surface])

  const inside = useRef({ pointer: false, focus: false })
  const held = useCallback(
    (part: "pointer" | "focus", now: boolean) => {
      const was = inside.current.pointer || inside.current.focus
      inside.current = { ...inside.current, [part]: now }
      const is = inside.current.pointer || inside.current.focus
      if (is && !was && enabled) send("enter")
      else if (!is && was) send("leave")
    },
    [enabled, send],
  )
  useEffect(() => {
    const press = () => send("press")
    const release = () => send("release")
    window.addEventListener("pointerdown", press, true)
    window.addEventListener("pointerup", release, true)
    window.addEventListener("pointercancel", release, true)
    window.addEventListener("blur", release)
    return () => {
      window.removeEventListener("pointerdown", press, true)
      window.removeEventListener("pointerup", release, true)
      window.removeEventListener("pointercancel", release, true)
      window.removeEventListener("blur", release)
    }
  }, [send])
  const pointerAt = useCallback(
    (now: boolean, event?: { buttons: number }) => {
      if (event) send(event.buttons === 0 ? "release" : "press")
      held("pointer", now)
    },
    [held, send],
  )
  const enter = useCallback(
    (event?: { buttons: number }) => pointerAt(true, event),
    [pointerAt],
  )
  const leave = useCallback(
    (event?: { buttons: number }) => pointerAt(false, event),
    [pointerAt],
  )
  const focusIn = useCallback(
    (event: { target: EventTarget }) => {
      if (event.target instanceof Element && event.target.matches(":focus-visible"))
        held("focus", true)
    },
    [held],
  )
  const focusOut = useCallback(
    (event: { currentTarget: Element; relatedTarget: EventTarget | null }) => {
      if (!event.currentTarget.contains(event.relatedTarget as Node | null))
        held("focus", false)
    },
    [held],
  )

  return useMemo(
    () => ({
      shown: state.shown,
      handingOff: state.pending === "handoff",
      handedOff: state.handedOff,
      enter,
      leave,
      holders: {
        onPointerEnter: enter,
        onPointerLeave: leave,
        onFocus: focusIn,
        onBlur: focusOut,
      },
    }),
    [state.shown, state.pending, state.handedOff, enter, leave, focusIn, focusOut],
  )
}

export type EdgePeekControls = ReturnType<typeof useEdgePeek>
