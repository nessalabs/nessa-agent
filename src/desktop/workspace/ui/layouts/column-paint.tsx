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

/**
 * The fold's attribute, without rendering the window. It lands while the
 * spare hold keeps the sidebar in the row. The window renders the same
 * fold with the list, on the frame after the boxes.
 */
export function FoldMark({ root }: { root: RefObject<HTMLElement | null> }) {
  const chrome = usePaintedWithPanes(selectChrome, spareFoldFrame)
  const open = drawn(chrome.sidebar)
  const was = useRef(open)
  useLayoutEffect(() => {
    const workspace = root.current
    const frame = workspace?.closest<HTMLElement>(".workspace-window")
    const value = open ? "open" : "closed"
    workspace?.setAttribute("data-sidebar", value)
    frame?.setAttribute("data-sidebar", value)
    // Only a sidebar this change folds is held in the row until the new
    // boxes paint (`data-spare-held`): one already folded stays out of it,
    // or a split beside it would shove every pane over for two frames.
    // The grid takes the mark away with its hold, in the same step (`split-panes.tsx`).
    const folding = was.current && !open && workspace?.hasAttribute("data-spare-held")
    was.current = open
    if (folding) workspace?.setAttribute("data-folding", "")
  }, [open, root])
  return null
}

/**
 * Holds the session list's measure through the fold and the frame that
 * shows the scene text again. The list takes its closed measure on the
 * frame after that (`listPaintFrame`), so that commit does not restyle
 * the rows on the scene's frame. A column change that puts the previous
 * count back before that frame keeps the hold until the new list frame:
 * the boxes on screen are still the ones just painted. A shape change
 * that returns before the next frame cancels the hold that frame would
 * have written.
 */
export function ListMeasureHold({ root }: { root: RefObject<HTMLElement | null> }) {
  const store = useWorkspaceStore()
  // The epoch changes on the list frame even when the count returns to the
  // one the list already measured, which is what releases the hold.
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
      // The queued frame has not applied yet, so `held` still matches the
      // screen. Cancel it before that comparison: a reversal in the same
      // turn would otherwise leave the frame to write the hold after the
      // gate has stopped.
      cancelAnimationFrame(frame)
      frame = 0
      if (on === held.current) return
      // The click does not write the attribute. The next frame does, which
      // is before the fold paints.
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

/**
 * Fits the side columns from the column count, without rendering the
 * window. The count is a layout selector, so the click that changes it
 * does not render this: the count arrives the next frame, and the fit
 * runs the frame after that.
 *
 * Tasks and a page are fitted apart, each remembering the room it last saw,
 * so a trip to a page never refits Tasks unless the room changed: a sidebar
 * the person showed in a narrow window stays shown. The one thing the two
 * share is the stored sidebar: a page fits it on every arrival, and when
 * it is not as Tasks left it, going back fits Tasks again before paint.
 */
export function ColumnFit({
  windowWidth,
  fullWidth,
  sidebarWidth,
  listWidth,
  page,
}: {
  windowWidth: number
  /** The whole window, the right panel's room included: a page has no panel. */
  fullWidth: number
  sidebarWidth: number
  listWidth: number
  /** Whether a page shows. */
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
  // The sidebar as Tasks left it, kept while a page shows.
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
