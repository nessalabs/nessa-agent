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
        const watch = (height: number) => {
          const at = height > 0 ? Math.min(1, SEEN_HEIGHT / height) : 1
          if (at === seenAt) return
          seenAt = at
          sight?.disconnect()
          sight = new IntersectionObserver(
            (entries) => {
              const entry = entries.at(-1)
              if (entry) dispatch({ kind: "observed", card, inView: seenEnough(entry) })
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
          sight?.disconnect()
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
  const plan = useRememberedTranscript(sessionId)?.plan
  const channel = useContext(ChannelContext)
  const shows = plan?.executionId === executionId
  const attach = useCallback(
    (element: HTMLDivElement | null) =>
      element && channel ? channel.track(element) : undefined,
    [channel],
  )
  if (!plan || !shows) return null
  return (
    <div
      className="workspace-plan"
      data-plan-in-chat=""
      ref={attach}
      role="group"
      aria-label="Plan"
      tabIndex={-1}
    >
      <PlanSteps steps={plan.steps} running={plan.running} fold={FOLDED_STEPS} />
    </div>
  )
}
