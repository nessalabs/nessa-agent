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
import { reducedMotion } from "../../../adapters/motion-preference"
import { useRememberedTranscript } from "../../adapters/store/remembered-session"
import { noSighting, sightPlan, type PlanSighting } from "../../model/plan-sighting"
import "./plan-in-chat.css"

const FOLDED_STEPS = 5
const SEEN_HEIGHT = 48
const THRESHOLDS = Array.from({ length: 21 }, (_, step) => step / 20)

type Track = (card: HTMLElement) => () => void

interface Sight {
  readonly sighting: PlanSighting
  readonly reveal: () => boolean
}

const TrackContext = createContext<Track | null>(null)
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
    observer: IntersectionObserver
  } | null>(null)
  const counter = useRef(0)

  const track = useCallback<Track>((element) => {
    shown.current?.observer.disconnect()
    const card = ++counter.current
    const observer = new IntersectionObserver(
      (entries) => {
        const entry = entries.at(-1)
        if (entry) dispatch({ kind: "observed", card, inView: seenEnough(entry) })
      },
      { threshold: THRESHOLDS },
    )
    observer.observe(element)
    shown.current = { element, card, observer }
    dispatch({ kind: "drawn", card })
    return () => {
      observer.disconnect()
      if (shown.current?.card !== card) return
      shown.current = null
      dispatch({ kind: "gone", card })
    }
  }, [])

  useEffect(() => () => shown.current?.observer.disconnect(), [])

  const reveal = useCallback(() => {
    const element = shown.current?.element
    if (!element?.isConnected) return false
    element.scrollIntoView({
      block: "nearest",
      behavior: reducedMotion() ? "auto" : "smooth",
    })
    return true
  }, [])

  const sight = useMemo(() => ({ sighting, reveal }), [sighting, reveal])
  return (
    <TrackContext.Provider value={track}>
      <SightContext.Provider value={sight}>{children}</SightContext.Provider>
    </TrackContext.Provider>
  )
}

export function usePlanSight(): Sight {
  return useContext(SightContext)
}

export function PlanInChat({ sessionId }: { sessionId: string }) {
  const plan = useRememberedTranscript(sessionId)?.plan
  const track = useContext(TrackContext)
  const attach = useCallback(
    (element: HTMLDivElement | null) => (element && track ? track(element) : undefined),
    [track],
  )
  if (!plan) return null
  return (
    <div className="workspace-plan" data-plan-in-chat="" ref={attach}>
      <PlanSteps steps={plan.steps} running={plan.running} fold={FOLDED_STEPS} />
    </div>
  )
}
