import {
  memo,
  Suspense,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type RefObject,
} from "react"
import { flushSync } from "react-dom"
import { isMac } from "../../../adapters/platform"
import { matchesChord } from "../../../model/keyboard"
import { coverAttribute, coverRegion, type Covering } from "../../../ui/cover"
import { focusInFront, performanceFocusClock } from "../../adapters/dom/focus"
import { useAtLeastWide } from "../../adapters/dom/width"
import { showContent, showOverviewGroup } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectOverviewGroup, selectOverviewOpen } from "../../adapters/store/selectors"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import { splitWidth } from "./split-width"
import { overviewKeys } from "./overview-keys"

export const OverviewLayer = memo(function OverviewLayer({
  root,
}: {
  root: RefObject<HTMLElement | null>
}) {
  const dispatch = useWorkspaceDispatch()
  const open = useWorkspaceSelector(selectOverviewOpen)
  const group = useWorkspaceSelector(selectOverviewGroup)
  const layer = useRef<HTMLDivElement>(null)
  const split = useAtLeastWide(layer, splitWidth)
  const [listWidth, setListWidth] = useState<number | null>(null)
  const [coverReady, setCoverReady] = useState(false)
  const [mountReady, setMountReady] = useState(false)
  const covered = open && coverReady
  const mount = open && mountReady
  const coverReadyNow = useRef(coverReady)
  coverReadyNow.current = coverReady
  const mountReadyNow = useRef(mountReady)
  mountReadyNow.current = mountReady
  useEffect(() => {
    if (!open) {
      root.current?.removeAttribute("data-overview-glass")
      if (!coverReadyNow.current && !mountReadyNow.current) return
      setCoverReady(false)
      setMountReady(false)
      const frame = requestAnimationFrame(() => {
        stop.current = focusInFront(root.current ?? document, performanceFocusClock)
      })
      return () => cancelAnimationFrame(frame)
    }
    let coverFrame = 0
    let mountFrame = 0
    const glassFrame = requestAnimationFrame(() => {
      root.current?.setAttribute("data-overview-glass", "")
      coverFrame = requestAnimationFrame(() => {
        flushSync(() => setCoverReady(true))
        mountFrame = requestAnimationFrame(() => {
          flushSync(() => setMountReady(true))
        })
      })
    })
    return () => {
      cancelAnimationFrame(glassFrame)
      cancelAnimationFrame(coverFrame)
      cancelAnimationFrame(mountFrame)
    }
  }, [open, root])
  const covering = useRef<Covering | null>(null)
  useLayoutEffect(() => {
    const node = root.current
    if (!node) return
    const content = node.querySelector<HTMLElement>(".workspace-content")
    if (covered) {
      node.setAttribute("data-overview-covered", "")
      covering.current = content ? coverRegion(content) : null
      return
    }
    node.removeAttribute("data-overview-covered")
    const held = covering.current
    held?.reveal()
    const frame = requestAnimationFrame(() => {
      held?.release()
    })
    return () => {
      cancelAnimationFrame(frame)
      held?.release()
    }
  }, [covered, root])
  useLayoutEffect(() => () => covering.current?.release(), [])
  const stop = useRef<() => void>(() => {})
  const leave = useCallback(() => {
    dispatch(showContent({ content: "panes" }))
    stop.current()
  }, [dispatch])
  const leaveNow = useRef(leave)
  leaveNow.current = leave
  const groupNow = useRef(group)
  groupNow.current = group
  useLayoutEffect(() => {
    if (!open) return
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented) return
      const binding = overviewKeys.find(
        (candidate) =>
          candidate.command === "leave" && matchesChord(event, candidate.chord, isMac),
      )
      if (!binding) return
      if (layer.current?.closest("[inert]")) return
      if (
        event.target instanceof Element &&
        event.target.closest('[role="dialog"], [role="menu"], [role="listbox"]')
      )
        return
      event.preventDefault()
      if (groupNow.current !== null) dispatch(showOverviewGroup({ group: null }))
      else leaveNow.current()
    }
    window.addEventListener("keydown", onKeyDown)
    return () => window.removeEventListener("keydown", onKeyDown)
  }, [open, dispatch])
  return (
    <div
      className="workspace-overview-layer"
      ref={layer}
      data-open={open || undefined}
      data-covered={covered || undefined}
      {...{ [coverAttribute]: covered ? "overview" : undefined }}
      data-flip="slide"
      data-flip-id="overview"
    >
      {mount ? (
        <SurfaceBoundary place="inline">
          <Suspense fallback={null}>
            <agentsOverview.Surface
              split={split}
              listWidth={listWidth}
              onListWidth={setListWidth}
              onLeave={leave}
            />
          </Suspense>
        </SurfaceBoundary>
      ) : null}
    </div>
  )
})

export const agentsOverview = lazySurface("Agents overview", () => import("./overview"))
