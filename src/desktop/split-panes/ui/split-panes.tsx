import {
  Fragment,
  memo,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from "react"
import type { SplitPanesSource } from "../application/ports"
import { paneTabOrder } from "../adapters/dom/tab-order"
import type { Column, PaneKey } from "../model/pane-layout"
import {
  edgeSides,
  placements,
  type EdgePlacement,
  type PanePlacement,
} from "../model/pane-sizing"
import { ResizeEdge } from "../../ui/resize-edge"
import { classes, marks } from "../adapters/dom/marks"
import "./split-panes.css"

function arrangementOf(columns: readonly Column[] | null): string {
  if (!columns) return ""
  return columns
    .map((column) => `${column.key}:${column.panes.map((pane) => pane.key).join(",")}`)
    .join("|")
}

export interface PaneFrame {
  readonly style: CSSProperties
  readonly "data-flip": "pane"
  readonly "data-flip-id": PaneKey
  readonly "data-pane-key": PaneKey
  readonly [marks.corner]: true | undefined
}

export interface ShownPane {
  readonly placement: PanePlacement
  readonly frame: PaneFrame
  readonly multi: boolean
}

export function paneFrame(placement: PanePlacement): PaneFrame {
  return {
    style: {
      "--cx": placement.x,
      "--cw": placement.width,
      "--ci": placement.column,
      "--cn": placement.columns,
      "--ry": placement.y,
      "--rh": placement.height,
      "--ri": placement.row,
      "--rn": placement.rows,
    } as CSSProperties,
    "data-flip": "pane",
    "data-flip-id": placement.key,
    "data-pane-key": placement.key,
    [marks.corner]: placement.corner || undefined,
  }
}

const noPlacements: ReturnType<typeof placements> = { panes: [], edges: [] }

const byAge = (panes: readonly PanePlacement[]) =>
  [...panes].sort((a, b) => a.key - b.key)

export const SplitPanes = memo(function SplitPanes({
  source,
  renderPane,
  empty,
}: {
  source: SplitPanesSource
  renderPane: (pane: ShownPane) => ReactNode
  empty?: ReactNode
}) {
  const gridRef = useRef<HTMLDivElement>(null)
  const [drawn, setDrawn] = useState(() => source.layout()?.columns ?? null)
  const drawnRef = useRef(drawn)
  drawnRef.current = drawn
  const { panes, edges } = useMemo(
    () => (drawn ? placements(drawn) : noPlacements),
    [drawn],
  )
  useEffect(() => {
    type Columns = NonNullable<ReturnType<SplitPanesSource["layout"]>>["columns"] | null
    let frames: number[] = []
    let armed = false
    let waiting: Columns = null
    let pending: { columns: Columns } | null = null
    const cancel = () => {
      for (const id of frames) cancelAnimationFrame(id)
      frames = []
    }
    const hold = (on: boolean) => {
      const workspace = gridRef.current?.closest<HTMLElement>("[data-workspace]")
      workspace?.toggleAttribute("data-spare-held", on)
      if (!on) workspace?.removeAttribute("data-folding")
    }
    const draw = (columns: Columns) => {
      pending = { columns }
      setDrawn(columns)
    }
    const arm = (next: typeof waiting) => {
      if (armed && waiting === next) return
      cancel()
      armed = true
      waiting = next
      if (pending && pending.columns !== next) draw(drawnRef.current)
      const queue = (left: number) => {
        const id = requestAnimationFrame(() => {
          if (left === 3) hold(next !== drawnRef.current)
          if (left > 1) {
            queue(left - 1)
            return
          }
          frames = []
          armed = false
          waiting = null
          draw(next)
        })
        frames.push(id)
      }
      queue(3)
    }
    const reconcile = () => {
      const next = source.layout()?.columns ?? null
      const shown = drawnRef.current
      if (pending?.columns === shown) pending = null
      if (pending?.columns === next) return
      if (next === shown) {
        const stale = pending !== null
        if (stale) draw(shown)
        if (!armed && !stale) return
        cancel()
        armed = false
        waiting = null
        hold(false)
        return
      }
      if (arrangementOf(next) === arrangementOf(shown)) {
        cancel()
        armed = false
        waiting = null
        hold(false)
        draw(next)
        return
      }
      arm(next)
    }
    const unsubscribe = source.subscribe(reconcile)
    reconcile()
    return () => {
      cancel()
      unsubscribe()
    }
  }, [source])
  useLayoutEffect(() => {
    const workspace = gridRef.current?.closest<HTMLElement>("[data-workspace]")
    if (!workspace) return
    const live = source.layout()?.columns ?? null
    const held = drawn !== live
    workspace.toggleAttribute("data-spare-held", held)
    if (!held) workspace.removeAttribute("data-folding")
    return () => {
      workspace.removeAttribute("data-spare-held")
      workspace.removeAttribute("data-folding")
    }
  }, [drawn, source])
  const multi = panes.length > 1
  const shown = useMemo(
    () =>
      byAge(panes).map((placement): ShownPane => ({
        placement,
        frame: paneFrame(placement),
        multi,
      })),
    [panes, multi],
  )
  const tabOrder = useMemo(() => paneTabOrder(() => source.layout()), [source])
  useEffect(() => {
    const grid = gridRef.current
    if (!grid) return
    let active = true
    let frame: number | null = null
    const observer = new ResizeObserver(() => {
      if (!active || frame !== null) return
      frame = requestAnimationFrame(() => {
        frame = null
        source.fit()
      })
    })
    observer.observe(grid)
    return () => {
      active = false
      observer.disconnect()
      if (frame !== null) cancelAnimationFrame(frame)
    }
  }, [source])
  return (
    <div
      className={classes.grid}
      {...{ [marks.grid]: "" }}
      ref={gridRef}
      {...{ [marks.multi]: multi || undefined }}
      onKeyDown={tabOrder}
    >
      {panes.length === 0 ? empty : null}
      {shown.map((pane) => (
        <Fragment key={pane.placement.key}>{renderPane(pane)}</Fragment>
      ))}
      {edges.map((edge) => (
        <PaneEdge key={edge.id} placement={edge} source={source} />
      ))}
    </div>
  )
})

const PaneEdge = memo(function PaneEdge({
  placement,
  source,
}: {
  placement: EdgePlacement
  source: SplitPanesSource
}) {
  const start = useRef({ before: 0, after: 0 })
  const axis = placement.edge.axis
  return (
    <ResizeEdge
      value={{ now: placement.leading * 100, min: 0, max: 100 }}
      label={axis === "x" ? "Resize Columns" : "Resize Panes"}
      axis={axis}
      className={classes.paneEdge}
      style={
        {
          "--cx": placement.x,
          "--cw": placement.width,
          "--ci": placement.column,
          "--cn": placement.columns,
          "--ry": placement.y,
          "--ri": placement.row,
          "--rn": placement.rows,
        } as CSSProperties
      }
      onStart={() => {
        const layout = source.layout()
        const room = source.measure()
        start.current = (layout && room
          ? edgeSides(layout, placement.edge, room)
          : null) ?? {
          before: 0,
          after: 0,
        }
      }}
      onReset={() => source.equalize()}
      onMove={(delta) => {
        const pair = start.current.before + start.current.after
        if (pair <= 0) return
        source.resize({
          edge: placement.edge,
          fraction: (start.current.before + delta) / pair,
          pair,
        })
      }}
    />
  )
})
