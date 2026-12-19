import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useReducer,
  useRef,
  type ReactNode,
} from "react"
import { PlanSteps } from "@nessa-ui/react/plan-steps"
import { useRememberedTranscript } from "../../adapters/store/remembered-session"
import { noSighting, sightPlan, type PlanSighting } from "../../model/plan-sighting"
import "./plan-in-chat.css"

const FOLDED_STEPS = 5
const SEEN_HEIGHT = 48
const NEAR_SHARE = 0.5

type Travel = (row: HTMLElement) => void

interface Channel {
  readonly track: (card: HTMLElement) => () => void
  readonly travelWith: (travel: Travel | null) => void
}

interface Sight {
  readonly sighting: PlanSighting
  readonly reveal: () => boolean
}

const ChannelContext = createContext<Channel | null>(null)
const SightContext = createContext<Sight>({ sighting: noSighting, reveal: () => false })

function seenEnough(entry: IntersectionObserverEntry): boolean {
  return (
    entry.isIntersecting &&
    entry.intersectionRect.height >=
      Math.min(entry.boundingClientRect.height, SEEN_HEIGHT)
  )
}

function scrollRoot(element: HTMLElement): HTMLElement | null {
  for (let at = element.parentElement; at; at = at.parentElement) {
    const overflow = getComputedStyle(at).overflowY
    if (overflow === "auto" || overflow === "scroll") return at
  }
  return null
}

export function PlanSightingProvider({ children }: { children: ReactNode }) {
  const [sighting, dispatch] = useReducer(sightPlan, noSighting)
  const shown = useRef<{
    element: HTMLElement
    card: number
    stop: () => void
  } | null>(null)
  const counter = useRef(0)
  const traveler = useRef<Travel | null>(null)

  const channel = useMemo<Channel>(
    () => ({
      track(element) {
        shown.current?.stop()
        const card = ++counter.current
        let seenAt = -1
        let sight: IntersectionObserver | null = null
        let inView: boolean | null = null
        let near: boolean | null = null
        const report = () => {
          if (inView === null || near === null) return
          dispatch({
            kind: "observed",
            card,
            place: inView ? "seen" : near ? "near" : "far",
          })
        }
        const root = scrollRoot(element)
        const frame = root ?? element.ownerDocument.documentElement
        let nearby: IntersectionObserver | null = null
        let band = -1
        const watchNear = (height: number) => {
          const margin = Math.round(height * NEAR_SHARE)
          if (margin === band) return
          band = margin
          nearby?.disconnect()
          nearby = new IntersectionObserver(
            (entries) => {
              const entry = entries.at(-1)
              if (!entry) return
              near = entry.isIntersecting
              report()
            },
            { root, rootMargin: `${margin}px 0px ${margin}px 0px`, threshold: 0 },
          )
          nearby.observe(element)
        }
        const framed = new ResizeObserver(() => watchNear(frame.clientHeight))
        watchNear(frame.clientHeight)
        framed.observe(frame)
        const watch = (height: number) => {
          const at = height > 0 ? Math.min(1, SEEN_HEIGHT / height) : 1
          if (at === seenAt) return
          seenAt = at
          sight?.disconnect()
          sight = new IntersectionObserver(
            (entries) => {
              const entry = entries.at(-1)
              if (!entry) return
              inView = seenEnough(entry)
              report()
            },
            { threshold: [0, Math.max(0, at - 0.001), at, 1] },
          )
          sight.observe(element)
        }
        const sized = new ResizeObserver((entries) => {
          const entry = entries.at(-1)
          if (entry) watch(entry.borderBoxSize[0]?.blockSize ?? entry.contentRect.height)
        })
        watch(element.getBoundingClientRect().height)
        sized.observe(element)
        const stop = () => {
          sized.disconnect()
          framed.disconnect()
          sight?.disconnect()
          nearby?.disconnect()
        }
        shown.current = { element, card, stop }
        dispatch({ kind: "drawn", card })
        return () => {
          stop()
          if (shown.current?.card !== card) return
          shown.current = null
          dispatch({ kind: "gone", card })
        }
      },
      travelWith(travel) {
        traveler.current = travel
      },
    }),
    [],
  )

  useEffect(() => () => shown.current?.stop(), [])

  const reveal = useCallback(() => {
    const element = shown.current?.element
    const travel = traveler.current
    if (!element?.isConnected || !travel) return false
    travel(element)
    element.focus({ preventScroll: true })
    return true
  }, [])

  const sight = useMemo(() => ({ sighting, reveal }), [sighting, reveal])
  return (
    <ChannelContext.Provider value={channel}>
      <SightContext.Provider value={sight}>{children}</SightContext.Provider>
    </ChannelContext.Provider>
  )
}

export function usePlanSight(): Sight {
  return useContext(SightContext)
}

export function useTravelToPlan(travel: Travel) {
  const channel = useContext(ChannelContext)
  useEffect(() => {
    if (!channel) return
    channel.travelWith(travel)
    return () => channel.travelWith(null)
  }, [channel, travel])
}

export function PlanInChat({
  sessionId,
  executionId,
}: {
  sessionId: string
  executionId: string
}) {
  const transcript = useRememberedTranscript(sessionId)
  const live = transcript?.plan?.executionId === executionId ? transcript.plan : undefined
  const plan = live ?? transcript?.plans?.find((each) => each.executionId === executionId)
  const channel = useContext(ChannelContext)
  const tracked = live !== undefined && channel !== null
  const attach = useCallback(
    (element: HTMLDivElement | null) =>
      element && tracked && channel ? channel.track(element) : undefined,
    [channel, tracked],
  )
  if (!plan || plan.steps.length === 0) return null
  return (
    <div
      className="workspace-plan"
      data-plan-in-chat={executionId}
      data-plan-live={live ? "" : undefined}
      ref={attach}
      role="group"
      aria-label="Plan"
      tabIndex={-1}
    >
      <PlanSteps steps={plan.steps} running={plan.running} fold={FOLDED_STEPS} />
    </div>
  )
}
