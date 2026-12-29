import { useEffect, useLayoutEffect, useRef, type RefObject } from "react"
import { drawn, type SideColumn } from "../../../model/side-column"
import { useFitOnResize } from "../../adapters/dom/window-width"
import { fitToWindow } from "../../adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../adapters/store/hooks"
import {
  listMeasureEpoch,
  listMeasureHeld,
  listPaintFrame,
  spareFoldFrame,
  usePaintedWithPanes,
} from "../../adapters/store/paint-with-panes"
import { selectChrome, selectColumnCount } from "../../adapters/store/selectors"

export function FoldMark({
  root,
  windowOpen,
}: {
  root: RefObject<HTMLElement | null>
  windowOpen: boolean
}) {
  const chrome = usePaintedWithPanes(selectChrome, spareFoldFrame)
  const open = drawn(chrome.sidebar)
  const was = useRef(open)
  useLayoutEffect(() => {
    const workspace = root.current
    const frame = workspace?.closest<HTMLElement>(".workspace-window")
    const spareHeld = workspace?.hasAttribute("data-spare-held") ?? false
    const value = (spareHeld ? open : windowOpen) ? "open" : "closed"
    workspace?.setAttribute("data-sidebar", value)
    frame?.setAttribute("data-sidebar", value)
    const folding = was.current && !open && spareHeld
    was.current = open
    if (folding) workspace?.setAttribute("data-folding", "")
  }, [open, windowOpen, root])
  return null
}

export function ListMeasureHold({ root }: { root: RefObject<HTMLElement | null> }) {
  const store = useWorkspaceStore()
  const epoch = usePaintedWithPanes(() => listMeasureEpoch(store), listPaintFrame)
  const held = useRef(false)
  useEffect(() => {
    let frame = 0
    const apply = (on: boolean) => {
      held.current = on
      root.current?.toggleAttribute("data-list-held", on)
    }
    apply(listMeasureHeld(store))
    const unsubscribe = store.subscribe(() => {
      const on = listMeasureHeld(store)
      cancelAnimationFrame(frame)
      frame = 0
      if (on === held.current) return
      frame = requestAnimationFrame(() => apply(on))
    })
    return () => {
      cancelAnimationFrame(frame)
      unsubscribe()
    }
  }, [store, root])
  useEffect(() => {
    const on = listMeasureHeld(store)
    held.current = on
    root.current?.toggleAttribute("data-list-held", on)
  }, [epoch, store, root])
  return null
}

export function ColumnFit({
  windowWidth,
  fullWidth,
  sidebarWidth,
  listWidth,
  page,
}: {
  windowWidth: number
  fullWidth: number
  sidebarWidth: number
  listWidth: number
  page: boolean
}) {
  const dispatch = useWorkspaceDispatch()
  const store = useWorkspaceStore()
  const columns = useWorkspaceSelector(selectColumnCount)
  const fitTasks = (width: number) =>
    dispatch(
      fitToWindow({ windowWidth: width, sidebarWidth, sessionListWidth: listWidth }),
    )
  const fitPage = (width: number) =>
    dispatch(
      fitToWindow({ windowWidth: width, sidebarWidth, sessionListWidth: 0, page: true }),
    )
  const tasksSidebar = useRef<SideColumn | null>(null)
  const wasPage = useRef(page)
  useLayoutEffect(() => {
    const entered = !wasPage.current && page
    const left = wasPage.current && !page
    wasPage.current = page
    if (entered) {
      tasksSidebar.current = selectChrome(store.getState()).sidebar
      fitPage(fullWidth)
    }
    if (left) {
      if (selectChrome(store.getState()).sidebar !== tasksSidebar.current)
        fitTasks(windowWidth)
      tasksSidebar.current = null
    }
  })
  useFitOnResize(windowWidth, columns, fitTasks, !page)
  useFitOnResize(fullWidth, 1, fitPage, page)
  return null
}
