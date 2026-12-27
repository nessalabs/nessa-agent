import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type RefObject,
} from "react"
import { turnShown } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectTurnAsked } from "../../adapters/store/selectors"
import { messageAt } from "../../model/message-turn"
import type { Message } from "../../model/transcript"

const none: readonly string[] = []
const markTime = 1600
const context = 0.2

type Found = { readonly keys: readonly string[] }

export type VisitNote = "finding" | "missing" | null

const rowOf = (scroller: HTMLElement, key: string) =>
  scroller.querySelector<HTMLElement>(`[data-virtual-row][data-key="${CSS.escape(key)}"]`)

export function useTurnVisit({
  sessionId,
  rows,
  loaded,
  earlier,
  reading,
  readEarlier,
  travel,
  scrollRef,
}: {
  sessionId: string
  rows: readonly Message[]
  loaded: boolean
  earlier: string | null
  reading: boolean
  readEarlier: () => void
  travel: (to: "end" | HTMLElement, context?: number) => void
  scrollRef: RefObject<HTMLElement | null>
}): { readonly keep: readonly string[]; readonly note: VisitNote } {
  const dispatch = useWorkspaceDispatch()
  const asked = useWorkspaceSelector((state) => selectTurnAsked(state, sessionId))
  const target = asked && loaded ? messageAt(rows, asked.place)?.id : undefined
  const [found, setFound] = useState<Found>({ keys: none })
  const tried = useRef<{ asked: typeof asked; edge: string | null }>({
    asked: null,
    edge: null,
  })
  const [stuck, setStuck] = useState<typeof asked>(null)

  useEffect(() => {
    if (!asked || !loaded) return
    if (target !== undefined) {
      setFound({ keys: [target] })
      dispatch(turnShown({ asked }))
      return
    }
    if (reading) return
    const again = tried.current.asked === asked && tried.current.edge === earlier
    if (earlier === null || again) {
      setStuck(asked)
      return
    }
    tried.current = { asked, edge: earlier }
    readEarlier()
  }, [asked, target, loaded, earlier, reading, readEarlier, dispatch])

  const leave = useCallback(() => {
    if (asked) dispatch(turnShown({ asked }))
  }, [asked, dispatch])
  useEffect(() => {
    const scroller = scrollRef.current
    if (!asked || !scroller) return
    const signs = ["pointerdown", "touchstart", "wheel", "keydown"] as const
    for (const sign of signs) scroller.addEventListener(sign, leave, { passive: true })
    return () => {
      for (const sign of signs) scroller.removeEventListener(sign, leave)
    }
  }, [asked, leave, scrollRef])

  useLayoutEffect(() => {
    const scroller = scrollRef.current
    const key = found.keys[0]
    if (key === undefined || !scroller) return
    const row = rowOf(scroller, key)
    if (!row) return
    travel(row, context)
    row.dataset.linked = ""
    const view = scroller.ownerDocument.defaultView ?? window
    const over = view.setTimeout(() => setFound({ keys: none }), markTime)
    return () => {
      view.clearTimeout(over)
      delete row.dataset.linked
    }
  }, [found, scrollRef, travel])

  const note =
    !asked || !loaded || target !== undefined
      ? null
      : stuck === asked
        ? "missing"
        : "finding"
  useLayoutEffect(() => {
    if (note !== null) travel("end")
  }, [note, travel])
  return { keep: found.keys, note }
}
